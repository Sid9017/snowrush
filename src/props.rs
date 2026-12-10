//! Procedural 3D prop meshes for the mountain: snow-laden alpine pines,
//! glacier seracs, smashable snowmen, fences, slalom gates, snow boulders,
//! shiny herrings, kicker markers, avalanche billows, and dynamic snow terrain.

use crate::m3::{v3, M4};
use crate::mesh::{mix_col, rgb, unload_mesh, Builder};
use crate::render::Gl;
use crate::terrain::{IcePatch, KickerRamp, Mountain, Prop, PropKind};
use raylib_sys::{self as ffi, Color, Mesh};

pub struct PropMeshes {
    pub pine: Mesh,
    pub serac: Mesh,
    pub snowman: Mesh,
    pub fence: Mesh,
    pub gate_red: Mesh,
    pub gate_blue: Mesh,
    pub boulder: Mesh,
    pub herring: Mesh,
    pub kicker_marker: Mesh,
    pub puff: Mesh,
    pub particle: Mesh,
}

impl PropMeshes {
    pub fn build() -> Self {
        Self {
            pine: build_pine().upload(),
            serac: build_serac().upload(),
            snowman: build_snowman().upload(),
            fence: build_fence().upload(),
            gate_red: build_gate(rgb(0xEF4444), rgb(0xFCA5A5)).upload(),
            gate_blue: build_gate(rgb(0x2563EB), rgb(0x93C5FD)).upload(),
            boulder: build_boulder().upload(),
            herring: build_herring().upload(),
            kicker_marker: build_kicker_marker().upload(),
            puff: build_puff().upload(),
            particle: build_particle().upload(),
        }
    }

    pub fn draw_prop(&self, gl: &mut Gl, p: &Prop, y: f32, time: f32) {
        if p.smashed {
            return;
        }
        let white = rgb(0xFFFFFF);
        let ink = rgb(0x161B2E);
        match p.kind {
            PropKind::Pine => {
                let m = M4::scale(p.scale, p.scale, p.scale)
                    .then(&M4::yaw(p.yaw))
                    .then(&M4::translate(v3(p.x, y - 0.65, p.z)));
                gl.draw_mesh(&self.pine, &m, white, 0.25, 0.0, 1.0);
                gl.draw_outline(&self.pine, &m, 1.3, ink);
            }
            PropKind::Serac => {
                let m = M4::scale(p.scale, p.scale * 1.15, p.scale)
                    .then(&M4::yaw(p.yaw))
                    .then(&M4::translate(v3(p.x, y - 0.85, p.z)));
                gl.draw_mesh(&self.serac, &m, white, 0.55, 0.08, 1.0);
                gl.draw_outline(&self.serac, &m, 1.2, rgb(0x1E3A5F));
            }
            PropKind::Snowman => {
                let bob = (time * 3.0 + p.x).sin() * 0.06;
                let m = M4::scale(p.scale, p.scale, p.scale)
                    .then(&M4::roll(bob))
                    .then(&M4::yaw(p.yaw))
                    .then(&M4::translate(v3(p.x, y - 0.1, p.z)));
                gl.draw_mesh(&self.snowman, &m, white, 0.45, 0.04, 1.0);
                gl.draw_outline(&self.snowman, &m, 1.4, ink);
            }
            PropKind::Fence => {
                let m = M4::scale(p.scale, p.scale, p.scale)
                    .then(&M4::yaw(p.yaw))
                    .then(&M4::translate(v3(p.x, y - 0.1, p.z)));
                gl.draw_mesh(&self.fence, &m, white, 0.25, 0.0, 1.0);
                gl.draw_outline(&self.fence, &m, 1.1, ink);
            }
            PropKind::GateRed => {
                let m = M4::translate(v3(p.x, y - 0.1, p.z));
                gl.draw_mesh(&self.gate_red, &m, white, 0.35, 0.05, 1.0);
                gl.draw_outline(&self.gate_red, &m, 1.1, ink);
            }
            PropKind::GateBlue => {
                let m = M4::translate(v3(p.x, y - 0.1, p.z));
                gl.draw_mesh(&self.gate_blue, &m, white, 0.35, 0.05, 1.0);
                gl.draw_outline(&self.gate_blue, &m, 1.1, ink);
            }
            PropKind::Boulder => {
                let m = M4::scale(p.scale, p.scale, p.scale)
                    .then(&M4::yaw(p.yaw))
                    .then(&M4::translate(v3(p.x, y - 0.2, p.z)));
                gl.draw_mesh(&self.boulder, &m, white, 0.38, 0.02, 1.0);
                gl.draw_outline(&self.boulder, &m, 1.35, ink);
            }
            PropKind::Herring => {
                let hover = 0.85 + (time * 4.5 + p.z * 0.2).sin() * 0.22;
                let spin = time * 3.2 + p.z * 0.15;
                let m = M4::yaw(spin).then(&M4::translate(v3(p.x, y + hover, p.z)));
                gl.draw_mesh(&self.herring, &m, white, 0.85, 0.24, 0.9);
                gl.draw_outline(&self.herring, &m, 1.1, rgb(0x0F2942));
            }
            PropKind::Kicker => {
                // Bright yellow/cyan chevron guide flags flanking the kicker lip
                let m = M4::translate(v3(p.x, y, p.z));
                gl.draw_mesh(&self.kicker_marker, &m, white, 0.4, 0.12, 1.0);
            }
        }
    }
}

