//! Supercell-style chunky chibi penguin hero with articulated parts and
//! switchable Twin Skis vs Snowboard gear, stances, and animated accessories.
//!
//! Design language (Clash Royale / Brawl Stars inspired):
//! - Compact 1:2 hero proportions with plump chest, bold silhouette, thick brow
//! - Vivid contrasting palette: deep royal-navy feathers, warm cream belly,
//!   golden-orange chunky beak/feet, scarlet pom-pom beanie with teal-lens goggles,
//!   and a striped fluttering scarf.
//! - Twin Skis: forward alpine stance, twin neon-gold skis + ski poles.
//! - Snowboard: 62° sideways regular stance, wide flame-orange twin-tip board,
//!   outstretched balancing flippers (no poles).

use crate::m3::{v3, M4, V3};
use crate::mesh::{mix_col, rgb, unload_mesh, Builder};
use crate::render::Gl;
use raylib_sys::{Color, Mesh};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RideStyle {
    Skis,
    Snowboard,
}

impl RideStyle {
    pub fn toggle(self) -> Self {
        match self {
            RideStyle::Skis => RideStyle::Snowboard,
            RideStyle::Snowboard => RideStyle::Skis,
        }
    }

    pub fn index(self) -> usize {
        match self {
            RideStyle::Skis => 0,
            RideStyle::Snowboard => 1,
        }
    }

    pub fn from_index(i: usize) -> Self {
        if i == 1 {
            RideStyle::Snowboard
        } else {
            RideStyle::Skis
        }
    }

    pub fn max_speed(self) -> f32 {
        match self {
            RideStyle::Skis => 42.0,      // ~151 km/h cruise
            RideStyle::Snowboard => 39.5, // ~142 km/h cruise
        }
    }

    pub fn tuck_bonus(self) -> f32 {
        match self {
            RideStyle::Skis => 9.5,
            RideStyle::Snowboard => 8.0,
        }
    }

    pub fn turn_rate(self) -> f32 {
        match self {
            RideStyle::Skis => 1.0,
            RideStyle::Snowboard => 1.24,
        }
    }

    pub fn spin_rate(self) -> f32 {
        match self {
            RideStyle::Skis => 1.0,
            RideStyle::Snowboard => 1.32,
        }
    }

    pub fn trick_mult(self) -> f32 {
        match self {
            RideStyle::Skis => 1.0,
            RideStyle::Snowboard => 1.2,
        }
    }

    pub fn ice_grip(self) -> f32 {
        match self {
            RideStyle::Skis => 0.24,
            RideStyle::Snowboard => 0.16,
        }
    }
}

/// Live animation pose passed to the penguin renderer every frame.
#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub style: Option<RideStyle>,
    pub steer: f32,        // -1..1 carving left/right
    pub tuck: f32,         // 0..1 crouch tuck amount
    pub speed_norm: f32,   // 0..1 forward speed factor
    pub air_time: f32,     // >0 when airborne
    pub grab: bool,        // holding grab trick in air
    pub spin_yaw: f32,     // air spin radians
    pub flip_pitch: f32,   // air flip radians
    pub slope_pitch: f32,  // terrain downhill pitch
    pub crashed: f32,      // >0 when tumbling
    pub snowball: f32,     // >0 when packed into a rolling snowball (0..1 scale)
    pub time: f32,
}

pub struct PenguinRig {
    torso: Mesh,
    head: Mesh,
    wing_l: Mesh,
    wing_r: Mesh,
    scarf_tail: Mesh,
    foot_l: Mesh,
    foot_r: Mesh,
    ski_pair: Mesh,
    pole_l: Mesh,
    pole_r: Mesh,
    snowboard: Mesh,
    snowball: Mesh,
}

impl PenguinRig {
    pub fn build() -> Self {
        Self {
            torso: build_torso().upload(),
            head: build_head().upload(),
            wing_l: build_wing(-1.0).upload(),
            wing_r: build_wing(1.0).upload(),
            scarf_tail: build_scarf_tail().upload(),
            foot_l: build_foot(-1.0).upload(),
            foot_r: build_foot(1.0).upload(),
            ski_pair: build_skis().upload(),
            pole_l: build_pole(-1.0).upload(),
            pole_r: build_pole(1.0).upload(),
            snowboard: build_snowboard().upload(),
            snowball: build_snowball().upload(),
        }
    }

