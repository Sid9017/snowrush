//! Procedural 3D mesh builder with smooth vertex shading, chunky stylized
//! primitives for Supercell-inspired characters and alpine props, and safe
//! raylib GPU mesh upload.

use crate::m3::{v3, M4, V3};
use raylib_sys::{self as ffi, Color, Mesh};
use std::f32::consts::{PI, TAU};

pub const fn rgb(hex: u32) -> Color {
    Color {
        r: (hex >> 16) as u8,
        g: (hex >> 8) as u8,
        b: hex as u8,
        a: 255,
    }
}

pub fn mix_col(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    }
}

#[derive(Clone, Default)]
pub struct Builder {
    pub pos: Vec<f32>,
    pub nrm: Vec<f32>,
    pub uv: Vec<f32>,
    pub col: Vec<u8>,
    pub idx: Vec<u16>,
}

impl Builder {
    pub fn verts(&self) -> usize {
        self.pos.len() / 3
    }

    pub fn vert(&mut self, p: V3, n: V3, uv: (f32, f32), c: Color) -> u16 {
        let i = self.verts() as u16;
        self.pos.extend(p.arr());
        let nn = n.norm();
        self.nrm.extend(nn.arr());
        self.uv.extend([uv.0, uv.1]);
        self.col.extend([c.r, c.g, c.b, c.a]);
        i
    }

    pub fn quad(&mut self, q: [V3; 4], c: Color) {
        let n = (q[1] - q[0]).cross(q[2] - q[0]).norm();
        let i0 = self.vert(q[0], n, (0.0, 0.0), c);
        let i1 = self.vert(q[1], n, (1.0, 0.0), c);
        let i2 = self.vert(q[2], n, (1.0, 1.0), c);
        let i3 = self.vert(q[3], n, (0.0, 1.0), c);
        self.idx.extend([i0, i1, i2, i0, i2, i3]);
    }

    /// Append another builder transformed by `m`.
    pub fn append_transformed(&mut self, other: &Builder, m: &M4) {
        let base = self.verts() as u16;
        for c in other.pos.chunks_exact(3) {
            let p = m.point(v3(c[0], c[1], c[2]));
            self.pos.extend(p.arr());
        }
        for c in other.nrm.chunks_exact(3) {
            let n = m.dir(v3(c[0], c[1], c[2])).norm();
            self.nrm.extend(n.arr());
        }
        self.uv.extend_from_slice(&other.uv);
        self.col.extend_from_slice(&other.col);
        self.idx.extend(other.idx.iter().map(|&i| base + i));
    }

