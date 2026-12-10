//! Core Frostbeaks-inspired downhill gameplay simulation:
//! carving, tucking, glare ice, kickers, spins/flips/grabs, smashable combo
//! glue, snowballing on boulder clips, herring collectibles, twin-ski vs
//! snowboard handling, live trail ribbons, particles, and the chasing avalanche.

use crate::m3::{v3, V3};
use crate::mesh::rgb;
use crate::penguin::{Pose, RideStyle};
use crate::sound::Sfx;
use crate::terrain::{Band, IcePatch, KickerRamp, Mountain, Prop, PropKind};
use raylib_sys::Color;
use std::collections::VecDeque;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
pub struct RunInput {
    pub steer: f32,      // -1 left .. +1 right
    pub tuck: bool,      // hold to tuck for speed (worse steering)
    pub jump: bool,      // pressed this frame to hop
    pub hold_grab: bool, // hold in air to grab board/skis
    pub flip_fwd: bool,  // hold up/W in air to frontflip
    pub flip_back: bool, // hold down in air to backflip
    pub look_back: bool, // hold Q / L1 to look back at the avalanche
}

#[derive(Clone, Copy)]
pub struct TrailSample {
    pub pos: V3,
    pub right: V3,
    pub style: RideStyle,
    pub width: f32,
    pub airborne: bool,
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub pos: V3,
    pub vel: V3,
    pub life: f32,
    pub max_life: f32,
    pub scale: f32,
    pub color: Color,
}

#[derive(Clone)]
pub struct Callout {
    pub text_en: String,
    pub text_zh: String,
    pub points: i32,
    pub timer: f32,
    pub color: Color,
}

pub struct Run {
    pub mountain: Mountain,
    pub style: RideStyle,

    // Rider kinematics
    pub pos: V3,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub yaw: f32,
    pub steer_smooth: f32,
    pub tuck_amount: f32,
    pub on_ground: bool,
    pub on_ice: bool,
    pub air_time: f32,

    // Air tricks
    pub spin_yaw: f32,
    pub flip_pitch: f32,
    pub air_spin_accum: f32,
    pub air_flip_accum: f32,
    pub air_grab_time: f32,
    pub grabbing: bool,

    // States: wipeout & snowball ("Get Balled!")
    pub crash_timer: f32,
    pub snowball_timer: f32,
    pub boost_timer: f32,

    // Avalanche chasing from behind
    pub avalanche_z: f32,
    pub avalanche_gap: f32,
    pub look_back_blend: f32,

    // Scoring & combo
    pub distance: f32,
    pub score: i32,
    pub best_speed_kmh: i32,
    pub herrings: u32,
    pub combo: u32,
    pub max_combo: u32,
    pub combo_timer: f32,
    pub over: bool,
    pub time: f32,
    pub shake: f32,

    // Streamed world slices
    min_slice: i64,
    max_slice: i64,
    pub props: Vec<Prop>,
    pub ice_patches: Vec<IcePatch>,
    pub kickers: Vec<KickerRamp>,

    // Visual trails, particles, callouts, and audio queue
    pub trail: VecDeque<TrailSample>,
    trail_accum: f32,
    pub particles: Vec<Particle>,
    pub callouts: Vec<Callout>,
    pub sfx_queue: Vec<Sfx>,
}

impl Run {
    pub fn new(seed: u64, style: RideStyle) -> Self {
        let mountain = Mountain::new(seed);
        let y0 = mountain.base_height(0.0, 0.0);
        let mut run = Self {
            mountain,
            style,
            pos: v3(0.0, y0, 0.0),
            vx: 0.0,
            vy: 0.0,
            vz: 16.0,
            yaw: 0.0,
            steer_smooth: 0.0,
            tuck_amount: 0.0,
            on_ground: true,
            on_ice: false,
            air_time: 0.0,
            spin_yaw: 0.0,
            flip_pitch: 0.0,
            air_spin_accum: 0.0,
            air_flip_accum: 0.0,
            air_grab_time: 0.0,
            grabbing: false,
            crash_timer: 0.0,
            snowball_timer: 0.0,
            boost_timer: 0.0,
            avalanche_z: -52.0,
            avalanche_gap: 52.0,
            look_back_blend: 0.0,
            distance: 0.0,
            score: 0,
            best_speed_kmh: 0,
            herrings: 0,
            combo: 1,
            max_combo: 1,
            combo_timer: 0.0,
            over: false,
            time: 0.0,
            shake: 0.0,
            min_slice: 0,
            max_slice: -1,
            props: Vec::new(),
            ice_patches: Vec::new(),
            kickers: Vec::new(),
            trail: VecDeque::with_capacity(110),
            trail_accum: 0.0,
            particles: Vec::new(),
            callouts: Vec::new(),
            sfx_queue: Vec::new(),
        };
        run.stream_world();
        run
    }

