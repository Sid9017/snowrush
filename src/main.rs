//! SnowRush: a 3D Supercell-style chibi penguin downhill ski & snowboard
//! arcade game inspired by Frostbeaks, built on the Gizlet Rust raylib
//! architecture.
//!
//! Environment:
//! - `GIZLET_SAVE_DIR`: progress directory (`./save` or platform app support dir).
//! - `GIZLET_LANG`: `en` for English, Simplified Chinese otherwise.
//! - `SNOWRUSH_WINDOW=WxH`: desktop window size (default fits monitor nicely).
//! - `SNOWRUSH_AUTOPILOT=1`: AI skier takes the slope.
//! - `SNOWRUSH_CAPTURE=FILE.png` with `SNOWRUSH_SCENE` (`icon`, `cover`,
//!   `title_skis`, `title_board`, `play_skis`, `play_board`, `sunset`,
//!   `aurora`, `avalanche`): render one frame to PNG and exit cleanly.

mod app;
mod game;
mod gfx;
mod input;
mod m3;
mod mesh;
mod penguin;
mod props;
mod render;
mod save;
mod screens;
mod sound;
mod terrain;

use app::{App, Screen};
use penguin::RideStyle;
use raylib_sys::{self as ffi, ConfigFlags as F};
use std::ffi::CString;

const KMS: bool = cfg!(feature = "gizlet-os");

#[cfg(target_os = "emscripten")]
fn browser_framebuffer() -> (i32, i32) {
    unsafe extern "C" {
        fn sr_screen_pixels(axis: i32) -> i32;
    }
    unsafe { (sr_screen_pixels(0), sr_screen_pixels(1)) }
}

fn env_size(name: &str) -> Option<(i32, i32)> {
    let v = std::env::var(name).ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--check-install") {
        let mut run = game::Run::new(2026, RideStyle::Skis);
        for _ in 0..600 {
            let inp = run.autopilot();
            run.update(1.0 / 60.0, inp);
            if run.over {
                break;
            }
        }
        assert!(run.distance > 200.0);
        println!("SnowRush check passed: skied {:.0}m with score {}.", run.distance, run.score);
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        println!("snowrush {version}");
        return;
    }

    let capture = std::env::var("SNOWRUSH_CAPTURE").ok();
    let asked = env_size("SNOWRUSH_WINDOW");
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS && !cfg!(target_os = "emscripten") {
        flags |= F::FLAG_MSAA_4X_HINT as u32 | F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
    }
    if capture.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }

    let batch = unsafe {
        ffi::SetTraceLogLevel(if KMS {
            ffi::TraceLogLevel::LOG_INFO
        } else {
            ffi::TraceLogLevel::LOG_ERROR
        } as i32);
        ffi::SetConfigFlags(flags);
        #[cfg(not(target_os = "emscripten"))]
        let (w, h) = if KMS { (0, 0) } else { asked.unwrap_or((960, 720)) };
        #[cfg(target_os = "emscripten")]
        let (w, h) = browser_framebuffer();
        ffi::InitWindow(w, h, c"SnowRush".as_ptr());
        if !ffi::IsWindowReady() || ffi::rlGetShaderIdDefault() == 0 {
            eprintln!("snowrush: failed to open graphics window");
            std::process::exit(1);
        }
        let mut batch = Box::new(ffi::rlLoadRenderBatch(32, 2048));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
        if !KMS && !cfg!(target_os = "emscripten") {
            ffi::SetWindowMinSize(320, 240);
        }
        batch
    };

    let audio = capture.is_none()
        && std::env::var("SNOWRUSH_MUTE").map_or(true, |v| v != "1")
        && unsafe {
            ffi::InitAudioDevice();
            ffi::IsAudioDeviceReady()
        };

    let mut controls = input::Controls::new();
    let mut app = App::new(save::Save::load(), audio);
    app.autopilot = std::env::var("SNOWRUSH_AUTOPILOT").is_ok_and(|v| v == "1");

    let mut frames_left = capture.as_ref().map(|_| setup_capture(&mut app));

    let start = unsafe { ffi::GetTime() };
    #[cfg(target_os = "emscripten")]
    let mut framebuffer = unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) };
    #[cfg(target_os = "emscripten")]
    let mut reported_screen = None;

    while !unsafe { ffi::WindowShouldClose() } {
        #[cfg(target_os = "emscripten")]
        {
            let next = browser_framebuffer();
            if next != framebuffer {
                unsafe { ffi::SetWindowSize(next.0, next.1) };
                framebuffer = next;
            }
        }

        let dt = if capture.is_some() {
            1.0 / 60.0
        } else {
            unsafe { ffi::GetFrameTime() }.min(0.08)
        };
        let now = unsafe { ffi::GetTime() } - start;
        controls.poll(dt, now);

        if capture.is_none() {
            app.update(dt, &controls);
        }

        #[cfg(target_os = "emscripten")]
        if reported_screen != Some((app.screen, app.paused)) {
            unsafe extern "C" {
                fn emscripten_run_script(script: *const std::ffi::c_char);
            }
            let script = CString::new(format!("globalThis.srScreen('{:?}', {})", app.screen, app.paused)).unwrap();
            unsafe { emscripten_run_script(script.as_ptr()) };
            reported_screen = Some((app.screen, app.paused));
        }

        let view = gfx::begin_frame();
        let shake = match &app.run {
            Some(r) if app.screen == Screen::Playing => (
                (r.time * 48.0).sin() * r.shake * 5.0,
                (r.time * 57.0).cos() * r.shake * 4.0,
            ),
            _ => (0.0, 0.0),
        };

        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(app.atmosphere().sky_top);
            ffi::BeginMode2D(gfx::camera(view, (0.0, 0.0)));
        }
        screens::draw_backdrop(&app);
        unsafe { ffi::EndMode2D() };

        screens::draw_3d(&mut app);

        unsafe { ffi::BeginMode2D(gfx::camera(view, shake)) };
        screens::draw_2d(&app, &controls);
        unsafe { ffi::EndMode2D() };

        if let (Some(path), Some(n)) = (&capture, &mut frames_left) {
            *n -= 1;
            if *n == 0 {
                unsafe {
                    ffi::rlDrawRenderBatchActive();
                    let img = ffi::LoadImageFromScreen();
                    if let Ok(c) = CString::new(path.as_str()) {
                        ffi::ExportImage(img, c.as_ptr());
                    }
                    ffi::UnloadImage(img);
                    ffi::EndDrawing();
                }
                break;
            }
        }
        unsafe { ffi::EndDrawing() };
    }

    drop(app);
    gfx::unload();
    unsafe {
        if audio {
            ffi::CloseAudioDevice();
        }
        ffi::rlSetRenderBatchActive(std::ptr::null_mut());
        ffi::rlUnloadRenderBatch(*batch);
        ffi::CloseWindow();
    }
}

