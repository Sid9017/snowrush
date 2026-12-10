//! Application state machine connecting Title/Gear Select, Playing, Pause,
//! and Result screens with persistent saves, audio, and 3D resources.

use crate::game::{Run, RunInput};
use crate::input::{Button, Controls};
use crate::penguin::{PenguinRig, RideStyle};
use crate::props::{PropMeshes, TerrainMesh};
use crate::render::{Atmosphere, Gl};
use crate::save::Save;
use crate::sound::{Sfx, Sounds};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    Playing,
    Result,
    Icon,
    Cover,
}

pub struct App {
    pub screen: Screen,
    pub zh: bool,
    pub style: RideStyle,
    pub seed: u64,
    pub paused: bool,
    pub pause_sel: usize,
    pub result_sel: usize,
    pub new_record: bool,
    pub autopilot: bool,

    pub time: f32,
    pub swap_pop: f32, // bounce timer when switching Skis <-> Snowboard on Title

    pub save: Save,
    pub run: Option<Run>,
    pub gl: Gl,
    pub penguin: PenguinRig,
    pub props: PropMeshes,
    pub terrain: TerrainMesh,
    pub sounds: Option<Sounds>,
}

impl App {
    pub fn new(save: Save, audio_ready: bool) -> Self {
        let zh = if !save.lang.is_empty() {
            save.lang == "zh"
        } else {
            std::env::var("GIZLET_LANG").map_or(true, |v| v != "en")
        };
        let style = save.ride_style();
        let seed = if save.seed == 0 { 2026 } else { save.seed };
        let gl = Gl::new();
        let penguin = PenguinRig::build();
        let props = PropMeshes::build();
        let terrain = TerrainMesh::new();
        let sounds = audio_ready.then(Sounds::new);

        Self {
            screen: Screen::Title,
            zh,
            style,
            seed,
            paused: false,
            pause_sel: 0,
            result_sel: 0,
            new_record: false,
            autopilot: false,
            time: 0.0,
            swap_pop: 0.0,
            save,
            run: None,
            gl,
            penguin,
            props,
            terrain,
            sounds,
        }
    }

    pub fn play_sfx(&self, s: Sfx) {
        if let Some(ref snd) = self.sounds {
            snd.play(s);
        }
    }

    pub fn start_run(&mut self, seed: u64) {
        self.seed = seed;
        self.save.seed = seed;
        self.save.set_ride_style(self.style);
        self.save.store();
        self.run = Some(Run::new(seed, self.style));
        self.screen = Screen::Playing;
        self.paused = false;
        self.pause_sel = 0;
        self.new_record = false;
        self.play_sfx(Sfx::Click);
    }

    pub fn atmosphere(&self) -> Atmosphere {
        match (&self.screen, &self.run) {
            (Screen::Title | Screen::Icon | Screen::Cover, _) => Atmosphere::at_distance(0.0),
            (_, Some(r)) => Atmosphere::at_distance(r.distance),
            _ => Atmosphere::at_distance(0.0),
        }
    }

    pub fn update(&mut self, dt: f32, c: &Controls) {
        let dt = dt.clamp(0.001, 0.05);
        self.time += dt;
        self.swap_pop = (self.swap_pop - dt * 3.2).max(0.0);

        if c.lang_pressed() {
            self.zh = !self.zh;
            self.save.lang = if self.zh { "zh".into() } else { "en".into() };
            self.save.store();
            self.play_sfx(Sfx::Click);
        }

        match self.screen {
            Screen::Title => self.update_title(c),
            Screen::Playing => self.update_playing(dt, c),
            Screen::Result => self.update_result(c),
            Screen::Icon | Screen::Cover => {}
        }
    }

    fn update_title(&mut self, c: &Controls) {
        if c.nav(Button::Left) || c.nav(Button::Right) || c.swap_board_pressed() {
            self.style = self.style.toggle();
            self.swap_pop = 1.0;
            self.save.set_ride_style(self.style);
            self.save.store();
            self.play_sfx(Sfx::SwitchBoard);
        }
        if c.nav(Button::Up) {
            self.seed = self.seed.wrapping_add(137) % 9999 + 1;
            self.play_sfx(Sfx::Click);
        }
        if c.nav(Button::Down) {
            self.seed = (self.seed + 9861) % 9999 + 1;
            self.play_sfx(Sfx::Click);
        }
        if c.pressed(Button::A) || c.pressed(Button::Start) {
            let s = self.seed;
            self.start_run(s);
        }
    }