impl Drop for PropMeshes {
    fn drop(&mut self) {
        for m in [
            self.pine,
            self.serac,
            self.snowman,
            self.fence,
            self.gate_red,
            self.gate_blue,
            self.boulder,
            self.herring,
            self.kicker_marker,
            self.puff,
            self.particle,
        ] {
            unload_mesh(m);
        }
    }
}

fn build_pine() -> Builder {
    let mut b = Builder::default();
    // Chunky trunk
    b.frustum((0.0, 0.0), 0.0, 1.5, 0.45, 0.32, 8, rgb(0x5C3A21), rgb(0x7C4D2B));
    // Three stylized tiered foliage cones with thick snow caps
    b.frustum((0.0, 0.0), 1.2, 3.8, 2.25, 0.45, 9, rgb(0x1E5138), rgb(0x2F7A52));
    b.frustum((0.0, 0.0), 2.5, 4.1, 1.55, 0.15, 9, rgb(0xDCEEFF), rgb(0xFFFFFF));

    b.frustum((0.0, 0.0), 3.0, 5.4, 1.75, 0.30, 9, rgb(0x1F5C3E), rgb(0x368C5E));
    b.frustum((0.0, 0.0), 4.1, 5.65, 1.20, 0.10, 9, rgb(0xE2F2FF), rgb(0xFFFFFF));

    b.frustum((0.0, 0.0), 4.7, 6.9, 1.22, 0.06, 9, rgb(0x276D4B), rgb(0x45A36E));
    b.frustum((0.0, 0.0), 5.6, 7.15, 0.85, 0.02, 9, rgb(0xECF6FF), rgb(0xFFFFFF));
    b
}

fn build_serac() -> Builder {
    let mut b = Builder::default();
    // Faceted glowing cyan/ice-blue glacier spire
    b.frustum((0.0, 0.0), 0.0, 5.2, 1.85, 0.45, 6, rgb(0x3895D3), rgb(0xB8F0FF));
    b.frustum((0.95, 0.35), 0.0, 3.4, 1.15, 0.20, 5, rgb(0x2B7BB9), rgb(0x9CE8FF));
    b.frustum((-0.85, -0.4), 0.0, 2.7, 1.05, 0.25, 5, rgb(0x48A9E6), rgb(0xD8F8FF));
    b
}

