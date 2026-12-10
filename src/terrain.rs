//! Deterministic procedural mountain generator inspired by Frostbeaks:
//! five alpine bands looping with increasing intensity, winding corridor that
//! narrows from 28m down to 13m, kickers, rollers, step drops, glare ice
//! patches, and seeded deterministic prop placement.

use crate::m3::{v3, V3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    AlpineForest,
    GlacierField,
    BoulderGorge,
    Icefall,
    SummitNight,
}

impl Band {
    pub fn at(dist_m: f32) -> (Band, u32) {
        const BAND_LEN: f32 = 1100.0;
        let idx = (dist_m.max(0.0) / BAND_LEN).floor() as u32;
        let loop_num = idx / 5 + 1;
        let band = match idx % 5 {
            0 => Band::AlpineForest,
            1 => Band::GlacierField,
            2 => Band::BoulderGorge,
            3 => Band::Icefall,
            _ => Band::SummitNight,
        };
        (band, loop_num)
    }

    pub fn name(self, zh: bool) -> &'static str {
        match (self, zh) {
            (Band::AlpineForest, false) => "ALPINE FOREST",
            (Band::AlpineForest, true) => "高山松林",
            (Band::GlacierField, false) => "GLACIER FIELD",
            (Band::GlacierField, true) => "冰川原野",
            (Band::BoulderGorge, false) => "BOULDER GORGE",
            (Band::BoulderGorge, true) => "巨石峡谷",
            (Band::Icefall, false) => "ICEFALL",
            (Band::Icefall, true) => "冰瀑险道",
            (Band::SummitNight, false) => "SUMMIT NIGHT",
            (Band::SummitNight, true) => "极光之巅",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Pine,
    Serac,
    Snowman,
    Fence,
    GateRed,
    GateBlue,
    Boulder,
    Herring,
    Kicker,
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub kind: PropKind,
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub scale: f32,
    pub smashed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct IcePatch {
    pub x: f32,
    pub z: f32,
    pub rx: f32,
    pub rz: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct KickerRamp {
    pub x: f32,
    pub z: f32,
    pub width: f32,
    pub length: f32,
    pub height: f32,
}

/// Pure deterministic hash -> 0..1.
pub fn hash_f32(seed: u64, a: i64, b: i64) -> f32 {
    let mut h = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((a as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add((b as u64).wrapping_mul(0x94D0_49BB_1331_11EB));
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    (h >> 40) as f32 / ((1u64 << 24) as f32)
}

pub struct Mountain {
    pub seed: u64,
    phase_a: f32,
    phase_b: f32,
    phase_c: f32,
}

impl Mountain {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            phase_a: hash_f32(seed, 1, 7) * 6.2831,
            phase_b: hash_f32(seed, 2, 13) * 6.2831,
            phase_c: hash_f32(seed, 3, 29) * 6.2831,
        }
    }

    /// Winding valley center X at distance `z`.
    pub fn corridor_center(&self, z: f32) -> f32 {
        let fade = (z / 80.0).clamp(0.0, 1.0);
        let c = (z * 0.0085 + self.phase_a).sin() * 24.0
            + (z * 0.019 + self.phase_b).sin() * 11.0
            + (z * 0.0038 + self.phase_c).cos() * 16.0;
        c * fade
    }

    /// Half-width of the cleared ski piste: squeezes smoothly from 14m (28m wide)
    /// down to 6.5m (13m wide) over 5.5 km, like Frostbeaks.
    pub fn corridor_half_width(&self, z: f32) -> f32 {
        let progress = (z.max(0.0) / 5500.0).clamp(0.0, 1.0);
        14.0 - progress * 7.5
    }

    /// Base terrain height at `(x, z)` including slope, valley walls, rollers, and step drops.
    pub fn base_height(&self, x: f32, z: f32) -> f32 {
        // Primary downhill slope (~19.5 degrees)
        let slope = -z * 0.355;

        // Gentle wide alpine valley (open sky vistas, never steep pipe walls)
        let dx = x - self.corridor_center(z);
        let hw = self.corridor_half_width(z);
        let bank = (dx / (hw + 22.0)).powi(2) * 1.45;
        let outer = (dx.abs() - (hw + 8.0)).max(0.0);
        let wall = outer.powf(1.28) * 0.085;

        // Gentle rolling snow waves (rollers)
        let rollers = (z * 0.055 + self.phase_a).sin() * 1.15
            + (z * 0.024 + x * 0.04 + self.phase_b).cos() * 0.85;

        // Step drops every ~190m for exciting sudden air
        let step_cell = (z / 190.0).floor();
        let step_t = (z / 190.0).fract();
        let step_drop = if z > 120.0 {
            let s = ((step_t - 0.82) / 0.08).clamp(0.0, 1.0);
            let smooth = s * s * (3.0 - 2.0 * s);
            -(step_cell + smooth) * 3.2
        } else {
            0.0
        };

        slope + bank + wall + rollers + step_drop
    }

    /// Terrain height including any kicker ramp lift at `(x, z)`.
    pub fn height(&self, x: f32, z: f32, kickers: &[KickerRamp]) -> f32 {
        let mut h = self.base_height(x, z);
        for k in kickers {
            let dz = z - k.z;
            let dx = (x - k.x).abs();
            if dz >= -k.length && dz <= 0.6 && dx <= k.width * 0.65 {
                let u = ((dz + k.length) / k.length).clamp(0.0, 1.0);
                let edge = (1.0 - (dx / (k.width * 0.65)).powi(4)).clamp(0.0, 1.0);
                let ramp = u * u * k.height * edge;
                h += ramp;
            }
        }
        h
    }

    pub fn normal(&self, x: f32, z: f32, kickers: &[KickerRamp]) -> V3 {
        let e = 0.6;
        let hl = self.height(x - e, z, kickers);
        let hr = self.height(x + e, z, kickers);
        let hb = self.height(x, z - e, kickers);
        let hf = self.height(x, z + e, kickers);
        v3(hl - hr, 2.0 * e, hb - hf).norm()
    }

    /// Deterministic chunk population for a 30-metre Z slice.
    pub fn generate_slice(&self, slice_idx: i64) -> (Vec<Prop>, Vec<IcePatch>, Vec<KickerRamp>) {
        let mut props = Vec::new();
        let mut ice = Vec::new();
        let mut kickers = Vec::new();
        let z0 = slice_idx as f32 * 30.0;
        if z0 < 40.0 {
            // Clean opening runway with a couple framing pines on the far edges
            if slice_idx >= 0 {
                let cx = self.corridor_center(z0 + 15.0);
                for side in [-1.0f32, 1.0] {
                    props.push(Prop {
                        kind: PropKind::Pine,
                        x: cx + side * 21.0,
                        z: z0 + 15.0,
                        yaw: hash_f32(self.seed, slice_idx, side as i64) * 6.28,
                        scale: 1.05,
                        smashed: false,
                    });
                }
            }
            return (props, ice, kickers);
        }

        let (band, loop_num) = Band::at(z0);
        let difficulty = (1.0 + (loop_num - 1) as f32 * 0.25 + (z0 / 6000.0).min(0.6)).min(2.2);

        // 1. Border treeline / serac walls flanking the corridor
        for side in [-1.0f32, 1.0] {
            for k in 0..4 {
                let r1 = hash_f32(self.seed, slice_idx * 17 + k, side as i64 * 31);
                let r2 = hash_f32(self.seed, slice_idx * 23 + k, side as i64 * 47);
                let z = z0 + r1 * 30.0;
                let cx = self.corridor_center(z);
                let hw = self.corridor_half_width(z);
                let offset = hw + 2.2 + r2 * 22.0;
                let kind = match band {
                    Band::GlacierField | Band::Icefall => {
                        if r2 > 0.35 {
                            PropKind::Serac
                        } else {
                            PropKind::Pine
                        }
                    }
                    Band::BoulderGorge => {
                        if r2 < 0.45 {
                            PropKind::Boulder
                        } else {
                            PropKind::Pine
                        }
                    }
                    _ => PropKind::Pine,
                };
                props.push(Prop {
                    kind,
                    x: cx + side * offset,
                    z,
                    yaw: r1 * 6.2831,
                    scale: 0.85 + r2 * 0.65,
                    smashed: false,
                });
            }
        }

        // 2. Interior hazards (pines / seracs / boulders)
        let hazard_count = (2.0 + difficulty * 1.4).round() as i64;
        for k in 0..hazard_count {
            let r1 = hash_f32(self.seed, slice_idx, 100 + k);
            let r2 = hash_f32(self.seed, slice_idx, 200 + k);
            let r3 = hash_f32(self.seed, slice_idx, 300 + k);
            let z = z0 + 3.0 + r1 * 24.0;
            let cx = self.corridor_center(z);
            let hw = self.corridor_half_width(z);
            let x = cx + (r2 * 2.0 - 1.0) * (hw - 1.8);
            let kind = match band {
                Band::AlpineForest => {
                    if r3 < 0.72 {
                        PropKind::Pine
                    } else {
                        PropKind::Boulder
                    }
                }
                Band::GlacierField => {
                    if r3 < 0.68 {
                        PropKind::Serac
                    } else {
                        PropKind::Boulder
                    }
                }
                Band::BoulderGorge => {
                    if r3 < 0.65 {
                        PropKind::Boulder
                    } else {
                        PropKind::Pine
                    }
                }
                Band::Icefall => {
                    if r3 < 0.55 {
                        PropKind::Serac
                    } else {
                        PropKind::Boulder
                    }
                }
                Band::SummitNight => {
                    if r3 < 0.45 {
                        PropKind::Serac
                    } else if r3 < 0.78 {
                        PropKind::Pine
                    } else {
                        PropKind::Boulder
                    }
                }
            };
            props.push(Prop {
                kind,
                x,
                z,
                yaw: r3 * 6.2831,
                scale: 0.9 + r1 * 0.38,
                smashed: false,
            });
        }

        // 3. Smashable combo glue: snowmen, wooden fences, slalom gates
        let smash_roll = hash_f32(self.seed, slice_idx, 401);
        let smash_z = z0 + 8.0 + hash_f32(self.seed, slice_idx, 402) * 16.0;
        let cx = self.corridor_center(smash_z);
        let hw = self.corridor_half_width(smash_z);
        let sx = cx + (hash_f32(self.seed, slice_idx, 403) * 2.0 - 1.0) * (hw * 0.62);
        if smash_roll < 0.40 {
            props.push(Prop {
                kind: PropKind::Snowman,
                x: sx,
                z: smash_z,
                yaw: (smash_roll * 6.28) - 3.14,
                scale: 1.05,
                smashed: false,
            });
        } else if smash_roll < 0.72 {
            props.push(Prop {
                kind: PropKind::Fence,
                x: sx,
                z: smash_z,
                yaw: (hash_f32(self.seed, slice_idx, 404) - 0.5) * 0.35,
                scale: 1.0,
                smashed: false,
            });
        } else {
            let kind = if slice_idx % 2 == 0 {
                PropKind::GateRed
            } else {
                PropKind::GateBlue
            };
            props.push(Prop {
                kind,
                x: sx,
                z: smash_z,
                yaw: 0.0,
                scale: 1.0,
                smashed: false,
            });
        }

        // 4. Kickers (ramps) every ~2-3 slices for big air & tricks
        let kicker_roll = hash_f32(self.seed, slice_idx, 501);
        if kicker_roll < 0.42 {
            let kz = z0 + 16.0;
            let kcx = self.corridor_center(kz);
            let khw = self.corridor_half_width(kz);
            let kx = kcx + (hash_f32(self.seed, slice_idx, 502) * 2.0 - 1.0) * (khw * 0.45);
            kickers.push(KickerRamp {
                x: kx,
                z: kz,
                width: 4.8,
                length: 8.5,
                height: 2.35,
            });
            props.push(Prop {
                kind: PropKind::Kicker,
                x: kx,
                z: kz,
                yaw: 0.0,
                scale: 1.0,
                smashed: false,
            });
        }

        // 5. Glare ice patches (more common in GlacierField and Icefall)
        let ice_chance = match band {
            Band::GlacierField | Band::Icefall => 0.65,
            Band::SummitNight => 0.45,
            _ => 0.28,
        };
        if hash_f32(self.seed, slice_idx, 601) < ice_chance {
            let iz = z0 + 14.0;
            let icx = self.corridor_center(iz);
            let ihw = self.corridor_half_width(iz);
            let ix = icx + (hash_f32(self.seed, slice_idx, 602) * 2.0 - 1.0) * (ihw * 0.45);
            ice.push(IcePatch {
                x: ix,
                z: iz,
                rx: 4.2 + hash_f32(self.seed, slice_idx, 603) * 3.2,
                rz: 8.0 + hash_f32(self.seed, slice_idx, 604) * 6.5,
            });
        }

        // 6. Collectible Herring trails (arc of 3 shiny fish!)
        if hash_f32(self.seed, slice_idx, 701) < 0.62 {
            let hz0 = z0 + 6.0;
            let hcx = self.corridor_center(hz0);
            let hhw = self.corridor_half_width(hz0);
            let lane = (hash_f32(self.seed, slice_idx, 702) * 2.0 - 1.0) * (hhw * 0.55);
            for i in 0..3 {
                let z = hz0 + i as f32 * 5.2;
                let x = hcx + lane + (i as f32 - 1.0) * 0.9;
                props.push(Prop {
                    kind: PropKind::Herring,
                    x,
                    z,
                    yaw: 0.0,
                    scale: 1.0,
                    smashed: false,
                });
            }
        }

        (props, ice, kickers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_reproduces_identical_mountain() {
        let m1 = Mountain::new(42);
        let m2 = Mountain::new(42);
        assert_eq!(m1.base_height(3.5, 420.0), m2.base_height(3.5, 420.0));
        let (p1, i1, k1) = m1.generate_slice(14);
        let (p2, i2, k2) = m2.generate_slice(14);
        assert_eq!(p1.len(), p2.len());
        assert_eq!(i1.len(), i2.len());
        assert_eq!(k1.len(), k2.len());
        assert_eq!(p1[0].x, p2[0].x);
        assert_eq!(p1[0].kind, p2[0].kind);
    }

    #[test]
    fn corridor_narrows_with_distance() {
        let m = Mountain::new(7);
        assert!(m.corridor_half_width(0.0) > m.corridor_half_width(3000.0));
        assert!(m.corridor_half_width(3000.0) > m.corridor_half_width(6000.0));
    }
}
