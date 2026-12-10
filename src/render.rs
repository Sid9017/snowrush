//! 3D stylized toon renderer: Supercell-style warm/cool 3-band lighting with
//! rim highlights, distance atmospheric fog, crisp ink outlines, and a dynamic
//! sky/aurora dome that shifts with metres descended.

use crate::m3::{v3, M4, V3};
use crate::mesh::rgb;
use raylib_sys::{self as ffi, Color, Material, Mesh, Shader, Texture2D};
use std::cell::RefCell;
use std::ffi::CString;

const GLES: bool = cfg!(any(feature = "gizlet-os", target_os = "emscripten"));

fn shader_src(vertex: bool, body: &str) -> CString {
    let es3 = unsafe { ffi::rlGetVersion() } == ffi::rlGlVersion::RL_OPENGL_ES_30 as i32;
    let head = match (GLES, es3, vertex) {
        (true, false, true) => "#version 100\n",
        (true, false, false) => concat!(
            "#version 100\n#ifdef GL_FRAGMENT_PRECISION_HIGH\nprecision highp float;\n#else\nprecision mediump float;\n#endif\n",
            "#define FRAG gl_FragColor\n"
        ),
        (true, true, true) => {
            "#version 300 es\n#define attribute in\n#define varying out\n#define texture2D texture\n"
        }
        (true, true, false) => concat!(
            "#version 300 es\nprecision highp float;\n#define varying in\n#define texture2D texture\n",
            "out vec4 fragOut;\n#define FRAG fragOut\n"
        ),
        (false, _, true) => "#version 330\n#define attribute in\n#define varying out\n#define texture2D texture\n",
        (false, _, false) => concat!(
            "#version 330\n#define varying in\n#define texture2D texture\n",
            "out vec4 fragOut;\n#define FRAG fragOut\n"
        ),
    };
    CString::new(format!("{head}{body}")).expect("shader source")
}

fn load_shader(vs: &str, fs: &str) -> Shader {
    let v = shader_src(true, vs);
    let f = shader_src(false, fs);
    let sh = unsafe { ffi::LoadShaderFromMemory(v.as_ptr(), f.as_ptr()) };
    if sh.id == unsafe { ffi::rlGetShaderIdDefault() } {
        eprintln!("snowrush: shader failed to compile; falling back to raylib default");
    }
    sh
}

const TOON_VS: &str = r#"
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
attribute vec2 vertexTexCoord;
attribute vec4 vertexColor;

uniform mat4 mvp;
uniform mat4 matModel;
uniform vec4 colDiffuse;
uniform vec3 sunDir;
uniform vec3 sunCol;
uniform vec3 shadeCol;
uniform vec3 skyCol;
uniform vec3 rimCol;
uniform vec3 camPos;
uniform float rimStrength;
uniform float emissive;
uniform float fogStart;
uniform float fogEnd;

varying vec4 vCol;
varying vec3 vLight;
varying vec3 vRim;
varying float vFog;

