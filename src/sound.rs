//! Procedural synthesized sound effects at startup — zero external audio
//! files, zero licensing issues, instant zero-latency playback.

use raylib_sys as ffi;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Click,
    SwitchBoard,
    Jump,
    Land,
    Trick,
    Smash,
    Herring,
    Snowball,
    Crash,
    GameOver,
}

const ALL: [Sfx; 10] = [
    Sfx::Click,
    Sfx::SwitchBoard,
    Sfx::Jump,
    Sfx::Land,
    Sfx::Trick,
    Sfx::Smash,
    Sfx::Herring,
    Sfx::Snowball,
    Sfx::Crash,
    Sfx::GameOver,
];

const RATE: u32 = 22_050;

pub struct Sounds {
    sounds: Vec<ffi::Sound>,
}

impl Sounds {
    pub fn new() -> Self {
        Self {
            sounds: ALL.iter().map(|&s| load_wave(&samples(s))).collect(),
        }
    }

    pub fn play(&self, s: Sfx) {
        if let Some(&snd) = self.sounds.get(s as usize) {
            unsafe { ffi::PlaySound(snd) };
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        for s in self.sounds.drain(..) {
            unsafe { ffi::UnloadSound(s) };
        }
    }
}

fn load_wave(pcm: &[i16]) -> ffi::Sound {
    let mut data = pcm.to_vec();
    let wave = ffi::Wave {
        frameCount: data.len() as u32,
        sampleRate: RATE,
        sampleSize: 16,
        channels: 1,
        data: data.as_mut_ptr().cast(),
    };
    unsafe { ffi::LoadSoundFromWave(wave) }
}

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

pub(crate) fn samples(s: Sfx) -> Vec<i16> {
    let mut noise = Noise(0x5A17_9C31 ^ (s as u32).wrapping_mul(97));
    let dur = match s {
        Sfx::Click => 0.045,
        Sfx::SwitchBoard => 0.16,
        Sfx::Jump => 0.20,
        Sfx::Land => 0.14,
        Sfx::Trick => 0.34,
        Sfx::Smash => 0.24,
        Sfx::Herring => 0.22,
        Sfx::Snowball => 0.38,
        Sfx::Crash => 0.42,
        Sfx::GameOver => 0.72,
    };
    let n = (dur * RATE as f32) as usize;
    let mut low = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let raw_n = noise.next();
            low += (raw_n - low) * 0.22;
            let x = match s {
                Sfx::Click => (TAU * 1650.0 * t).sin() * (-t * 140.0).exp() * 0.55,
                Sfx::SwitchBoard => {
                    let f = 420.0 + t * 1800.0;
                    ((TAU * f * t).sin() * 0.5 + (raw_n - low) * 0.35) * (-t * 20.0).exp()
                }
                Sfx::Jump => {
                    let f = 260.0 + t * 1400.0;
                    ((TAU * f * t).sin() * 0.55 + (raw_n - low) * 0.25) * (-t * 16.0).exp()
                }
                Sfx::Land => {
                    let thud = (TAU * (120.0 - t * 280.0).max(48.0) * t).sin() * (-t * 28.0).exp();
                    thud * 0.6 + low * (-t * 32.0).exp() * 0.5
                }
                Sfx::Trick => {
                    [587.33f32, 783.99, 1046.5]
                        .iter()
                        .enumerate()
                        .map(|(k, &f)| {
                            let st = k as f32 * 0.06;
                            if t < st {
                                0.0
                            } else {
                                let u = t - st;
                                (TAU * f * u).sin() * (-u * 10.0).exp()
                            }
                        })
                        .sum::<f32>()
                        * 0.35
                }
                Sfx::Smash => {
                    let crack = raw_n * (-t * 24.0).exp() * 0.65;
                    let pop = (TAU * (240.0 + t * 500.0) * t).sin() * (-t * 18.0).exp() * 0.5;
                    crack + pop
                }
                Sfx::Herring => {
                    let f = if t < 0.09 { 880.0 } else { 1318.5 };
                    let u = if t < 0.09 { t } else { t - 0.09 };
                    ((TAU * f * u).sin() + 0.35 * (TAU * 2.0 * f * u).sin()) * (-u * 16.0).exp() * 0.45
                }
                Sfx::Snowball => {
                    let rumble = low * 0.75 + (TAU * (95.0 + 35.0 * (t * 24.0).sin()) * t).sin() * 0.4;
                    rumble * (t / 0.04).min(1.0) * (1.0 - t / dur).max(0.0)
                }
                Sfx::Crash => {
                    let boom = (TAU * (85.0 - t * 80.0).max(38.0) * t).sin() * (-t * 9.0).exp();
                    let snow = raw_n * (-t * 12.0).exp() * 0.6;
                    boom * 0.7 + snow
                }
                Sfx::GameOver => {
                    let f = 340.0 * (-t * 1.4).exp() + 80.0;
                    let tone = (TAU * f * t).sin() * 0.42;
                    let roar = low * 0.65;
                    (tone + roar) * (1.0 - t / dur).max(0.0)
                }
            };
            (x.clamp(-1.0, 1.0) * 32767.0 * 0.78) as i16
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_sounds_are_valid_and_audible() {
        for s in ALL {
            let pcm = samples(s);
            assert!(!pcm.is_empty());
            let peak = pcm.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(peak > 1500, "{s:?} peak too quiet: {peak}");
        }
    }
}
