//! 640x480 virtual canvas with DPI-aware on-demand CJK/Latin font atlases
//! (adapted from gizlet/lights-on & gizlet/overeaten) and crisp 2D UI primitives.

use raylib_sys::{self as ffi, Camera2D, Color, Font, GlyphInfo, Image, Rectangle, Texture2D, Vector2};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::path::PathBuf;
use std::sync::OnceLock;

pub const W: f32 = 640.0;
pub const H: f32 = 480.0;

static FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/NotoSansSC-Bold-subset.otf");

fn font_data() -> &'static [u8] {
    static SHARED: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    SHARED
        .get_or_init(|| {
            let directory = PathBuf::from(std::env::var_os("GIZLET_FONT_DIR")?);
            std::fs::read(directory.join("GizletSans-Bold.ttf")).ok()
        })
        .as_deref()
        .unwrap_or(FONT_BYTES)
}

pub const fn rgb(hex: u32) -> Color {
    Color {
        r: (hex >> 16) as u8,
        g: (hex >> 8) as u8,
        b: hex as u8,
        a: 255,
    }
}

pub fn fade(c: Color, a: f32) -> Color {
    Color {
        a: (c.a as f32 * a.clamp(0.0, 1.0)) as u8,
        ..c
    }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color {
        r: l(a.r, b.r),
        g: l(a.g, b.g),
        b: l(a.b, b.b),
        a: l(a.a, b.a),
    }
}

pub fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

#[derive(Clone, Copy)]
pub struct View {
    pub zoom: f32,
    pub ox: f32,
    pub oy: f32,
    pub px: f32,
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

thread_local! {
    static FONTS: RefCell<Fonts> = RefCell::new(Fonts::default());
    static EDGES: std::cell::Cell<(f32, f32, f32, f32)> = const { std::cell::Cell::new((0.0, 0.0, W, H)) };
}

pub fn edges() -> (f32, f32, f32, f32) {
    EDGES.with(|e| e.get())
}

fn surface() -> (f32, f32, f32) {
    unsafe {
        if cfg!(target_os = "macos") {
            (ffi::GetRenderWidth() as f32, ffi::GetRenderHeight() as f32, 1.0)
        } else {
            (
                ffi::GetScreenWidth() as f32,
                ffi::GetScreenHeight() as f32,
                ffi::GetWindowScaleDPI().x.max(1.0),
            )
        }
    }
}

pub fn begin_frame() -> View {
    let (sw, sh, dpi) = surface();
    let zoom = (sw / W).min(sh / H).max(0.05);
    let view = View {
        zoom,
        ox: ((sw - W * zoom) / 2.0).floor(),
        oy: ((sh - H * zoom) / 2.0).floor(),
        px: zoom * dpi,
    };
    EDGES.with(|e| {
        e.set((
            -view.ox / zoom,
            -view.oy / zoom,
            (sw - view.ox) / zoom,
            (sh - view.oy) / zoom,
        ))
    });
    FONTS.with(|f| f.borrow_mut().frame(view.px));
    view
}

pub fn camera(view: View, shake: (f32, f32)) -> Camera2D {
    Camera2D {
        offset: v(view.ox + shake.0 * view.zoom, view.oy + shake.1 * view.zoom),
        target: v(0.0, 0.0),
        rotation: 0.0,
        zoom: view.zoom,
    }
}

pub fn unload() {
    FONTS.with(|f| {
        let mut f = f.borrow_mut();
        for t in f.retired.drain(..) {
            unsafe { ffi::UnloadTexture(t) };
        }
        for (_, a) in f.atlases.drain() {
            if let Some(t) = a.texture {
                unsafe { ffi::UnloadTexture(t) };
            }
        }
    });
}

// ---- Shapes --------------------------------------------------------------

pub fn rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    if w <= 0.0 || h <= 0.0 || c.a == 0 {
        return;
    }
    unsafe { ffi::DrawRectangleRec(Rectangle { x, y, width: w, height: h }, c) }
}

pub fn grad_v(x: f32, y: f32, w: f32, h: f32, top: Color, bot: Color) {
    unsafe {
        ffi::DrawRectangleGradientV(x.floor() as i32, y.floor() as i32, w.ceil() as i32, h.ceil() as i32, top, bot);
    }
}