fn build_snowman() -> Builder {
    let mut b = Builder::default();
    // Plump 3-ball cartoon snowman
    b.ellipsoid_grad(v3(0.0, 0.72, 0.0), v3(0.82, 0.76, 0.82), 8, 12, rgb(0xCBE2F8), rgb(0xFFFFFF));
    b.ellipsoid_grad(v3(0.0, 1.72, 0.0), v3(0.62, 0.58, 0.62), 8, 12, rgb(0xD4E8FA), rgb(0xFFFFFF));
    b.ellipsoid_grad(v3(0.0, 2.52, 0.0), v3(0.45, 0.43, 0.45), 8, 12, rgb(0xE0F0FC), rgb(0xFFFFFF));
    // Red scarf
    b.torus(v3(0.0, 2.15, 0.0), 0.43, 0.11, 12, 6, rgb(0xE63946), rgb(0xF97316));
    // Carrot nose pointing back toward player (-Z)
    let mut carrot = Builder::default();
    carrot.frustum((0.0, 0.0), 0.0, 0.45, 0.09, 0.015, 6, rgb(0xFF7B00), rgb(0xFFA200));
    b.append_transformed(&carrot, &M4::pitch(-1.57).then(&M4::translate(v3(0.0, 2.50, -0.40))));
    // Coal eyes
    b.ellipsoid(v3(-0.15, 2.64, -0.40), v3(0.06, 0.06, 0.06), 5, 6, rgb(0x1E293B));
    b.ellipsoid(v3(0.15, 2.64, -0.40), v3(0.06, 0.06, 0.06), 5, 6, rgb(0x1E293B));
    // Chunky top hat
    b.frustum((0.0, 0.0), 2.88, 2.98, 0.54, 0.54, 10, rgb(0x1E293B), rgb(0x334155));
    b.frustum((0.0, 0.0), 2.98, 3.55, 0.34, 0.38, 10, rgb(0x1E293B), rgb(0x334155));
    b.frustum((0.0, 0.0), 2.98, 3.12, 0.36, 0.36, 10, rgb(0xE63946), rgb(0xFF5A5F));
    b
}

fn build_fence() -> Builder {
    let mut b = Builder::default();
    let wood_d = rgb(0x7C4D2B);
    let wood_l = rgb(0xA66A3C);
    // Two chunky wooden posts + two rails
    b.box_col(v3(-1.55, 0.85, 0.0), v3(0.28, 1.75, 0.28), wood_d);
    b.box_col(v3(1.55, 0.85, 0.0), v3(0.28, 1.75, 0.28), wood_d);
    b.box_col(v3(0.0, 1.32, 0.0), v3(3.6, 0.24, 0.16), wood_l);
    b.box_col(v3(0.0, 0.65, 0.0), v3(3.6, 0.24, 0.16), wood_l);
    // Little snow caps on fence posts
    b.ellipsoid(v3(-1.55, 1.74, 0.0), v3(0.20, 0.10, 0.20), 5, 6, rgb(0xFFFFFF));
    b.ellipsoid(v3(1.55, 1.74, 0.0), v3(0.20, 0.10, 0.20), 5, 6, rgb(0xFFFFFF));
    b
}

fn build_gate(col_main: Color, col_hi: Color) -> Builder {
    let mut b = Builder::default();
    // Slalom gate pair (4.4m wide opening to thread through!)
    for side in [-2.2f32, 2.2] {
        b.frustum((side, 0.0), 0.0, 2.6, 0.11, 0.09, 8, col_main, col_hi);
        b.box_col(
            v3(side + if side < 0.0 { 0.42 } else { -0.42 }, 2.15, 0.0),
            v3(0.75, 0.52, 0.07),
            col_main,
        );
        b.box_col(
            v3(side + if side < 0.0 { 0.42 } else { -0.42 }, 2.15, 0.0),
            v3(0.45, 0.18, 0.09),
            rgb(0xFFFFFF),
        );
    }
    b
}