    pub fn draw(&self, gl: &mut Gl, world_pos: V3, base_yaw: f32, pose: &Pose, outline: f32) {
        let style = pose.style.unwrap_or(RideStyle::Skis);
        let white = rgb(0xFFFFFF);
        let ink = rgb(0x161B30);

        // If packed into a rolling snowball (Get Balled!)
        if pose.snowball > 0.01 {
            let s = 0.85 + pose.snowball * 0.75;
            let roll_angle = pose.time * 9.5;
            let ball_m = M4::scale(s, s, s)
                .then(&M4::pitch(roll_angle))
                .then(&M4::yaw(base_yaw))
                .then(&M4::translate(world_pos + v3(0.0, 0.72 * s, 0.0)));
            gl.draw_mesh(&self.snowball, &ball_m, white, 0.45, 0.05, 0.85);
            if outline > 0.0 {
                gl.draw_outline(&self.snowball, &ball_m, outline * 1.15, ink);
            }
            // Little feet poking out hilariously as it tumbles!
            let peek_m = M4::pitch(roll_angle + 0.6)
                .then(&M4::yaw(base_yaw))
                .then(&M4::translate(world_pos + v3(0.0, 0.72 * s, 0.0)));
            gl.draw_mesh(&self.foot_l, &M4::translate(v3(-0.22, 0.65 * s, 0.25)).then(&peek_m), white, 0.5, 0.0, 0.85);
            gl.draw_mesh(&self.foot_r, &M4::translate(v3(0.22, 0.65 * s, 0.25)).then(&peek_m), white, 0.5, 0.0, 0.85);
            return;
        }

        // Root board/rider transform: align with downhill slope, carve roll, and air tricks.
        let carve_roll = match style {
            RideStyle::Skis => -pose.steer * 0.40,
            RideStyle::Snowboard => -pose.steer * 0.54,
        };
        let crash_roll = if pose.crashed > 0.0 {
            (pose.time * 14.0).sin() * 1.1 + 1.25
        } else {
            0.0
        };
        let root = M4::roll(carve_roll + crash_roll)
            .then(&M4::pitch(pose.slope_pitch + pose.flip_pitch))
            .then(&M4::yaw(base_yaw + pose.spin_yaw))
            .then(&M4::translate(world_pos));

        // 1. Draw skis or snowboard anchored to snow contact plane
        match style {
            RideStyle::Skis => {
                // Slight scissor / cross when grabbing in air
                let gear_m = if pose.grab && pose.air_time > 0.0 {
                    M4::pitch(-0.18).then(&M4::translate(v3(0.0, 0.12, 0.0))).then(&root)
                } else {
                    root
                };
                gl.draw_mesh(&self.ski_pair, &gear_m, white, 0.55, 0.04, 0.85);
                if outline > 0.0 {
                    gl.draw_outline(&self.ski_pair, &gear_m, outline * 0.85, ink);
                }
            }
            RideStyle::Snowboard => {
                // Snowboard tilts smoothly on toe/heel edge and tweaks stylishly during Method grab
                let grab_m = if pose.grab && pose.air_time > 0.0 {
                    M4::roll(0.55)
                        .then(&M4::yaw(0.35))
                        .then(&M4::translate(v3(0.0, 0.16, 0.0)))
                        .then(&root)
                } else {
                    root
                };
                gl.draw_mesh(&self.snowboard, &grab_m, white, 0.55, 0.04, 0.85);
                if outline > 0.0 {
                    gl.draw_outline(&self.snowboard, &grab_m, outline * 0.9, ink);
                }
            }
        }

        // 2. Stance differences between Skis (forward) and Snowboard (62° sideways regular stance)
        let stance_yaw = match style {
            RideStyle::Skis => 0.0,
            RideStyle::Snowboard => -1.08, // sideways regular stance (left shoulder leads downhill)
        };
        let bob = if pose.air_time <= 0.0 && pose.crashed <= 0.0 {
            (pose.time * (5.5 + pose.speed_norm * 8.0)).sin() * (0.015 + pose.speed_norm * 0.025)
        } else {
            0.0
        };
        let crouch_y = -pose.tuck * 0.16 - if pose.grab { 0.10 } else { 0.0 } + bob;
        let lean_fwd = pose.tuck * 0.42 + pose.speed_norm * 0.12;

        // Feet mounted to board/skis
        let (fl_m, fr_m) = match style {
            RideStyle::Skis => (
                M4::translate(v3(-0.22, 0.11, 0.04)).then(&root),
                M4::translate(v3(0.22, 0.11, 0.04)).then(&root),
            ),
            RideStyle::Snowboard => (
                M4::yaw(stance_yaw)
                    .then(&M4::translate(v3(0.0, 0.11, 0.28)))
                    .then(&root),
                M4::yaw(stance_yaw)
                    .then(&M4::translate(v3(0.0, 0.11, -0.26)))
                    .then(&root),
            ),
        };
        gl.draw_mesh(&self.foot_l, &fl_m, white, 0.45, 0.0, 0.85);
        gl.draw_mesh(&self.foot_r, &fr_m, white, 0.45, 0.0, 0.85);
        if outline > 0.0 {
            gl.draw_outline(&self.foot_l, &fl_m, outline * 0.8, ink);
            gl.draw_outline(&self.foot_r, &fr_m, outline * 0.8, ink);
        }

        // Body/Torso transform
        let body_m = M4::pitch(lean_fwd)
            .then(&M4::yaw(stance_yaw))
            .then(&M4::translate(v3(0.0, 0.62 + crouch_y, 0.0)))
            .then(&root);

        gl.draw_mesh(&self.torso, &body_m, white, 0.55, 0.02, 0.85);
        if outline > 0.0 {
            gl.draw_outline(&self.torso, &body_m, outline, ink);
        }

        // Head turns back toward the downhill line even on a sideways snowboard!
        let head_look_yaw = -stance_yaw * 0.78 + pose.steer * 0.24;
        let head_pitch = -lean_fwd * 0.55 + if pose.air_time > 0.0 { -0.10 } else { 0.0 };
        let head_m = M4::pitch(head_pitch)
            .then(&M4::yaw(head_look_yaw))
            .then(&M4::translate(v3(0.0, 0.48, 0.03)))
            .then(&body_m);

        gl.draw_mesh(&self.head, &head_m, white, 0.65, 0.03, 0.85);
        if outline > 0.0 {
            gl.draw_outline(&self.head, &head_m, outline * 1.05, ink);
        }

        // Fluttering striped scarf tail streaming behind neck
        let flutter = (pose.time * (9.0 + pose.speed_norm * 14.0)).sin() * (0.14 + pose.speed_norm * 0.16);
        let scarf_lift = 0.22 + pose.speed_norm * 0.52;
        let scarf_m = M4::roll(flutter)
            .then(&M4::pitch(scarf_lift))
            .then(&M4::yaw(-stance_yaw * 0.9 - pose.steer * 0.38))
            .then(&M4::translate(v3(0.0, 0.34, -0.26)))
            .then(&body_m);
        gl.draw_mesh(&self.scarf_tail, &scarf_m, white, 0.5, 0.02, 0.85);
        if outline > 0.0 {
            gl.draw_outline(&self.scarf_tail, &scarf_m, outline * 0.8, ink);
        }

        // Wings / Flippers + optional Ski Poles
        let flap = if pose.air_time > 0.0 && !pose.grab {
            (pose.time * 16.0).sin() * 0.35 + 0.45
        } else {
            (pose.time * 5.0).sin() * 0.06
        };
        let (wl_roll, wr_roll, wl_pitch, wr_pitch) = match (style, pose.grab && pose.air_time > 0.0) {
            (_, true) => (-0.55, 0.55, 0.75, 0.75), // reaching down to grab!
            (RideStyle::Skis, false) => (
                0.28 + flap - pose.tuck * 0.45,
                -0.28 - flap + pose.tuck * 0.45,
                0.35 + pose.tuck * 0.75,
                0.35 + pose.tuck * 0.75,
            ),
            (RideStyle::Snowboard, false) => (
                // Wide stylish snowboarder balance arms
                0.78 + flap + pose.steer * 0.25 - pose.tuck * 0.35,
                -0.72 - flap + pose.steer * 0.25 + pose.tuck * 0.35,
                0.15 + pose.tuck * 0.3,
                -0.18 + pose.tuck * 0.3,
            ),
        };

        let wl_m = M4::pitch(wl_pitch)
            .then(&M4::roll(wl_roll))
            .then(&M4::translate(v3(-0.36, 0.14, 0.02)))
            .then(&body_m);
        let wr_m = M4::pitch(wr_pitch)
            .then(&M4::roll(wr_roll))
            .then(&M4::translate(v3(0.36, 0.14, 0.02)))
            .then(&body_m);

        gl.draw_mesh(&self.wing_l, &wl_m, white, 0.55, 0.02, 0.85);
        gl.draw_mesh(&self.wing_r, &wr_m, white, 0.55, 0.02, 0.85);
        if outline > 0.0 {
            gl.draw_outline(&self.wing_l, &wl_m, outline * 0.9, ink);
            gl.draw_outline(&self.wing_r, &wr_m, outline * 0.9, ink);
        }

        if style == RideStyle::Skis {
            let pole_pitch = if pose.tuck > 0.2 { -0.45 } else { 0.48 };
            let pl_m = M4::pitch(pole_pitch)
                .then(&M4::translate(v3(-0.18, -0.22, 0.06)))
                .then(&wl_m);
            let pr_m = M4::pitch(pole_pitch)
                .then(&M4::translate(v3(0.18, -0.22, 0.06)))
                .then(&wr_m);
            gl.draw_mesh(&self.pole_l, &pl_m, white, 0.4, 0.0, 0.85);
            gl.draw_mesh(&self.pole_r, &pr_m, white, 0.4, 0.0, 0.85);
        }
    }
}