    pub fn speed_kmh(&self) -> i32 {
        (self.vx.hypot(self.vz) * 3.6).round() as i32
    }

    pub fn band(&self) -> (Band, u32) {
        Band::at(self.distance)
    }

    pub fn pose(&self) -> Pose {
        let n = self.mountain.normal(self.pos.x, self.pos.z, &self.kickers);
        let slope_pitch = (-n.z / n.y.max(0.2)).atan();
        let snowball = if self.snowball_timer > 0.0 {
            let phase = 1.0 - (self.snowball_timer / 2.3).clamp(0.0, 1.0);
            // Grows big then shrinks before spitting penguin out!
            (phase * std::f32::consts::PI).sin().max(0.15)
        } else {
            0.0
        };
        Pose {
            style: Some(self.style),
            steer: self.steer_smooth,
            tuck: self.tuck_amount,
            speed_norm: (self.vz / self.style.max_speed()).clamp(0.0, 1.3),
            air_time: self.air_time,
            grab: self.grabbing,
            spin_yaw: self.spin_yaw,
            flip_pitch: self.flip_pitch,
            slope_pitch,
            crashed: self.crash_timer,
            snowball,
            time: self.time,
        }
    }

    pub fn update(&mut self, dt: f32, input: RunInput) {
        if self.over {
            self.update_particles(dt);
            return;
        }
        let dt = dt.clamp(0.001, 0.05);
        self.time += dt;
        self.shake = (self.shake - dt * 2.8).max(0.0);

        let target_lb = if input.look_back { 1.0 } else { 0.0 };
        self.look_back_blend += (target_lb - self.look_back_blend) * (dt * 9.0).min(1.0);

        // Combo decay
        if self.combo_timer > 0.0 {
            self.combo_timer -= dt;
            if self.combo_timer <= 0.0 {
                self.combo = 1;
                self.combo_timer = 0.0;
            }
        }

        for c in &mut self.callouts {
            c.timer -= dt;
        }
        self.callouts.retain(|c| c.timer > 0.0);

        if self.boost_timer > 0.0 {
            self.boost_timer = (self.boost_timer - dt).max(0.0);
        }
        if self.crash_timer > 0.0 {
            self.crash_timer = (self.crash_timer - dt).max(0.0);
        }
        if self.snowball_timer > 0.0 {
            self.snowball_timer = (self.snowball_timer - dt).max(0.0);
            if self.snowball_timer <= 0.0 {
                // Spit penguin out of the snowball with a burst of powder!
                self.spawn_burst(self.pos + v3(0.0, 0.8, 0.0), 14, rgb(0xFFFFFF), 7.5);
                self.sfx_queue.push(Sfx::Jump);
            }
        }

        // Check if on glare ice
        self.on_ice = self.on_ground && self.is_on_ice(self.pos.x, self.pos.z);

        let incapacitated = self.crash_timer > 0.0 || self.snowball_timer > 0.0;
        let tuck_target = if input.tuck && self.on_ground && !incapacitated {
            1.0
        } else {
            0.0
        };
        self.tuck_amount += (tuck_target - self.tuck_amount) * (dt * 10.0).min(1.0);

        let steer_in = if incapacitated { 0.0 } else { input.steer.clamp(-1.0, 1.0) };
        self.steer_smooth += (steer_in - self.steer_smooth) * (dt * 11.0).min(1.0);

        // Target speed & acceleration along downhill Z
        let dist_bonus = (self.distance / 1400.0).min(8.0);
        let mut target_vz = self.style.max_speed() + dist_bonus;
        if self.tuck_amount > 0.1 {
            target_vz += self.style.tuck_bonus() * self.tuck_amount;
        }
        if self.on_ice {
            target_vz += 11.0; // Glare ice is genuinely fast!
        }
        if self.boost_timer > 0.0 {
            target_vz += 8.5;
        }
        if self.snowball_timer > 0.0 {
            target_vz = 15.0; // Always slower than skiing — that is the joke!
        } else if self.crash_timer > 0.0 {
            target_vz = 8.0;
        }

        if self.on_ground {
            // Carving bleeds slight speed; tucking commits to speed at cost of turn authority
            let carve_drag = if self.on_ice {
                0.0
            } else {
                steer_in.abs() * 5.2 * (1.0 - self.tuck_amount * 0.5)
            };
            let accel = if self.vz < target_vz { 14.5 } else { 7.0 };
            self.vz += (target_vz - carve_drag - self.vz) * (dt * accel * 0.14).min(1.0);
            self.vz = self.vz.max(6.0);

            // Lateral steering physics
            let turn_authority = if self.on_ice {
                self.style.ice_grip()
            } else {
                self.style.turn_rate() * (1.0 - self.tuck_amount * 0.52)
            };
            let target_vx = steer_in * (17.5 + self.vz * 0.20) * turn_authority;
            let grip = if self.on_ice { 1.4 } else { 7.8 * self.style.turn_rate() };
            self.vx += (target_vx - self.vx) * (dt * grip).min(1.0);

            // Soft valley wall pushback if far outside corridor
            let cx = self.mountain.corridor_center(self.pos.z);
            let hw = self.mountain.corridor_half_width(self.pos.z) + 12.0;
            if (self.pos.x - cx).abs() > hw {
                let pull = -(self.pos.x - cx).signum() * 14.0;
                self.vx += pull * dt;
            }

            self.yaw = (self.vx / self.vz.max(8.0)).atan().clamp(-0.62, 0.62);

            // Hop / jump
            if input.jump && !incapacitated {
                self.vy = 8.4 + self.vz * 0.06;
                self.on_ground = false;
                self.air_time = 0.01;
                self.sfx_queue.push(Sfx::Jump);
                self.spawn_burst(self.pos, 7, rgb(0xFFFFFF), 4.5);
            }
        } else {
            // Airborne physics & tricks!
            self.air_time += dt;
            self.vy -= 21.5 * dt;
            self.grabbing = input.hold_grab && self.air_time > 0.10;
            if self.grabbing {
                self.air_grab_time += dt;
            }
            if steer_in.abs() > 0.15 {
                let d_spin = steer_in * 6.8 * self.style.spin_rate() * dt;
                self.spin_yaw += d_spin;
                self.air_spin_accum += d_spin.abs();
            }
            if input.flip_fwd {
                let d_flip = 6.2 * dt;
                self.flip_pitch += d_flip;
                self.air_flip_accum += d_flip;
            } else if input.flip_back {
                let d_flip = -6.2 * dt;
                self.flip_pitch += d_flip;
                self.air_flip_accum += d_flip.abs();
            }
        }

        // Advance world position
        let prev_ground = self.mountain.height(self.pos.x, self.pos.z, &self.kickers);
        self.pos.x += self.vx * dt;
        self.pos.z += self.vz * dt;
        self.pos.y += self.vy * dt;

        let ground_y = self.mountain.height(self.pos.x, self.pos.z, &self.kickers);

        if self.on_ground {
            // Launch naturally off kicker lips and steep step drops!
            let ground_drop_rate = (ground_y - prev_ground) / dt;
            let on_kicker_lip = self.kickers.iter().any(|k| {
                let dz = self.pos.z - k.z;
                dz >= -1.2 && dz <= 1.2 && (self.pos.x - k.x).abs() <= k.width * 0.65
            });
            if on_kicker_lip && self.vz > 16.0 {
                self.vy = 10.5 + self.vz * 0.16;
                self.on_ground = false;
                self.air_time = 0.01;
                self.sfx_queue.push(Sfx::Jump);
                self.spawn_burst(self.pos, 10, rgb(0xE0F6FF), 6.0);
            } else if ground_drop_rate < -15.5 && self.vz > 24.0 {
                self.vy = -5.5;
                self.on_ground = false;
                self.air_time = 0.01;
            } else {
                self.pos.y = ground_y;
                self.vy = ground_drop_rate.min(0.0);
            }
        } else if self.pos.y <= ground_y {
            // Landed!
            self.pos.y = ground_y;
            self.vy = 0.0;
            self.on_ground = true;
            self.resolve_landing();
        }

        // Distance & passive speed score
        self.distance = self.pos.z.max(self.distance);
        let kmh = self.speed_kmh();
        if kmh > self.best_speed_kmh {
            self.best_speed_kmh = kmh;
        }

        // Stream procedural slices ahead/behind
        self.stream_world();

        // Collisions with props
        self.check_props();

        // Update avalanche chasing from behind
        let (_, loop_num) = self.band();
        let aval_base = 24.5 + (self.distance / 750.0).min(11.5) + (loop_num - 1) as f32 * 2.5;
        // Rubber-band gently so the avalanche stays excitingly close (max 95m behind)
        let max_gap = 92.0;
        let catchup = ((self.pos.z - self.avalanche_z - 42.0).max(0.0) * 0.22).min(9.0);
        self.avalanche_z += (aval_base + catchup) * dt;
        if self.pos.z - self.avalanche_z > max_gap {
            self.avalanche_z = self.pos.z - max_gap;
        }
        self.avalanche_gap = (self.pos.z - self.avalanche_z).max(0.0);
        if self.avalanche_gap <= 1.2 {
            self.over = true;
            self.shake = 1.0;
            self.sfx_queue.push(Sfx::GameOver);
            self.spawn_burst(self.pos + v3(0.0, 1.0, 0.0), 30, rgb(0xFFFFFF), 12.0);
        }

        // Record snow trail & emit carve spray
        self.record_trail(dt);
        self.update_particles(dt);
    }