pub fn grad_h(x: f32, y: f32, w: f32, h: f32, left: Color, right: Color) {
    unsafe {
        ffi::DrawRectangleGradientH(
            x.floor() as i32,
            y.floor() as i32,
            w.ceil() as i32,
            h.ceil() as i32,
            left,
            right,
        );
    }
}

pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    if w <= 0.0 || h <= 0.0 || c.a == 0 {
        return;
    }
    let round = (2.0 * r / w.min(h)).clamp(0.0, 1.0);
    unsafe { ffi::DrawRectangleRounded(Rectangle { x, y, width: w, height: h }, round, 6, c) }
}

pub fn rrect_lines(x: f32, y: f32, w: f32, h: f32, r: f32, thick: f32, c: Color) {
    if w <= 0.0 || h <= 0.0 || c.a == 0 {
        return;
    }
    let round = (2.0 * r / w.min(h)).clamp(0.0, 1.0);
    unsafe { ffi::DrawRectangleRoundedLinesEx(Rectangle { x, y, width: w, height: h }, round, 6, thick, c) }
}

pub fn circle(x: f32, y: f32, r: f32, c: Color) {
    if r <= 0.0 || c.a == 0 {
        return;
    }
    unsafe { ffi::DrawCircleV(v(x, y), r, c) }
}

pub fn ring(x: f32, y: f32, inner: f32, outer: f32, start_deg: f32, end_deg: f32, c: Color) {
    if c.a == 0 || (end_deg - start_deg).abs() < 0.1 {
        return;
    }
    unsafe { ffi::DrawRing(v(x, y), inner, outer, start_deg, end_deg, 28, c) }
}

pub fn triangle(a: Vector2, b: Vector2, c: Vector2, col: Color) {
    unsafe { ffi::DrawTriangle(a, b, c, col) }
}

// ---- Dynamic Font Atlas --------------------------------------------------

const PAD: i32 = 2;

struct Atlas {
    px: i32,
    width: i32,
    height: i32,
    pixels: Vec<u8>,
    recs: Vec<Rectangle>,
    glyphs: Vec<GlyphInfo>,
    asked: HashSet<char>,
    row: (i32, i32, i32),
    texture: Option<Texture2D>,
    stale: bool,
}

impl Atlas {
    fn new(px: i32) -> Self {
        Self {
            px,
            width: 512,
            height: 0,
            pixels: Vec::new(),
            recs: Vec::new(),
            glyphs: Vec::new(),
            asked: HashSet::new(),
            row: (0, 0, 0),
            texture: None,
            stale: false,
        }
    }

    fn add(&mut self, s: &str) {
        let new: Vec<i32> = s.chars().filter(|&c| self.asked.insert(c)).map(|c| c as i32).collect();
        if new.is_empty() {
            return;
        }
        let mut found = 0;
        let data = font_data();
        unsafe {
            let glyphs = ffi::LoadFontData(
                data.as_ptr(),
                data.len() as i32,
                self.px,
                new.as_ptr(),
                new.len() as i32,
                ffi::FontType::FONT_DEFAULT as i32,
                &mut found,
            );
            if !glyphs.is_null() {
                for g in std::slice::from_raw_parts(glyphs, found.max(0) as usize) {
                    self.place(g);
                }
                ffi::UnloadFontData(glyphs, found);
            }
        }
    }