impl Drop for PenguinRig {
    fn drop(&mut self) {
        for m in [
            self.torso,
            self.head,
            self.wing_l,
            self.wing_r,
            self.scarf_tail,
            self.foot_l,
            self.foot_r,
            self.ski_pair,
            self.pole_l,
            self.pole_r,
            self.snowboard,
            self.snowball,
        ] {
            unload_mesh(m);
        }
    }
}

// ---- Supercell-style sculptural penguin parts ------------------------------

const NAVY_DARK: Color = rgb(0x16294D);
const NAVY_MID: Color = rgb(0x23447A);
const NAVY_TOP: Color = rgb(0x315CA1);
const CREAM_BOT: Color = rgb(0xEAE0D0);
const CREAM_TOP: Color = rgb(0xFFFBF2);
const BEAK_BOT: Color = rgb(0xF57C00);
const BEAK_TOP: Color = rgb(0xFFBE2E);
const BEANIE_BOT: Color = rgb(0xC92A37);
const BEANIE_TOP: Color = rgb(0xFF4D5A);
const CUFF_COL: Color = rgb(0xFFF2D9);
const SCARF_A: Color = rgb(0x14B8A6);
const SCARF_B: Color = rgb(0xFFD147);
const GOGGLE_FRAME: Color = rgb(0xFFB703);
const GOGGLE_LENS: Color = rgb(0x38D9FF);
const GOGGLE_GLINT: Color = rgb(0xE0FAFF);
const BLUSH: Color = rgb(0xFF7D8E);
const BROW_COL: Color = rgb(0x111726);