    fn resolve_landing(&mut self) {
        // Check if rider landed upright (within generous arcade forgiveness)
        let flip_err = wrap_angle(self.flip_pitch).abs();
        let spin_err = wrap_angle(self.spin_yaw).abs();
        let sloppy_flip = self.air_flip_accum > 1.2 && flip_err > 1.15;
        let sloppy_spin = self.air_spin_accum > 1.5 && spin_err > 1.25 && self.style == RideStyle::Skis;

        if sloppy_flip || sloppy_spin {
            self.trigger_crash("BAD LANDING!", "落地失误！");
        } else if self.air_time > 0.32 {
            let spins = ((self.air_spin_accum + 0.9) / TAU).floor() as i32;
            let flips = ((self.air_flip_accum + 0.9) / TAU).floor() as i32;
            let grabbed = self.air_grab_time > 0.16;

            let mut pts = 0i32;
            let mut label_en = String::new();
            let mut label_zh = String::new();
            if flips > 0 {
                pts += flips * 260;
                label_en.push_str(&format!("{flips}x FLIP "));
                label_zh.push_str(&format!("{flips}周空翻 "));
            }
            if spins > 0 {
                pts += spins * 180;
                label_en.push_str(&format!("{}° ", spins * 360));
                label_zh.push_str(&format!("{}°转体 ", spins * 360));
            }
            if grabbed {
                pts += (120.0 + self.air_grab_time * 160.0) as i32;
                let g_en = match self.style {
                    RideStyle::Skis => "SAFETY GRAB",
                    RideStyle::Snowboard => "METHOD GRAB",
                };
                let g_zh = match self.style {
                    RideStyle::Skis => "双板抓板",
                    RideStyle::Snowboard => "单板抓板",
                };
                label_en.push_str(g_en);
                label_zh.push_str(g_zh);
            }

            if pts > 0 {
                let style_pts = (pts as f32 * self.style.trick_mult()).round() as i32;
                self.award_combo(
                    style_pts,
                    label_en.trim().to_string(),
                    label_zh.trim().to_string(),
                    rgb(0xFFD43B),
                );
                self.boost_timer = self.boost_timer.max(1.3);
                self.sfx_queue.push(Sfx::Trick);
                self.spawn_burst(self.pos + v3(0.0, 0.3, 0.0), 14, rgb(0xFFE066), 6.5);
            } else if self.air_time > 0.55 {
                self.sfx_queue.push(Sfx::Land);
                self.spawn_burst(self.pos, 8, rgb(0xFFFFFF), 4.5);
            }
        }

        self.air_time = 0.0;
        self.spin_yaw = 0.0;
        self.flip_pitch = 0.0;
        self.air_spin_accum = 0.0;
        self.air_flip_accum = 0.0;
        self.air_grab_time = 0.0;
        self.grabbing = false;
    }