fn setup_capture(app: &mut App) -> u32 {
    let scene = std::env::var("SNOWRUSH_SCENE").unwrap_or_else(|_| "title_skis".into());
    app.time = 1.2;
    match scene.as_str() {
        "icon" => {
            app.screen = Screen::Icon;
        }
        "cover" => {
            app.screen = Screen::Cover;
        }
        "title_skis" => {
            app.screen = Screen::Title;
            app.style = RideStyle::Skis;
            app.save.best_distance = 2480;
            app.save.best_score = 18450;
        }
        "title_board" => {
            app.screen = Screen::Title;
            app.style = RideStyle::Snowboard;
            app.save.best_distance = 2480;
            app.save.best_score = 18450;
        }
        "play_skis" => {
            app.style = RideStyle::Skis;
            app.start_run(2026);
            app.fast_forward(4.2);
            if let Some(ref mut r) = app.run {
                r.crash_timer = 0.0;
                r.snowball_timer = 0.0;
                r.on_ground = true;
                r.pos.y = r.mountain.height(r.pos.x, r.pos.z, &r.kickers);
                r.vz = 35.0;
                r.combo = 3;
                r.combo_timer = 3.6;
                r.callouts.retain(|c| c.points > 0);
            }
        }
        "play_board" => {
            app.style = RideStyle::Snowboard;
            app.start_run(2026);
            app.fast_forward(5.0);
            if let Some(ref mut r) = app.run {
                r.crash_timer = 0.0;
                r.snowball_timer = 0.0;
                r.on_ground = true;
                r.pos.y = r.mountain.height(r.pos.x, r.pos.z, &r.kickers);
                r.vz = 36.0;
                r.steer_smooth = 0.72;
                r.combo = 4;
                r.combo_timer = 3.5;
                r.callouts.retain(|c| c.points > 0);
            }
        }
        "sunset" => {
            app.style = RideStyle::Snowboard;
            app.start_run(2026);
            if let Some(ref mut r) = app.run {
                r.pos.z = 1280.0;
                r.pos.x = r.mountain.corridor_center(1280.0);
                r.distance = 1280.0;
                r.avalanche_z = 1246.0;
                r.avalanche_gap = 34.0;
                r.pos.y = r.mountain.base_height(r.pos.x, r.pos.z);
            }
            app.fast_forward(3.2);
            if let Some(ref mut r) = app.run {
                r.crash_timer = 0.0;
                r.on_ground = false;
                r.air_time = 0.45;
                r.pos.y = r.mountain.height(r.pos.x, r.pos.z, &r.kickers) + 2.4;
                r.grabbing = true;
                r.spin_yaw = 0.45;
                r.combo = 5;
                r.combo_timer = 3.8;
                r.callouts.retain(|c| c.points > 0);
            }
        }
        "aurora" | "avalanche" => {
            app.style = RideStyle::Skis;
            app.start_run(2026);
            if let Some(ref mut r) = app.run {
                r.pos.z = 3680.0;
                r.pos.x = r.mountain.corridor_center(3680.0);
                r.distance = 3680.0;
                r.avalanche_z = 3646.0;
                r.avalanche_gap = 34.0;
                r.pos.y = r.mountain.base_height(r.pos.x, r.pos.z);
            }
            app.fast_forward(2.4);
            if let Some(ref mut r) = app.run {
                r.crash_timer = 0.0;
                r.snowball_timer = 0.0;
                r.on_ground = true;
                r.pos.y = r.mountain.height(r.pos.x, r.pos.z, &r.kickers);
                r.vz = 36.0;
                r.callouts.clear();
                if scene == "aurora" {
                    r.avalanche_z = r.pos.z - 42.0;
                    r.avalanche_gap = 42.0;
                } else {
                    r.look_back_blend = 1.0;
                    r.avalanche_z = r.pos.z - 26.0;
                    r.avalanche_gap = 26.0;
                }
            }
        }
        _ => {
            app.screen = Screen::Title;
        }
    }
    4
}