    /// Smooth ellipsoid with vertical gradient (bottom -> top color).
    pub fn ellipsoid_grad(
        &mut self,
        center: V3,
        radii: V3,
        rings: usize,
        segs: usize,
        col_bot: Color,
        col_top: Color,
    ) {
        let base = self.verts() as u16;
        let stride = (segs + 1) as u16;
        for r in 0..=rings {
            let v = r as f32 / rings as f32;
            let phi = v * PI;
            let sp = phi.sin();
            let cp = phi.cos();
            let c = mix_col(col_bot, col_top, 1.0 - v);
            for s in 0..=segs {
                let u = s as f32 / segs as f32;
                let theta = u * TAU;
                let (st, ct) = theta.sin_cos();
                let dir = v3(sp * ct, cp, sp * st);
                let p = v3(
                    center.x + dir.x * radii.x,
                    center.y + dir.y * radii.y,
                    center.z + dir.z * radii.z,
                );
                let n = v3(
                    dir.x / radii.x.max(1e-4),
                    dir.y / radii.y.max(1e-4),
                    dir.z / radii.z.max(1e-4),
                )
                .norm();
                self.vert(p, n, (u, v), c);
            }
        }
        for r in 0..rings as u16 {
            for s in 0..segs as u16 {
                let a = base + r * stride + s;
                let b = a + stride;
                // Winding outward (CCW from outside)
                self.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }

    pub fn ellipsoid(&mut self, center: V3, radii: V3, rings: usize, segs: usize, col: Color) {
        self.ellipsoid_grad(center, radii, rings, segs, col, col);
    }

    /// Tapered closed cylinder/cone frustum along Y from `y0` to `y1`.
    pub fn frustum(
        &mut self,
        center_xz: (f32, f32),
        y0: f32,
        y1: f32,
        r0: f32,
        r1: f32,
        segs: usize,
        col_bot: Color,
        col_top: Color,
    ) {
        let (cx, cz) = center_xz;
        let dy = (y1 - y0).max(1e-4);
        let slope = (r0 - r1) / dy;
        let base = self.verts() as u16;
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let a = u * TAU;
            let (s, c) = a.sin_cos();
            let n = v3(c, slope, s).norm();
            self.vert(v3(cx + c * r0, y0, cz + s * r0), n, (u, 0.0), col_bot);
            self.vert(v3(cx + c * r1, y1, cz + s * r1), n, (u, 1.0), col_top);
        }
        for i in 0..segs as u16 {
            let b0 = base + i * 2;
            let t0 = b0 + 1;
            let b1 = b0 + 2;
            let t1 = b0 + 3;
            self.idx.extend([b0, t0, b1, b1, t0, t1]);
        }
        if r0 > 1e-4 {
            let c_idx = self.vert(v3(cx, y0, cz), v3(0.0, -1.0, 0.0), (0.5, 0.5), col_bot);
            let ring = self.verts() as u16;
            for i in 0..=segs {
                let a = i as f32 / segs as f32 * TAU;
                let (s, c) = a.sin_cos();
                self.vert(v3(cx + c * r0, y0, cz + s * r0), v3(0.0, -1.0, 0.0), (0.5, 0.5), col_bot);
            }
            for i in 0..segs as u16 {
                self.idx.extend([c_idx, ring + i, ring + i + 1]);
            }
        }
        if r1 > 1e-4 {
            let c_idx = self.vert(v3(cx, y1, cz), v3(0.0, 1.0, 0.0), (0.5, 0.5), col_top);
            let ring = self.verts() as u16;
            for i in 0..=segs {
                let a = i as f32 / segs as f32 * TAU;
                let (s, c) = a.sin_cos();
                self.vert(v3(cx + c * r1, y1, cz + s * r1), v3(0.0, 1.0, 0.0), (0.5, 0.5), col_top);
            }
            for i in 0..segs as u16 {
                self.idx.extend([c_idx, ring + i + 1, ring + i]);
            }
        }
    }

    /// Axis-aligned box centered at `center` with full dimensions `size`.
    pub fn box_col(&mut self, center: V3, size: V3, col: Color) {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let (x0, x1) = (center.x - hx, center.x + hx);
        let (y0, y1) = (center.y - hy, center.y + hy);
        let (z0, z1) = (center.z - hz, center.z + hz);
        // +Z
        self.quad([v3(x0, y0, z1), v3(x1, y0, z1), v3(x1, y1, z1), v3(x0, y1, z1)], col);
        // -Z
        self.quad([v3(x1, y0, z0), v3(x0, y0, z0), v3(x0, y1, z0), v3(x1, y1, z0)], col);
        // +X
        self.quad([v3(x1, y0, z1), v3(x1, y0, z0), v3(x1, y1, z0), v3(x1, y1, z1)], col);
        // -X
        self.quad([v3(x0, y0, z0), v3(x0, y0, z1), v3(x0, y1, z1), v3(x0, y1, z0)], col);
        // +Y
        self.quad([v3(x0, y1, z1), v3(x1, y1, z1), v3(x1, y1, z0), v3(x0, y1, z0)], col);
        // -Y
        self.quad([v3(x0, y0, z0), v3(x1, y0, z0), v3(x1, y0, z1), v3(x0, y0, z1)], col);
    }

    /// Smooth torus ring lying in the XZ plane around `center`.
    pub fn torus(
        &mut self,
        center: V3,
        major: f32,
        minor: f32,
        major_segs: usize,
        minor_segs: usize,
        col_a: Color,
        col_b: Color,
    ) {
        let base = self.verts() as u16;
        let stride = (minor_segs + 1) as u16;
        for i in 0..=major_segs {
            let u = i as f32 / major_segs as f32;
            let theta = u * TAU;
            let (st, ct) = theta.sin_cos();
            let stripe = if ((i / 2) % 2) == 0 { col_a } else { col_b };
            for j in 0..=minor_segs {
                let v = j as f32 / minor_segs as f32;
                let phi = v * TAU;
                let (sp, cp) = phi.sin_cos();
                let r = major + minor * cp;
                let p = v3(center.x + r * ct, center.y + minor * sp, center.z + r * st);
                let n = v3(cp * ct, sp, cp * st).norm();
                self.vert(p, n, (u, v), stripe);
            }
        }
        for i in 0..major_segs as u16 {
            for j in 0..minor_segs as u16 {
                let a = base + i * stride + j;
                let b = a + stride;
                self.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }

    /// Rounded twin-tip ski or snowboard deck along Z with upturned nose/tail.
    pub fn board_deck(
        &mut self,
        length: f32,
        width: f32,
        thick: f32,
        tip_lift: f32,
        col_top: Color,
        col_stripe: Color,
        col_edge: Color,
    ) {
        let segs = 14usize;
        let mut pts_top_l = Vec::with_capacity(segs + 1);
        let mut pts_top_r = Vec::with_capacity(segs + 1);
        let mut pts_bot_l = Vec::with_capacity(segs + 1);
        let mut pts_bot_r = Vec::with_capacity(segs + 1);

        for i in 0..=segs {
            let t = i as f32 / segs as f32; // 0 = back (-Z), 1 = front (+Z)
            let s = (t - 0.5) * 2.0; // -1..1
            let z = s * length * 0.5;
            // Taper gently at nose and tail, slight hourglass waist in middle
            let end_round = (1.0 - s.powi(6)).max(0.18).powf(0.45);
            let waist = 1.0 - 0.08 * (1.0 - s * s);
            let hw = width * 0.5 * end_round * waist;
            let lift = if s.abs() > 0.68 {
                let k = (s.abs() - 0.68) / 0.32;
                k * k * tip_lift
            } else {
                0.0
            };
            pts_top_l.push(v3(-hw, lift + thick * 0.5, z));
            pts_top_r.push(v3(hw, lift + thick * 0.5, z));
            pts_bot_l.push(v3(-hw, lift - thick * 0.5, z));
            pts_bot_r.push(v3(hw, lift - thick * 0.5, z));
        }

        for i in 0..segs {
            let top_c = if i == segs / 2 || i == segs / 2 - 1 || i == segs - 2 {
                col_stripe
            } else {
                col_top
            };
            // Top face
            self.quad(
                [pts_top_l[i], pts_top_l[i + 1], pts_top_r[i + 1], pts_top_r[i]],
                top_c,
            );
            // Bottom face
            self.quad(
                [pts_bot_l[i], pts_bot_r[i], pts_bot_r[i + 1], pts_bot_l[i + 1]],
                col_edge,
            );
            // Left edge
            self.quad(
                [pts_bot_l[i], pts_bot_l[i + 1], pts_top_l[i + 1], pts_top_l[i]],
                col_edge,
            );
            // Right edge
            self.quad(
                [pts_bot_r[i + 1], pts_bot_r[i], pts_top_r[i], pts_top_r[i + 1]],
                col_edge,
            );
        }
        // End caps
        self.quad([pts_bot_l[0], pts_top_l[0], pts_top_r[0], pts_bot_r[0]], col_edge);
        self.quad(
            [pts_bot_r[segs], pts_top_r[segs], pts_top_l[segs], pts_bot_l[segs]],
            col_edge,
        );
    }

    /// Upload into a raylib GPU Mesh (non-dynamic static mesh).
    pub fn upload(&self) -> Mesh {
        assert!(self.verts() <= u16::MAX as usize, "mesh exceeds u16 indices");
        unsafe {
            let mut m: Mesh = std::mem::zeroed();
            m.vertexCount = self.verts() as i32;
            m.triangleCount = (self.idx.len() / 3) as i32;
            m.vertices = alloc_copy(&self.pos);
            m.normals = alloc_copy(&self.nrm);
            m.texcoords = alloc_copy(&self.uv);
            m.colors = alloc_copy(&self.col);
            m.indices = alloc_copy(&self.idx);
            ffi::UploadMesh(&mut m, false);
            m
        }
    }
}

unsafe fn alloc_copy<T: Copy>(src: &[T]) -> *mut T {
    if src.is_empty() {
        return std::ptr::null_mut();
    }
    let bytes = std::mem::size_of_val(src) as u32;
    let ptr = ffi::MemAlloc(bytes) as *mut T;
    std::ptr::copy_nonoverlapping(src.as_ptr(), ptr, src.len());
    ptr
}

pub fn unload_mesh(m: Mesh) {
    unsafe { ffi::UnloadMesh(m) };
}