    fn place(&mut self, g: &GlyphInfo) {
        let (w, h) = (g.image.width.max(0), g.image.height.max(0));
        if self.row.0 > 0 && self.row.0 + w + 2 * PAD > self.width {
            self.row = (0, self.row.1 + self.row.2, 0);
        }
        let bottom = self.row.1 + h + 2 * PAD;
        if bottom > self.height {
            let mut height = self.height.max(32);
            while height < bottom {
                height *= 2;
            }
            let added = ((height - self.height) * self.width) as usize;
            self.pixels.extend([255u8, 0].repeat(added));
            self.height = height;
        }
        let (x0, y0) = (self.row.0 + PAD, self.row.1 + PAD);
        if !g.image.data.is_null() && w > 0 {
            let src = unsafe { std::slice::from_raw_parts(g.image.data as *const u8, (w * h) as usize) };
            for (y, line) in src.chunks_exact(w as usize).enumerate() {
                let at = ((y0 as usize + y) * self.width as usize + x0 as usize) * 2;
                for (x, &alpha) in line.iter().enumerate() {
                    self.pixels[at + x * 2 + 1] = alpha;
                }
            }
        }
        self.recs.push(Rectangle {
            x: x0 as f32,
            y: y0 as f32,
            width: w as f32,
            height: h as f32,
        });
        let image = Image {
            data: std::ptr::null_mut(),
            width: 0,
            height: 0,
            mipmaps: 0,
            format: 0,
        };
        self.glyphs.push(GlyphInfo { image, ..*g });
        self.row.0 += w + 2 * PAD;
        self.row.2 = self.row.2.max(h + 2 * PAD);
        self.stale = true;
    }

    fn upload(&mut self) -> Option<Texture2D> {
        if self.glyphs.is_empty() {
            return None;
        }
        let image = Image {
            data: self.pixels.as_mut_ptr().cast(),
            width: self.width,
            height: self.height,
            mipmaps: 1,
            format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_GRAY_ALPHA as i32,
        };
        let texture = unsafe { ffi::LoadTextureFromImage(image) };
        unsafe { ffi::SetTextureFilter(texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32) };
        self.stale = false;
        self.texture.replace(texture)
    }

    fn font(&self) -> Font {
        Font {
            baseSize: self.px,
            glyphCount: self.glyphs.len() as i32,
            glyphPadding: PAD,
            texture: self.texture.unwrap_or_default(),
            recs: self.recs.as_ptr().cast_mut(),
            glyphs: self.glyphs.as_ptr().cast_mut(),
        }
    }
}

#[derive(Default)]
struct Fonts {
    px: f32,
    atlases: HashMap<i32, Atlas>,
    retired: Vec<Texture2D>,
}

impl Fonts {
    fn frame(&mut self, px: f32) {
        for t in self.retired.drain(..) {
            unsafe { ffi::UnloadTexture(t) };
        }
        if (px - self.px).abs() > 1e-3 {
            for (_, a) in self.atlases.drain() {
                if let Some(t) = a.texture {
                    unsafe { ffi::UnloadTexture(t) };
                }
            }
            self.px = px;
        }
    }

    fn get(&mut self, size: f32, s: &str, draw: bool) -> Font {
        let want = (size * self.px).max(1.0);
        let px = (2f32.powf((want.log2() * 6.0).round() / 6.0).round() as i32).clamp(10, 220);
        let a = self.atlases.entry(px).or_insert_with(|| Atlas::new(px));
        a.add(s);
        if a.texture.is_none() || (draw && a.stale) {
            self.retired.extend(a.upload());
        }
        a.font()
    }
}

pub fn text(s: &str, x: f32, y: f32, size: f32, color: Color, align: Align) -> f32 {
    let Ok(c) = CString::new(s) else { return 0.0 };
    FONTS.with(|f| {
        let font = f.borrow_mut().get(size, s, true);
        unsafe {
            let w = ffi::MeasureTextEx(font, c.as_ptr(), size, 0.0).x;
            let x = match align {
                Align::Left => x,
                Align::Center => x - w / 2.0,
                Align::Right => x - w,
            };
            ffi::DrawTextEx(font, c.as_ptr(), v(x.round(), y.round()), size, 0.0, color);
            w
        }
    })
}

pub fn text_shadow(s: &str, x: f32, y: f32, size: f32, color: Color, shadow: Color, d: f32, align: Align) -> f32 {
    text(s, x + d, y + d, size, shadow, align);
    text(s, x, y, size, color, align)
}

pub fn text_outline(s: &str, x: f32, y: f32, size: f32, color: Color, outline: Color, d: f32, align: Align) -> f32 {
    for (ox, oy) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d), (-d * 0.7, d * 0.7), (d * 0.7, d * 0.7)] {
        text(s, x + ox, y + oy, size, outline, align);
    }
    text(s, x, y, size, color, align)
}