    fn trigger_crash(&mut self, en: &str, zh: &str) {
        if self.crash_timer > 0.0 {
            return;
        }
        self.crash_timer = 1.15;
        self.vz *= 0.38;
        self.vx *= 0.25;
        self.combo = 1;
        self.combo_timer = 0.0;
        self.shake = 0.85;
        self.sfx_queue.push(Sfx::Crash);
        self.spawn_burst(self.pos + v3(0.0, 0.6, 0.0), 18, rgb(0xFFFFFF), 8.0);
        self.push_callout(en.into(), zh.into(), 0, rgb(0xFF5A5F));
    }

    fn award_combo(&mut self, base_pts: i32, en: String, zh: String, color: Color) {
        let total = base_pts * self.combo as i32;
        self.score += total;
        self.combo = (self.combo + 1).min(8);
        self.max_combo = self.max_combo.max(self.combo);
        self.combo_timer = 4.6;
        self.push_callout(en, zh, total, color);
    }

    fn push_callout(&mut self, text_en: String, text_zh: String, points: i32, color: Color) {
        self.callouts.push(Callout {
            text_en,
            text_zh,
            points,
            timer: 1.55,
            color,
        });
        if self.callouts.len() > 4 {
            self.callouts.remove(0);
        }
    }

    fn check_props(&mut self) {
        let px = self.pos.x;
        let pz = self.pos.z;
        let py = self.pos.y;
        let ground_y = self.mountain.height(px, pz, &self.kickers);
        let air_h = (py - ground_y).max(0.0);

        let mut events: Vec<(usize, PropKind, V3)> = Vec::new();
        for (i, p) in self.props.iter().enumerate() {
            if p.smashed {
                continue;
            }
            let dz = (p.z - pz).abs();
            if dz > 2.6 {
                continue;
            }
            let dx = (p.x - px).abs();
            let hit = match p.kind {
                PropKind::Pine => dx < 1.35 * p.scale && dz < 1.35 * p.scale && air_h < 4.5,
                PropKind::Serac => dx < 1.55 * p.scale && dz < 1.55 * p.scale && air_h < 3.8,
                PropKind::Boulder => dx < 1.45 * p.scale && dz < 1.45 * p.scale && air_h < 1.5,
                PropKind::Snowman => dx < 1.45 && dz < 1.45 && air_h < 2.6,
                PropKind::Fence => dx < 2.1 && dz < 1.1 && air_h < 1.5,
                PropKind::GateRed | PropKind::GateBlue => dx < 2.35 && dz < 1.3 && air_h < 3.5,
                PropKind::Herring => dx < 1.55 && dz < 1.65 && air_h < 2.4,
                PropKind::Kicker => false,
            };
            if hit {
                let y = self.mountain.height(p.x, p.z, &self.kickers);
                events.push((i, p.kind, v3(p.x, y, p.z)));
            }
        }

        for (idx, kind, wp) in events {
            match kind {
                PropKind::Herring => {
                    self.props[idx].smashed = true;
                    self.herrings += 1;
                    self.score += 50 * self.combo as i32;
                    self.combo_timer = self.combo_timer.max(2.6);
                    self.boost_timer = self.boost_timer.max(0.65);
                    self.sfx_queue.push(Sfx::Herring);
                    self.spawn_burst(wp + v3(0.0, 0.9, 0.0), 10, rgb(0x7DD3FC), 5.5);
                }
                PropKind::Snowman => {
                    self.props[idx].smashed = true;
                    self.award_combo(150, "SNOWMAN SMASH!".into(), "撞飞雪人！".into(), rgb(0x38BDF8));
                    self.shake = 0.25;
                    self.sfx_queue.push(Sfx::Smash);
                    self.spawn_burst(wp + v3(0.0, 1.3, 0.0), 18, rgb(0xFFFFFF), 8.5);
                    self.spawn_burst(wp + v3(0.0, 2.2, 0.0), 6, rgb(0xFF7B00), 7.0);
                }
                PropKind::Fence => {
                    self.props[idx].smashed = true;
                    self.award_combo(120, "FENCE CRASH!".into(), "冲破栅栏！".into(), rgb(0xFBBF24));
                    self.shake = 0.22;
                    self.sfx_queue.push(Sfx::Smash);
                    self.spawn_burst(wp + v3(0.0, 0.9, 0.0), 14, rgb(0xA66A3C), 7.5);
                }
                PropKind::GateRed | PropKind::GateBlue => {
                    self.props[idx].smashed = true;
                    self.award_combo(100, "SLALOM GATE!".into(), "穿过旗门！".into(), rgb(0x4ADE80));
                    self.boost_timer = self.boost_timer.max(0.55);
                    self.sfx_queue.push(Sfx::Trick);
                    let c = if kind == PropKind::GateRed {
                        rgb(0xEF4444)
                    } else {
                        rgb(0x3B82F6)
                    };
                    self.spawn_burst(wp + v3(0.0, 1.6, 0.0), 10, c, 5.5);
                }
                PropKind::Boulder => {
                    if self.snowball_timer <= 0.0 && self.crash_timer <= 0.0 {
                        self.props[idx].smashed = true;
                        self.snowball_timer = 2.3;
                        self.vz = self.vz.min(18.0);
                        self.vx *= 0.2;
                        self.shake = 0.6;
                        self.sfx_queue.push(Sfx::Snowball);
                        self.spawn_burst(wp + v3(0.0, 1.0, 0.0), 16, rgb(0xFFFFFF), 7.5);
                        self.push_callout("SNOWBALLED!".into(), "滚成雪球了！".into(), 0, rgb(0x93C5FD));
                    }
                }
                PropKind::Pine | PropKind::Serac => {
                    if self.snowball_timer > 0.0 {
                        // Snowball pops open on impact!
                        self.snowball_timer = 0.0;
                    }
                    self.props[idx].smashed = true;
                    self.trigger_crash("WIPEOUT!", "撞树摔倒！");
                }
                PropKind::Kicker => {}
            }
        }
    }