fn build_boulder() -> Builder {
    let mut b = Builder::default();
    // Chunky snow-covered round boulder (triggers Get Balled!)
    b.ellipsoid_grad(v3(0.0, 0.95, 0.0), v3(1.38, 1.15, 1.32), 8, 10, rgb(0x5B6982), rgb(0x8899B5));
    // Thick snow cap on top
    b.ellipsoid_grad(v3(0.0, 1.52, 0.0), v3(1.18, 0.65, 1.12), 7, 10, rgb(0xD2E6FA), rgb(0xFFFFFF));
    b
}

fn build_herring() -> Builder {
    let mut b = Builder::default();
    // Plump cartoon silver-cyan shiny fish
    b.ellipsoid_grad(v3(0.0, 0.0, 0.0), v3(0.22, 0.28, 0.62), 8, 12, rgb(0x38BDF8), rgb(0xE0F7FF));
    // Tail fin
    b.box_col(v3(0.0, 0.0, -0.68), v3(0.08, 0.44, 0.28), rgb(0x0EA5E9));
    // Dorsal fin
    b.box_col(v3(0.0, 0.28, -0.05), v3(0.06, 0.20, 0.34), rgb(0x7DD3FC));
    // Bright golden eye
    b.ellipsoid(v3(-0.14, 0.08, 0.38), v3(0.06, 0.06, 0.06), 5, 6, rgb(0xFFD43B));
    b.ellipsoid(v3(0.14, 0.08, 0.38), v3(0.06, 0.06, 0.06), 5, 6, rgb(0xFFD43B));
    b
}

fn build_kicker_marker() -> Builder {
    let mut b = Builder::default();
    for side in [-2.5f32, 2.5] {
        b.frustum((side, 0.0), 0.0, 2.2, 0.10, 0.08, 6, rgb(0xFF9F1C), rgb(0xFFD43B));
        b.box_col(v3(side, 1.8, 0.0), v3(0.65, 0.45, 0.10), rgb(0xFFD43B));
    }
    b
}

fn build_puff() -> Builder {
    let mut b = Builder::default();
    b.ellipsoid_grad(v3(0.0, 0.0, 0.0), v3(1.0, 0.92, 1.0), 8, 10, rgb(0xC2D9F0), rgb(0xFFFFFF));
    b
}

fn build_particle() -> Builder {
    let mut b = Builder::default();
    b.ellipsoid(v3(0.0, 0.0, 0.0), v3(0.18, 0.18, 0.18), 4, 6, rgb(0xFFFFFF));
    b
}

// ---- Rolling Dynamic Snow Terrain Mesh -----------------------------------

const TERRAIN_NX: usize = 30;
const TERRAIN_NZ: usize = 46;
const CELL_X: f32 = 3.2;
const CELL_Z: f32 = 4.0;

pub struct TerrainMesh {
    mesh: Mesh,
    pos: Vec<f32>,
    nrm: Vec<f32>,
    col: Vec<u8>,
}