void main() {
    vec3 wPos = (matModel * vec4(vertexPosition, 1.0)).xyz;
    vec3 n = normalize((matModel * vec4(vertexNormal, 0.0)).xyz);
    vCol = vertexColor * colDiffuse;

    // Supercell-inspired 3-band soft stylized lighting:
    // shadow -> rich midtone -> crisp warm highlight
    float ndl = dot(n, sunDir);
    float band1 = smoothstep(-0.18, 0.06, ndl);
    float band2 = smoothstep(0.32, 0.52, ndl);
    float lit = band1 * 0.62 + band2 * 0.38;
    vec3 hemi = skyCol * (0.45 + 0.55 * clamp(n.y * 0.5 + 0.5, 0.0, 1.0));
    vLight = mix(shadeCol, sunCol, lit) + hemi + vec3(emissive);

    // Fresnel rim light to pop chunky characters off bright snow
    if (rimStrength > 0.0) {
        vec3 viewDir = normalize(camPos - wPos);
        float fres = 1.0 - max(dot(n, viewDir), 0.0);
        vRim = rimCol * smoothstep(0.52, 0.80, fres) * rimStrength * (0.45 + 0.55 * band1);
    } else {
        vRim = vec3(0.0);
    }

    float dist = length(camPos - wPos);
    vFog = clamp((dist - fogStart) / max(fogEnd - fogStart, 1.0), 0.0, 1.0);
    vFog = vFog * vFog;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
"#;

const TOON_FS: &str = r#"
varying vec4 vCol;
varying vec3 vLight;
varying vec3 vRim;
varying float vFog;

uniform vec3 fogCol;
uniform float fogWeight;

void main() {
    vec3 c = vCol.rgb * vLight + vRim;
    // Soft highlight rolloff so saturated colors stay vibrant and snow stays crisp
    float m = max(c.r, max(c.g, c.b));
    if (m > 0.88) {
        vec3 o = max(c - 0.88, 0.0);
        vec3 rolled = min(c, vec3(0.88)) + 0.12 * o / (o + 0.14);
        c = mix(c * ((0.88 + 0.12 * (m - 0.88) / (m - 0.74)) / m), rolled, 0.55);
    }
    c = mix(c, fogCol, vFog * fogWeight);
    FRAG = vec4(c, vCol.a);
}
"#;

const INK_VS: &str = r#"
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
uniform mat4 mvp;
uniform float width;
void main() {
    vec4 c = mvp * vec4(vertexPosition, 1.0);
    vec4 dn = mvp * vec4(vertexNormal, 0.0);
    vec2 s = dn.xy * c.w - c.xy * dn.w;
    float l = length(s);
    s = l > 0.00001 ? s / l : vec2(0.0);
    c.xy += s * width * vec2(2.0 / 640.0, 2.0 / 480.0) * c.w;
    gl_Position = c;
}
"#;

const INK_FS: &str = r#"
uniform vec4 colDiffuse;
void main() {
    FRAG = colDiffuse;
}
"#;

pub struct Uniforms {
    pub shader: Shader,
    locs: RefCell<Vec<(&'static str, i32)>>,
}

impl Uniforms {
    fn new(shader: Shader) -> Self {
        Self {
            shader,
            locs: RefCell::new(Vec::new()),
        }
    }

    fn loc(&self, name: &'static str) -> i32 {
        if let Some(&(_, l)) = self.locs.borrow().iter().find(|(n, _)| *n == name) {
            return l;
        }
        let c = CString::new(name).unwrap();
        let l = unsafe { ffi::GetShaderLocation(self.shader, c.as_ptr()) };
        self.locs.borrow_mut().push((name, l));
        l
    }

    pub fn f(&self, name: &'static str, v: f32) {
        let l = self.loc(name);
        if l >= 0 {
            unsafe {
                ffi::SetShaderValue(
                    self.shader,
                    l,
                    &v as *const f32 as _,
                    ffi::ShaderUniformDataType::SHADER_UNIFORM_FLOAT as i32,
                );
            }
        }
    }

    pub fn v3(&self, name: &'static str, v: V3) {
        let l = self.loc(name);
        if l >= 0 {
            let a = [v.x, v.y, v.z];
            unsafe {
                ffi::SetShaderValue(
                    self.shader,
                    l,
                    a.as_ptr() as _,
                    ffi::ShaderUniformDataType::SHADER_UNIFORM_VEC3 as i32,
                );
            }
        }
    }

    pub fn color3(&self, name: &'static str, c: Color) {
        self.v3(
            name,
            v3(c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0),
        );
    }
}

/// Complete lighting & sky mood for one moment of the mountain day/weather cycle.
#[derive(Clone, Copy)]
pub struct Atmosphere {
    pub sky_top: Color,
    pub sky_mid: Color,
    pub sky_horizon: Color,
    pub fog: Color,
    pub sun_dir: V3,
    pub sun_col: Color,
    pub shade_col: Color,
    pub sky_fill: Color,
    pub rim_col: Color,
    pub mountain_far: Color,
    pub mountain_near: Color,
    pub aurora_alpha: f32,
    pub fog_start: f32,
    pub fog_end: f32,
    pub snow_density: f32,
    pub phase_name_en: &'static str,
    pub phase_name_zh: &'static str,
}

fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color {
        r: f(a.r, b.r),
        g: f(a.g, b.g),
        b: f(a.b, b.b),
        a: 255,
    }
}

fn lerp_f(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

impl Atmosphere {
    /// Four Frostbeaks-inspired mountain atmospheres cycling every 4800 metres.
    pub fn at_distance(dist_m: f32) -> Self {
        let presets = [
            // 0: Crisp Alpine Morning (Supercell vivid sky blue & bright snow)
            Atmosphere {
                sky_top: rgb(0x1D65B8),
                sky_mid: rgb(0x52A5E8),
                sky_horizon: rgb(0xC9ECFF),
                fog: rgb(0xBAE2FA),
                sun_dir: v3(0.45, 0.72, -0.52).norm(),
                sun_col: rgb(0xFFF6E4),
                shade_col: rgb(0x6D8EC7),
                sky_fill: rgb(0x2B4970),
                rim_col: rgb(0xFFFCE6),
                mountain_far: rgb(0x6FA3D6),
                mountain_near: rgb(0x4C7CB0),
                aurora_alpha: 0.0,
                fog_start: 42.0,
                fog_end: 175.0,
                snow_density: 0.45,
                phase_name_en: "ALPINE MORNING",
                phase_name_zh: "雪山晨光",
            },
            // 1: Golden Sunset (Iconic warm amber Frostbeaks mood)
            Atmosphere {
                sky_top: rgb(0x69345F),
                sky_mid: rgb(0xD96B43),
                sky_horizon: rgb(0xFFCA7A),
                fog: rgb(0xF5B576),
                sun_dir: v3(0.22, 0.36, -0.90).norm(),
                sun_col: rgb(0xFFD99E),
                shade_col: rgb(0x7A5778),
                sky_fill: rgb(0x4A2E3A),
                rim_col: rgb(0xFFE08C),
                mountain_far: rgb(0xB5685C),
                mountain_near: rgb(0x804754),
                aurora_alpha: 0.0,
                fog_start: 35.0,
                fog_end: 155.0,
                snow_density: 0.65,
                phase_name_en: "GOLDEN HOUR",
                phase_name_zh: "金色日落",
            },
            // 2: Berry Dusk Squall (Violet/Magenta alpine twilight)
            Atmosphere {
                sky_top: rgb(0x261B4D),
                sky_mid: rgb(0x7B3E78),
                sky_horizon: rgb(0xE890B8),
                fog: rgb(0xB3689B),
                sun_dir: v3(-0.35, 0.45, -0.82).norm(),
                sun_col: rgb(0xF6BFE0),
                shade_col: rgb(0x46356B),
                sky_fill: rgb(0x362252),
                rim_col: rgb(0xFFB3E6),
                mountain_far: rgb(0x633B70),
                mountain_near: rgb(0x432757),
                aurora_alpha: 0.35,
                fog_start: 28.0,
                fog_end: 130.0,
                snow_density: 0.95,
                phase_name_en: "TWILIGHT SQUALL",
                phase_name_zh: "暮色风雪",
            },
            // 3: Aurora Night (Deep indigo night + glowing emerald aurora)
            Atmosphere {
                sky_top: rgb(0x0D1733),
                sky_mid: rgb(0x183459),
                sky_horizon: rgb(0x2B5B78),
                fog: rgb(0x254A66),
                sun_dir: v3(0.3, 0.85, -0.4).norm(),
                sun_col: rgb(0x9CF5D8),
                shade_col: rgb(0x2C3F69),
                sky_fill: rgb(0x1A4252),
                rim_col: rgb(0x64FFDA),
                mountain_far: rgb(0x234463),
                mountain_near: rgb(0x172D47),
                aurora_alpha: 1.0,
                fog_start: 34.0,
                fog_end: 150.0,
                snow_density: 0.70,
                phase_name_en: "AURORA NIGHT",
                phase_name_zh: "极光之夜",
            },
        ];

        let cycle = (dist_m.max(0.0) / 1200.0) % (presets.len() as f32);
        let i0 = (cycle.floor() as usize) % presets.len();
        let i1 = (i0 + 1) % presets.len();
        let frac = cycle.fract();
        // Hold each mood cleanly for 65% of its band, crossfade smoothly over 35%
        let t = ((frac - 0.65) / 0.35).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);

        let a = presets[i0];
        let b = presets[i1];
        Atmosphere {
            sky_top: lerp_c(a.sky_top, b.sky_top, t),
            sky_mid: lerp_c(a.sky_mid, b.sky_mid, t),
            sky_horizon: lerp_c(a.sky_horizon, b.sky_horizon, t),
            fog: lerp_c(a.fog, b.fog, t),
            sun_dir: a.sun_dir.lerp(b.sun_dir, t).norm(),
            sun_col: lerp_c(a.sun_col, b.sun_col, t),
            shade_col: lerp_c(a.shade_col, b.shade_col, t),
            sky_fill: lerp_c(a.sky_fill, b.sky_fill, t),
            rim_col: lerp_c(a.rim_col, b.rim_col, t),
            mountain_far: lerp_c(a.mountain_far, b.mountain_far, t),
            mountain_near: lerp_c(a.mountain_near, b.mountain_near, t),
            aurora_alpha: lerp_f(a.aurora_alpha, b.aurora_alpha, t),
            fog_start: lerp_f(a.fog_start, b.fog_start, t),
            fog_end: lerp_f(a.fog_end, b.fog_end, t),
            snow_density: lerp_f(a.snow_density, b.snow_density, t),
            phase_name_en: if t < 0.5 { a.phase_name_en } else { b.phase_name_en },
            phase_name_zh: if t < 0.5 { a.phase_name_zh } else { b.phase_name_zh },
        }
    }
}

pub struct Gl {
    pub toon: Uniforms,
    pub ink: Uniforms,
    pub mat_toon: Material,
    pub mat_ink: Material,
    white_tex: Texture2D,
}

impl Gl {
    pub fn new() -> Self {
        let toon = Uniforms::new(load_shader(TOON_VS, TOON_FS));
        let ink = Uniforms::new(load_shader(INK_VS, INK_FS));
        let white_tex = unsafe {
            let img = ffi::GenImageColor(2, 2, rgb(0xFFFFFF));
            let tex = ffi::LoadTextureFromImage(img);
            ffi::UnloadImage(img);
            tex
        };
        let mut mat_toon = unsafe { ffi::LoadMaterialDefault() };
        mat_toon.shader = toon.shader;
        unsafe {
            (*mat_toon.maps.add(ffi::MaterialMapIndex::MATERIAL_MAP_ALBEDO as usize)).texture = white_tex;
            (*mat_toon.maps.add(ffi::MaterialMapIndex::MATERIAL_MAP_ALBEDO as usize)).color = rgb(0xFFFFFF);
        }
        let mut mat_ink = unsafe { ffi::LoadMaterialDefault() };
        mat_ink.shader = ink.shader;
        unsafe {
            (*mat_ink.maps.add(ffi::MaterialMapIndex::MATERIAL_MAP_ALBEDO as usize)).color = rgb(0x161B2E);
        }
        Self {
            toon,
            ink,
            mat_toon,
            mat_ink,
            white_tex,
        }
    }

    pub fn set_atmosphere(&self, atm: &Atmosphere, cam_pos: V3) {
        self.toon.v3("sunDir", atm.sun_dir);
        self.toon.color3("sunCol", atm.sun_col);
        self.toon.color3("shadeCol", atm.shade_col);
        self.toon.color3("skyCol", atm.sky_fill);
        self.toon.color3("rimCol", atm.rim_col);
        self.toon.color3("fogCol", atm.fog);
        self.toon.v3("camPos", cam_pos);
        self.toon.f("fogStart", atm.fog_start);
        self.toon.f("fogEnd", atm.fog_end);
        self.toon.f("fogWeight", 1.0);
        self.toon.f("emissive", 0.0);
        self.toon.f("rimStrength", 0.35);
    }

    pub fn draw_mesh(&mut self, mesh: &Mesh, transform: &M4, tint: Color, rim: f32, emissive: f32, fog_w: f32) {
        self.toon.f("rimStrength", rim);
        self.toon.f("emissive", emissive);
        self.toon.f("fogWeight", fog_w);
        unsafe {
            (*self.mat_toon.maps.add(ffi::MaterialMapIndex::MATERIAL_MAP_ALBEDO as usize)).color = tint;
            ffi::DrawMesh(*mesh, self.mat_toon, transform.rl());
        }
    }

    /// Draw crisp Supercell/Frostbeaks-style dark outline by front-face culling and expanding normals.
    pub fn draw_outline(&mut self, mesh: &Mesh, transform: &M4, width: f32, col: Color) {
        self.ink.f("width", width);
        unsafe {
            (*self.mat_ink.maps.add(ffi::MaterialMapIndex::MATERIAL_MAP_ALBEDO as usize)).color = col;
            ffi::rlSetCullFace(ffi::rlCullMode::RL_CULL_FACE_FRONT as i32);
            ffi::DrawMesh(*mesh, self.mat_ink, transform.rl());
            ffi::rlSetCullFace(ffi::rlCullMode::RL_CULL_FACE_BACK as i32);
        }
    }
}

impl Drop for Gl {
    fn drop(&mut self) {
        unsafe {
            // Avoid double-freeing shader on mat_toon/mat_ink by resetting to default before unload
            let def = ffi::Shader {
                id: ffi::rlGetShaderIdDefault(),
                locs: std::ptr::null_mut(),
            };
            self.mat_toon.shader = def;
            self.mat_ink.shader = def;
            ffi::UnloadMaterial(self.mat_toon);
            ffi::UnloadMaterial(self.mat_ink);
            ffi::UnloadShader(self.toon.shader);
            ffi::UnloadShader(self.ink.shader);
            ffi::UnloadTexture(self.white_tex);
        }
    }
}