    fn is_on_ice(&self, x: f32, z: f32) -> bool {
        self.ice_patches.iter().any(|p| {
            let nx = (x - p.x) / p.rx;
            let nz = (z - p.z) / p.rz;
            nx * nx + nz * nz <= 1.0
        })
    }

    fn stream_world(&mut self) {
        let cur = (self.pos.z / 30.0).floor() as i64;
        let want_min = cur - 2;
        let want_max = cur + 6;
        if self.max_slice < want_min {
            self.min_slice = want_min;
            self.max_slice = want_min - 1;
        }
        while self.max_slice < want_max {
            self.max_slice += 1;
            let (p, i, k) = self.mountain.generate_slice(self.max_slice);
            self.props.extend(p);
            self.ice_patches.extend(i);
            self.kickers.extend(k);
        }
        if want_min > self.min_slice {
            self.min_slice = want_min;
            let cut_z = (self.min_slice as f32) * 30.0 - 10.0;
            self.props.retain(|p| p.z >= cut_z);
            self.ice_patches.retain(|i| i.z + i.rz >= cut_z);
            self.kickers.retain(|k| k.z >= cut_z);
        }
    }

    fn record_trail(&mut self, dt: f32) {
        self.trail_accum += dt * self.vz;
        if self.trail_accum >= 0.75 {
            self.trail_accum = 0.0;
            let n = self.mountain.normal(self.pos.x, self.pos.z, &self.kickers);
            let fwd = v3(self.vx, 0.0, self.vz.max(1.0)).norm();
            let right = n.cross(fwd).norm();
            let width = match self.style {
                RideStyle::Skis => 0.14,
                RideStyle::Snowboard => 0.44 + self.steer_smooth.abs() * 0.24,
            };
            self.trail.push_back(TrailSample {
                pos: self.pos + n * 0.06,
                right,
                style: self.style,
                width,
                airborne: !self.on_ground || self.snowball_timer > 0.0,
            });
            if self.trail.len() > 95 {
                self.trail.pop_front();
            }
        }

        // Emit crisp snow spray when carving hard on snow
        if self.on_ground && self.snowball_timer <= 0.0 && self.crash_timer <= 0.0 {
            let spray_chance = (self.steer_smooth.abs() * 0.9 + (self.vz / 55.0) * 0.35).min(1.0);
            if spray_chance > 0.25 && ((self.time * 60.0) as u32) % 2 == 0 {
                let side = -self.steer_smooth.signum();
                let spread = ((self.time * 97.3).sin()) * 1.4;
                let col = if self.on_ice { rgb(0xA5F3FC) } else { rgb(0xFFFFFF) };
                self.particles.push(Particle {
                    pos: self.pos + v3(side * 0.35, 0.16, -0.35),
                    vel: v3(side * (2.5 + self.steer_smooth.abs() * 4.5) + spread, 2.2 + spray_chance * 2.4, self.vz * 0.45),
                    life: 0.42,
                    max_life: 0.42,
                    scale: 0.55 + self.steer_smooth.abs() * 0.65,
                    color: col,
                });
            }
        }
    }