fn build_torso() -> Builder {
    let mut b = Builder::default();
    // Plump, chunky pear-shaped body (Supercell rounded mass)
    b.ellipsoid_grad(v3(0.0, 0.0, 0.0), v3(0.41, 0.46, 0.37), 14, 18, NAVY_DARK, NAVY_MID);
    // Warm cream belly patch protruding slightly in front (+Z)
    b.ellipsoid_grad(v3(0.0, -0.04, 0.14), v3(0.32, 0.38, 0.28), 12, 16, CREAM_BOT, CREAM_TOP);
    // Cute stubby tail feather tuft at the back (-Z)
    let mut tail = Builder::default();
    tail.frustum((0.0, 0.0), 0.0, 0.22, 0.13, 0.03, 10, NAVY_DARK, NAVY_MID);
    b.append_transformed(&tail, &M4::pitch(-1.15).then(&M4::translate(v3(0.0, -0.25, -0.29))));
    // Thick striped scarf collar hugging the neck
    b.torus(v3(0.0, 0.34, 0.01), 0.29, 0.095, 18, 10, SCARF_A, SCARF_B);
    // Tiny racing bib buckle badge on chest for Supercell detail
    b.ellipsoid(v3(0.0, 0.19, 0.37), v3(0.08, 0.06, 0.04), 6, 8, GOGGLE_FRAME);
    b
}