impl TerrainMesh {
    pub fn new() -> Self {
        let nv = (TERRAIN_NX + 1) * (TERRAIN_NZ + 1);
        let pos = vec![0.0f32; nv * 3];
        let nrm = vec![0.0f32; nv * 3];
        let uv = vec![0.0f32; nv * 2];
        let col = vec![255u8; nv * 4];
        let mut idx = Vec::with_capacity(TERRAIN_NX * TERRAIN_NZ * 6);
        let stride = (TERRAIN_NX + 1) as u16;
        for iz in 0..TERRAIN_NZ as u16 {
            for ix in 0..TERRAIN_NX as u16 {
                let a = iz * stride + ix;
                let b = a + stride;
                // Winding facing +Y
                idx.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        let mesh = unsafe {
            let mut m: Mesh = std::mem::zeroed();
            m.vertexCount = nv as i32;
            m.triangleCount = (idx.len() / 3) as i32;
            m.vertices = alloc_copy(&pos);
            m.normals = alloc_copy(&nrm);
            m.texcoords = alloc_copy(&uv);
            m.colors = alloc_copy(&col);
            m.indices = alloc_copy(&idx);
            ffi::UploadMesh(&mut m, true);
            m
        };
        Self { mesh, pos, nrm, col }
    }

    pub fn update(&mut self, mountain: &Mountain, center_x: f32, player_z: f32, ice: &[IcePatch], kickers: &[KickerRamp]) {
        // Snap grid to integer cell boundaries to prevent shimmering
        let gx0 = (center_x / CELL_X).floor() * CELL_X - (TERRAIN_NX as f32 * CELL_X * 0.5);
        let gz0 = ((player_z - 28.0) / CELL_Z).floor() * CELL_Z;

        let snow_main = rgb(0xF6FBFF);
        let snow_edge = rgb(0xD3E6FA);
        let ice_col = rgb(0x52D1FF);
        let kicker_col = rgb(0xFFF6D6);

        let mut vi = 0usize;
        for iz in 0..=TERRAIN_NZ {
            let z = gz0 + iz as f32 * CELL_Z;
            let cx = mountain.corridor_center(z);
            let hw = mountain.corridor_half_width(z);
            for ix in 0..=TERRAIN_NX {
                let x = gx0 + ix as f32 * CELL_X;
                let h = mountain.height(x, z, kickers);
                let n = mountain.normal(x, z, kickers);

                self.pos[vi * 3] = x;
                self.pos[vi * 3 + 1] = h;
                self.pos[vi * 3 + 2] = z;

                self.nrm[vi * 3] = n.x;
                self.nrm[vi * 3 + 1] = n.y;
                self.nrm[vi * 3 + 2] = n.z;

                // Subtle corridor piste tint + crisp glare ice tint + kicker highlight
                let edge_t = ((x - cx).abs() - (hw - 2.0)).max(0.0) / 14.0;
                let mut c = mix_col(snow_main, snow_edge, edge_t.clamp(0.0, 1.0));

                for patch in ice {
                    let nx = (x - patch.x) / patch.rx;
                    let nz = (z - patch.z) / patch.rz;
                    let d2 = nx * nx + nz * nz;
                    if d2 < 1.15 {
                        let k = (1.0 - d2 / 1.15).clamp(0.0, 1.0).powf(0.5);
                        c = mix_col(c, ice_col, k * 0.92);
                    }
                }
                for ramp in kickers {
                    let dz = z - ramp.z;
                    let dx = (x - ramp.x).abs();
                    if dz >= -ramp.length && dz <= 0.5 && dx <= ramp.width * 0.65 {
                        c = mix_col(c, kicker_col, 0.55);
                    }
                }

                self.col[vi * 4] = c.r;
                self.col[vi * 4 + 1] = c.g;
                self.col[vi * 4 + 2] = c.b;
                self.col[vi * 4 + 3] = 255;
                vi += 1;
            }
        }

        unsafe {
            ffi::UpdateMeshBuffer(self.mesh, 0, self.pos.as_ptr().cast(), (self.pos.len() * 4) as i32, 0);
            ffi::UpdateMeshBuffer(self.mesh, 2, self.nrm.as_ptr().cast(), (self.nrm.len() * 4) as i32, 0);
            ffi::UpdateMeshBuffer(self.mesh, 3, self.col.as_ptr().cast(), self.col.len() as i32, 0);
        }
    }

    pub fn draw(&self, gl: &mut Gl) {
        gl.draw_mesh(&self.mesh, &M4::ID, rgb(0xFFFFFF), 0.12, 0.04, 1.0);
    }
}

impl Drop for TerrainMesh {
    fn drop(&mut self) {
        unload_mesh(self.mesh);
    }
}

unsafe fn alloc_copy<T: Copy>(src: &[T]) -> *mut T {
    let bytes = std::mem::size_of_val(src) as u32;
    let ptr = ffi::MemAlloc(bytes) as *mut T;
    std::ptr::copy_nonoverlapping(src.as_ptr(), ptr, src.len());
    ptr
}