    pub fn spawn_burst(&mut self, origin: V3, count: usize, color: Color, speed: f32) {
        for i in 0..count {
            let a = (i as f32 / count as f32) * TAU + self.time * 3.1;
            let elev = 0.35 + ((i * 7) % 5) as f32 * 0.18;
            let spd = speed * (0.55 + ((i * 13) % 7) as f32 * 0.1);
            self.particles.push(Particle {
                pos: origin,
                vel: v3(a.cos() * spd, elev * spd, a.sin() * spd + self.vz * 0.3),
                life: 0.55,
                max_life: 0.55,
                scale: 0.7 + ((i * 5) % 4) as f32 * 0.25,
                color,
            });
        }
        if self.particles.len() > 260 {
            let excess = self.particles.len() - 260;
            self.particles.drain(0..excess);
        }
    }

    fn update_particles(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.life -= dt;
            p.vel.y -= 14.0 * dt;
            p.pos = p.pos + p.vel * dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    /// Simple steering autopilot for `--check-install`, demos, and automated tests.
    pub fn autopilot(&self) -> RunInput {
        let look_z = self.pos.z + 24.0;
        let mut target_x = self.mountain.corridor_center(look_z);

        // Steer around close pines/seracs/boulders and aim for gates/herrings/kickers
        for p in &self.props {
            if p.smashed || p.z < self.pos.z + 2.0 || p.z > self.pos.z + 28.0 {
                continue;
            }
            match p.kind {
                PropKind::Pine | PropKind::Serac | PropKind::Boulder => {
                    let dx = p.x - self.pos.x;
                    if dx.abs() < 3.6 {
                        target_x = if dx >= 0.0 { p.x - 5.2 } else { p.x + 5.2 };
                        break;
                    }
                }
                PropKind::Herring | PropKind::GateRed | PropKind::GateBlue => {
                    if (p.x - self.pos.x).abs() < 6.0 {
                        target_x = p.x;
                    }
                }
                _ => {}
            }
        }
        let err = target_x - self.pos.x;
        let steer = (err / 5.5).clamp(-1.0, 1.0);
        let in_air = !self.on_ground;
        RunInput {
            steer: if in_air { 0.85 } else { steer },
            tuck: steer.abs() < 0.25 && self.on_ground && !self.on_ice,
            jump: false,
            hold_grab: in_air && self.air_time > 0.15 && self.air_time < 0.7,
            flip_fwd: false,
            flip_back: false,
            look_back: false,
        }
    }
}

fn wrap_angle(a: f32) -> f32 {
    let mut r = a % TAU;
    if r > std::f32::consts::PI {
        r -= TAU;
    }
    if r < -std::f32::consts::PI {
        r += TAU;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autopilot_survives_and_gains_distance_on_both_styles() {
        for style in [RideStyle::Skis, RideStyle::Snowboard] {
            let mut run = Run::new(2026, style);
            for _ in 0..900 {
                let inp = run.autopilot();
                run.update(1.0 / 60.0, inp);
                if run.over {
                    break;
                }
            }
            assert!(run.distance > 350.0, "{style:?} reached only {}m", run.distance);
            assert!(!run.trail.is_empty(), "{style:?} should leave snow tracks");
        }
    }

    #[test]
    fn tucking_increases_top_speed() {
        let mut normal = Run::new(99, RideStyle::Skis);
        let mut tucked = Run::new(99, RideStyle::Skis);
        // Clear props so we measure pure tuck aerodynamics without random obstacles
        normal.props.clear();
        tucked.props.clear();
        for _ in 0..90 {
            normal.props.clear();
            tucked.props.clear();
            normal.update(1.0 / 60.0, RunInput::default());
            tucked.update(
                1.0 / 60.0,
                RunInput {
                    tuck: true,
                    ..RunInput::default()
                },
            );
        }
        assert!(
            tucked.vz > normal.vz + 2.0,
            "tuck {} should beat normal {}",
            tucked.vz,
            normal.vz
        );
    }
}