    fn update_playing(&mut self, dt: f32, c: &Controls) {
        if c.pause_pressed() {
            self.paused = !self.paused;
            self.pause_sel = 0;
            self.play_sfx(Sfx::Click);
            return;
        }
        if self.paused {
            if c.nav(Button::Up) {
                self.pause_sel = (self.pause_sel + 2) % 3;
                self.play_sfx(Sfx::Click);
            }
            if c.nav(Button::Down) {
                self.pause_sel = (self.pause_sel + 1) % 3;
                self.play_sfx(Sfx::Click);
            }
            if c.pressed(Button::B) {
                self.paused = false;
                self.play_sfx(Sfx::Click);
            } else if c.pressed(Button::A) {
                match self.pause_sel {
                    0 => {
                        self.paused = false;
                        self.play_sfx(Sfx::Click);
                    }
                    1 => {
                        let s = self.seed;
                        self.start_run(s);
                    }
                    _ => {
                        self.paused = false;
                        self.screen = Screen::Title;
                        self.play_sfx(Sfx::Click);
                    }
                }
            }
            return;
        }

        // Allow hot-swapping Skis <-> Snowboard mid-run with X / Tab for instant comparison!
        if c.swap_board_pressed() {
            self.style = self.style.toggle();
            if let Some(ref mut r) = self.run {
                r.style = self.style;
            }
            self.save.set_ride_style(self.style);
            self.play_sfx(Sfx::SwitchBoard);
        }

        let input = if self.autopilot {
            self.run.as_ref().map(|r| r.autopilot()).unwrap_or_default()
        } else {
            RunInput {
                steer: c.steer_axis(),
                tuck: c.tuck_held(),
                jump: c.pressed(Button::A),
                hold_grab: c.down(Button::A) || c.down(Button::Y),
                flip_fwd: c.down(Button::Up),
                flip_back: c.down(Button::Down),
                look_back: c.look_back_held(),
            }
        };

        let mut finished = false;
        let mut sfx = Vec::new();
        if let Some(ref mut run) = self.run {
            run.update(dt, input);
            sfx.append(&mut run.sfx_queue);
            if run.over {
                finished = true;
            }
        }
        for s in sfx {
            self.play_sfx(s);
        }

        if finished {
            if let Some(ref run) = self.run {
                let dist = run.distance.round() as i32;
                let prev_best = self.save.best_distance;
                self.new_record = dist > prev_best && dist > 50;
                self.save.best_distance = self.save.best_distance.max(dist);
                self.save.best_score = self.save.best_score.max(run.score);
                self.save.best_speed = self.save.best_speed.max(run.best_speed_kmh);
                self.save.total_herrings += run.herrings;
                self.save.runs += 1;
                self.save.store();
            }
            self.result_sel = 0;
            self.screen = Screen::Result;
        }
    }

    fn update_result(&mut self, c: &Controls) {
        if c.nav(Button::Left) || c.nav(Button::Up) {
            self.result_sel = (self.result_sel + 2) % 3;
            self.play_sfx(Sfx::Click);
        }
        if c.nav(Button::Right) || c.nav(Button::Down) {
            self.result_sel = (self.result_sel + 1) % 3;
            self.play_sfx(Sfx::Click);
        }
        if c.swap_board_pressed() {
            self.style = self.style.toggle();
            self.save.set_ride_style(self.style);
            self.play_sfx(Sfx::SwitchBoard);
        }
        if c.pressed(Button::A) || c.pressed(Button::Start) {
            match self.result_sel {
                0 => {
                    let s = self.seed;
                    self.start_run(s);
                }
                1 => {
                    let next = (self.seed.wrapping_mul(1664525).wrapping_add(1013904223) % 9999) + 1;
                    self.start_run(next);
                }
                _ => {
                    self.screen = Screen::Title;
                    self.play_sfx(Sfx::Click);
                }
            }
        } else if c.pressed(Button::B) {
            self.screen = Screen::Title;
            self.play_sfx(Sfx::Click);
        }
    }

    /// Fast-forward the current run using autopilot (for deterministic captures/tests).
    pub fn fast_forward(&mut self, seconds: f32) {
        let steps = (seconds * 60.0).round() as usize;
        for _ in 0..steps {
            let inp = match self.run.as_ref() {
                Some(r) => r.autopilot(),
                None => break,
            };
            if let Some(ref mut r) = self.run {
                r.update(1.0 / 60.0, inp);
                r.sfx_queue.clear();
                if r.over {
                    break;
                }
            }
        }
    }
}