fn build_head() -> Builder {
    let mut b = Builder::default();
    // Chunky, slightly wide hero head (Brawl Stars style expressive head)
    b.ellipsoid_grad(v3(0.0, 0.06, 0.0), v3(0.39, 0.36, 0.36), 14, 18, NAVY_MID, NAVY_TOP);

    // Classic heart/dual-oval cream face mask on front (+Z)
    b.ellipsoid_grad(v3(-0.11, 0.03, 0.21), v3(0.20, 0.22, 0.18), 10, 12, CREAM_BOT, CREAM_TOP);
    b.ellipsoid_grad(v3(0.11, 0.03, 0.21), v3(0.20, 0.22, 0.18), 10, 12, CREAM_BOT, CREAM_TOP);
    b.ellipsoid_grad(v3(0.0, -0.05, 0.23), v3(0.26, 0.19, 0.18), 10, 12, CREAM_BOT, CREAM_TOP);

    // Rosy Supercell cheeks
    b.ellipsoid(v3(-0.22, -0.04, 0.27), v3(0.075, 0.045, 0.04), 6, 8, BLUSH);
    b.ellipsoid(v3(0.22, -0.04, 0.27), v3(0.075, 0.045, 0.04), 6, 8, BLUSH);

    // Expressive large glossy eyes with crisp sclera, iris/pupil and specular glint
    for side in [-1.0f32, 1.0] {
        // White sclera
        b.ellipsoid(v3(side * 0.145, 0.085, 0.32), v3(0.088, 0.105, 0.055), 8, 10, rgb(0xFFFFFF));
        // Deep pupil
        b.ellipsoid(v3(side * 0.140, 0.080, 0.358), v3(0.056, 0.072, 0.035), 8, 10, BROW_COL);
        // Bright highlight dot
        b.ellipsoid(v3(side * 0.125 + 0.02, 0.112, 0.386), v3(0.022, 0.024, 0.015), 5, 6, rgb(0xFFFFFF));
        // Secondary small glint
        b.ellipsoid(v3(side * 0.155 - 0.015, 0.052, 0.384), v3(0.012, 0.012, 0.010), 4, 6, rgb(0xD8F6FF));

        // Signature Supercell thick heroic angled eyebrows (determined & playful!)
        let mut brow = Builder::default();
        brow.box_col(v3(0.0, 0.0, 0.0), v3(0.16, 0.052, 0.055), BROW_COL);
        b.append_transformed(
            &brow,
            &M4::roll(-side * 0.22).then(&M4::translate(v3(side * 0.145, 0.205, 0.335))),
        );
    }

    // Wide, chunky, cheerful golden-orange beak (upper & lower jaw for sculpted personality)
    let mut beak_u = Builder::default();
    beak_u.ellipsoid_grad(v3(0.0, 0.0, 0.0), v3(0.145, 0.068, 0.18), 8, 12, BEAK_BOT, BEAK_TOP);
    b.append_transformed(&beak_u, &M4::pitch(0.08).then(&M4::translate(v3(0.0, -0.015, 0.39))));
    let mut beak_l = Builder::default();
    beak_l.ellipsoid_grad(v3(0.0, 0.0, 0.0), v3(0.11, 0.045, 0.13), 6, 10, rgb(0xD95D00), BEAK_BOT);
    b.append_transformed(&beak_l, &M4::pitch(-0.14).then(&M4::translate(v3(0.0, -0.065, 0.35))));

    // Scarlet knitted beanie dome tilted jauntily back
    let mut hat = Builder::default();
    hat.ellipsoid_grad(v3(0.0, 0.08, 0.0), v3(0.385, 0.28, 0.375), 10, 16, BEANIE_BOT, BEANIE_TOP);
    // Chunky cream ribbed cuff
    hat.torus(v3(0.0, -0.02, 0.0), 0.365, 0.072, 18, 8, CUFF_COL, mix_col(CUFF_COL, rgb(0xE8D3B0), 0.45));
    // Oversized fluffy pom-pom on top
    hat.ellipsoid_grad(v3(0.0, 0.37, -0.04), v3(0.145, 0.145, 0.145), 8, 12, rgb(0xE6DCCB), rgb(0xFFFFFF));

    // Chunky Supercell ski goggles resting right on the beanie cuff!
    // Goggle strap wrapping around hat
    hat.torus(v3(0.0, 0.055, 0.0), 0.382, 0.032, 18, 6, rgb(0x1E293B), rgb(0x1E293B));
    // Twin rounded goggle housings with bright gold rims and cyan mirror lenses
    for side in [-1.0f32, 1.0] {
        let mut gog = Builder::default();
        gog.ellipsoid(v3(0.0, 0.0, 0.0), v3(0.135, 0.102, 0.068), 8, 12, GOGGLE_FRAME);
        gog.ellipsoid_grad(v3(0.0, 0.0, 0.038), v3(0.106, 0.076, 0.046), 8, 10, rgb(0x0284C7), GOGGLE_LENS);
        // Diagonal lens reflection highlight
        gog.box_col(v3(-0.028, 0.022, 0.078), v3(0.055, 0.022, 0.015), GOGGLE_GLINT);
        hat.append_transformed(
            &gog,
            &M4::yaw(side * 0.26).then(&M4::translate(v3(side * 0.125, 0.065, 0.365))),
        );
    }
    // Bridge between goggle lenses
    hat.box_col(v3(0.0, 0.065, 0.39), v3(0.09, 0.045, 0.05), GOGGLE_FRAME);

    b.append_transformed(&hat, &M4::pitch(-0.18).then(&M4::translate(v3(0.0, 0.23, -0.03))));
    b
}

