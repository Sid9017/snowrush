//! Gizlet button & keyboard input via gizlet-device-input, plus direct
//! desktop Frostbeaks shortcuts (Shift tuck, Space hop, Q look-back, Tab swap board).

use gizlet_device_input::{self as device, Frame, InputConfig};
#[cfg(not(any(feature = "gizlet-os", target_os = "emscripten")))]
use raylib_sys::{self as ffi, KeyboardKey as K};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    L1,
    R1,
    L2,
    R2,
    Select,
    Start,
    L3,
    R3,
}

pub const BUTTONS: usize = device::BUTTONS;
const DIRS: [Button; 4] = [Button::Up, Button::Down, Button::Left, Button::Right];
const STEER: f32 = 0.55;

fn repeat(held: f32, down: bool, dt: f32) -> (f32, bool) {
    const FIRST: f32 = 0.36;
    const EVERY: f32 = 0.11;
    if !down {
        return (0.0, false);
    }
    let now = held + dt;
    let fires = held >= FIRST && ((held - FIRST) / EVERY).floor() != ((now - FIRST) / EVERY).floor();
    (now, fires)
}

pub struct Controls {
    input: device::Input,
    cur: [bool; BUTTONS],
    prev: [bool; BUTTONS],
    taps: [bool; BUTTONS],
    held: [f32; 4],
    repeat: [bool; 4],
    stick: (f32, f32),
    swap_ab: bool,
    // Extra desktop convenience keys matching Frostbeaks ergonomics
    key_shift: bool,
    key_q: bool,
    key_tab_pressed: bool,
    key_esc_pressed: bool,
    key_l_pressed: bool,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_mtime: Option<std::time::SystemTime>,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_checked: f64,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_scan_time: f64,
}

impl Controls {
    pub fn new() -> Self {
        let swap = std::env::var("GIZLET_SWAP_AB").is_ok_and(|v| v == "1");
        let mut config = InputConfig::load_mapping();
        config.swap_ab(swap);
        let swap_ab = swap && !config.from_file;
        Self {
            input: device::Input::new(config),
            cur: [false; BUTTONS],
            prev: [false; BUTTONS],
            taps: [false; BUTTONS],
            held: [0.0; 4],
            repeat: [false; 4],
            stick: (0.0, 0.0),
            swap_ab,
            key_shift: false,
            key_q: false,
            key_tab_pressed: false,
            key_esc_pressed: false,
            key_l_pressed: false,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_mtime: None,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_checked: -10.0,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_scan_time: 0.0,
        }
    }

    pub fn poll(&mut self, dt: f32, time: f64) {
        #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
        let read_time = {
            if time - self.evdev_checked >= 2.0 {
                self.evdev_checked = time;
                let mtime = std::fs::metadata("/dev/input").and_then(|m| m.modified()).ok();
                if self.evdev_mtime.is_none() {
                    self.evdev_mtime = mtime;
                } else if mtime != self.evdev_mtime {
                    self.evdev_mtime = mtime;
                    self.evdev_scan_time += 3.0;
                }
            }
            self.evdev_scan_time
        };
        #[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
        let read_time = time;
        let frame = self.input.read(read_time, false);
        self.update(&frame, dt);

        #[cfg(not(any(feature = "gizlet-os", target_os = "emscripten")))]
        unsafe {
            self.key_shift = ffi::IsKeyDown(K::KEY_LEFT_SHIFT as i32) || ffi::IsKeyDown(K::KEY_RIGHT_SHIFT as i32);
            self.key_q = ffi::IsKeyDown(K::KEY_Q as i32);
            self.key_tab_pressed = ffi::IsKeyPressed(K::KEY_TAB as i32);
            self.key_esc_pressed = ffi::IsKeyPressed(K::KEY_ESCAPE as i32);
            self.key_l_pressed = ffi::IsKeyPressed(K::KEY_L as i32);
        }
    }

    fn update(&mut self, frame: &Frame, dt: f32) {
        let mut buttons = frame.mapped.buttons;
        self.stick = frame.mapped.sticks[0];
        let steer = STEER.max(self.input.config.deadzone[0]);
        let raw = frame.mapped.raw[0];
        for (b, on) in [
            (Button::Up, raw.1 < -steer),
            (Button::Down, raw.1 > steer),
            (Button::Left, raw.0 < -steer),
            (Button::Right, raw.0 > steer),
        ] {
            buttons[b as usize] |= on;
        }
        self.prev = self.cur;
        self.cur = buttons;
        self.taps = frame.presses;
        for (i, d) in DIRS.iter().enumerate() {
            (self.held[i], self.repeat[i]) = repeat(self.held[i], self.cur[*d as usize], dt);
        }
    }

    pub fn down(&self, b: Button) -> bool {
        self.cur[b as usize]
    }

    pub fn pressed(&self, b: Button) -> bool {
        (self.cur[b as usize] && !self.prev[b as usize]) || self.taps[b as usize]
    }

    pub fn nav(&self, b: Button) -> bool {
        self.pressed(b) || DIRS.iter().position(|d| *d == b).is_some_and(|i| self.repeat[i])
    }

    pub fn steer_axis(&self) -> f32 {
        if self.stick.0.abs() > 0.08 {
            return self.stick.0.clamp(-1.0, 1.0);
        }
        let mut x = 0.0;
        if self.down(Button::Left) {
            x -= 1.0;
        }
        if self.down(Button::Right) {
            x += 1.0;
        }
        x
    }

    pub fn tuck_held(&self) -> bool {
        self.key_shift || self.down(Button::B) || self.down(Button::R1) || self.down(Button::Down)
    }

    pub fn look_back_held(&self) -> bool {
        self.key_q || self.down(Button::L1)
    }

    pub fn swap_board_pressed(&self) -> bool {
        self.key_tab_pressed || self.pressed(Button::X)
    }

    pub fn pause_pressed(&self) -> bool {
        self.key_esc_pressed || self.pressed(Button::Start)
    }

    pub fn lang_pressed(&self) -> bool {
        self.key_l_pressed || self.pressed(Button::Select)
    }

    pub fn label(&self, b: Button) -> &'static str {
        match (b, self.swap_ab) {
            (Button::A, false) | (Button::B, true) => "A",
            (Button::A, true) | (Button::B, false) => "B",
            (Button::X, _) => "X",
            (Button::Y, _) => "Y",
            (Button::L1, _) => "L1/Q",
            (Button::Start, _) => "Start",
            (Button::Select, _) => "Select",
            _ => "",
        }
    }
}