fn build_wing(side: f32) -> Builder {
    let mut b = Builder::default();
    // Chunky sculpted flipper pivoting at shoulder (0,0,0)
    b.ellipsoid_grad(v3(side * 0.12, -0.16, 0.0), v3(0.085, 0.27, 0.14), 10, 12, NAVY_DARK, NAVY_TOP);
    // Warm mitten cuff accent near tip for visual flair
    b.ellipsoid(v3(side * 0.14, -0.34, 0.01), v3(0.075, 0.085, 0.10), 6, 8, BEANIE_TOP);
    b
}

fn build_scarf_tail() -> Builder {
    let mut b = Builder::default();
    // Segmented tapered scarf tail flowing behind (-Z)
    b.box_col(v3(0.0, 0.0, -0.15), v3(0.22, 0.055, 0.30), SCARF_A);
    b.box_col(v3(0.0, -0.02, -0.40), v3(0.20, 0.050, 0.24), SCARF_B);
    b.box_col(v3(0.0, -0.05, -0.62), v3(0.18, 0.045, 0.22), SCARF_A);
    // Fringe tassels
    for i in -1..=1 {
        b.box_col(v3(i as f32 * 0.06, -0.06, -0.78), v3(0.03, 0.03, 0.12), SCARF_B);
    }
    b
}

fn build_foot(_side: f32) -> Builder {
    let mut b = Builder::default();
    b.ellipsoid_grad(v3(0.0, 0.02, 0.07), v3(0.13, 0.065, 0.19), 8, 10, BEAK_BOT, BEAK_TOP);
    b
}

fn build_skis() -> Builder {
    let mut b = Builder::default();
    // Twin vibrant freestyle skis: bright gold top, electric-blue center graphic, charcoal edges
    for side in [-1.0f32, 1.0] {
        let mut ski = Builder::default();
        ski.board_deck(2.05, 0.20, 0.045, 0.18, rgb(0xFFD43B), rgb(0x1D4ED8), rgb(0x1E293B));
        // Binding boot clamp
        ski.box_col(v3(0.0, 0.045, 0.02), v3(0.16, 0.05, 0.34), rgb(0x2B3448));
        b.append_transformed(&ski, &M4::translate(v3(side * 0.22, 0.03, 0.0)));
    }
    b
}

fn build_pole(_side: f32) -> Builder {
    let mut b = Builder::default();
    // Grip handle at (0,0,0), shaft extending along -Y
    b.frustum((0.0, 0.0), -0.14, 0.06, 0.032, 0.036, 8, rgb(0xFF6B35), rgb(0xFF8C42));
    b.frustum((0.0, 0.0), -1.05, -0.14, 0.016, 0.020, 6, rgb(0x1F2937), rgb(0x374151));
    // Snow basket near tip
    b.frustum((0.0, 0.0), -0.94, -0.90, 0.085, 0.075, 10, rgb(0x38BDF8), rgb(0x7DD3FC));
    b
}

fn build_snowboard() -> Builder {
    let mut b = Builder::default();
    // Wide twin-tip freestyle snowboard: fiery orange deck, cyan racing stripe, deep navy base
    b.board_deck(1.92, 0.56, 0.055, 0.22, rgb(0xFF6B2B), rgb(0x06B6D4), rgb(0x1E293B));
    // Bold racing chevron graphic
    b.box_col(v3(0.0, 0.032, 0.42), v3(0.32, 0.012, 0.16), rgb(0xFFD43B));
    b.box_col(v3(0.0, 0.032, -0.42), v3(0.32, 0.012, 0.16), rgb(0xFFD43B));
    // Two angled snowboard bindings
    for z in [0.28f32, -0.26] {
        let mut bind = Builder::default();
        bind.box_col(v3(0.0, 0.05, 0.0), v3(0.22, 0.06, 0.30), rgb(0x273449));
        bind.box_col(v3(0.0, 0.11, -0.11), v3(0.18, 0.10, 0.05), rgb(0xE63946));
        b.append_transformed(&bind, &M4::yaw(-1.08).then(&M4::translate(v3(0.0, 0.02, z))));
    }
    b
}

fn build_snowball() -> Builder {
    let mut b = Builder::default();
    // Lumpy cartoon snowball made of overlapping off-white/ice-blue spheres
    b.ellipsoid_grad(v3(0.0, 0.0, 0.0), v3(0.74, 0.72, 0.74), 12, 16, rgb(0xB8D8F8), rgb(0xFFFFFF));
    for (p, r) in [
        (v3(0.32, 0.22, 0.20), 0.36),
        (v3(-0.34, -0.18, 0.26), 0.34),
        (v3(0.15, -0.32, -0.28), 0.35),
        (v3(-0.24, 0.30, -0.22), 0.33),
    ] {
        b.ellipsoid_grad(p, v3(r, r, r), 8, 10, rgb(0xCBE4FC), rgb(0xFFFFFF));
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_differ_meaningfully() {
        assert!(RideStyle::Skis.max_speed() > RideStyle::Snowboard.max_speed());
        assert!(RideStyle::Snowboard.turn_rate() > RideStyle::Skis.turn_rate());
        assert!(RideStyle::Snowboard.trick_mult() > RideStyle::Skis.trick_mult());
        assert_eq!(RideStyle::Skis.toggle(), RideStyle::Snowboard);
        assert_eq!(RideStyle::Snowboard.toggle(), RideStyle::Skis);
    }

    #[test]
    fn procedural_penguin_meshes_have_geometry() {
        assert!(build_torso().verts() > 100);
        assert!(build_head().verts() > 200);
        assert!(build_skis().verts() > 100);
        assert!(build_snowboard().verts() > 80);
    }
}
