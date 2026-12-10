//! Complete 2D backdrop + 3D world + 2D Supercell/Frostbeaks UI rendering.

use crate::app::{App, Screen};
use crate::game::Run;
use crate::gfx::{self, fade, mix, rgb, v, Align};
use crate::input::{Button, Controls};
use crate::m3::{v3, M4, V3};
use crate::penguin::{Pose, RideStyle};
use crate::render::{Atmosphere, Gl};
use crate::terrain::Mountain;
use raylib_sys::{self as ffi, Camera3D, Color};

// ---- Sky Dome, Aurora, Distant Alpine Peaks (2D Full-Bleed Backdrop) -----

pub fn draw_backdrop(app: &App) {
    let (l, t, r, b) = gfx::edges();
    let w = r - l;
    let h = b - t;
    let atm = app.atmosphere();

    // Horizon sits slightly above mid-screen for downhill vista feel
    let horiz_y = t + h * 0.56;
    gfx::grad_v(l, t, w, (horiz_y - t).max(1.0), atm.sky_top, atm.sky_mid);
    gfx::grad_v(l, horiz_y, w, (b - horiz_y).max(1.0), atm.sky_mid, atm.sky_horizon);

    // Glowing alpine sun / moon disc
    let sun_x = match app.screen {
        Screen::Title => 205.0,
        _ => 340.0 + (app.run.as_ref().map_or(0.0, |r| -r.yaw * 95.0)),
    };
    let sun_y = if atm.aurora_alpha > 0.5 { 86.0 } else { 118.0 };
    let sun_glow = if atm.aurora_alpha > 0.5 { rgb(0xA7F3D0) } else { atm.sun_col };
    gfx::circle(sun_x, sun_y, 78.0, fade(sun_glow, 0.14));
    gfx::circle(sun_x, sun_y, 44.0, fade(sun_glow, 0.28));
    gfx::circle(sun_x, sun_y, 20.0, fade(rgb(0xFFFDF5), 0.85));

    // Shimmering Aurora Borealis curtains during Twilight / Summit Night
    if atm.aurora_alpha > 0.02 {
        draw_aurora(l, t, w, app.time, atm.aurora_alpha);
    }

    // Parallax mountain range silhouettes
    let shift = app.run.as_ref().map_or(app.time * 4.0, |r| r.pos.x * 0.6);
    draw_mountain_ridge(l, r, horiz_y + 18.0, 68.0, shift * 0.35, 0.011, atm.mountain_far);
    draw_mountain_ridge(l, r, horiz_y + 42.0, 52.0, shift * 0.70 + 30.0, 0.016, atm.mountain_near);
}

fn draw_aurora(l: f32, t: f32, w: f32, time: f32, alpha: f32) {
    let strips = 36;
    let dx = w / strips as f32;
    for band in 0..2 {
        let base_y = t + 44.0 + band as f32 * 38.0;
        let col_a = if band == 0 { rgb(0x34D399) } else { rgb(0x38BDF8) };
        let col_b = if band == 0 { rgb(0xA78BFA) } else { rgb(0x2DD4BF) };
        for i in 0..strips {
            let x = l + i as f32 * dx;
            let phase = i as f32 * 0.24 + time * (0.9 + band as f32 * 0.35) + band as f32 * 2.0;
            let y = base_y + phase.sin() * 20.0 + (phase * 0.5).cos() * 11.0;
            let h = 48.0 + (phase * 1.3).sin().abs() * 34.0;
            let c = mix(col_a, col_b, phase.sin() * 0.5 + 0.5);
            let a = (0.18 + 0.14 * (phase * 0.8).cos().abs()) * alpha;
            gfx::grad_v(x, y - h * 0.4, dx + 2.0, h, fade(c, 0.0), fade(c, a));
            gfx::grad_v(x, y + h * 0.6, dx + 2.0, h * 0.5, fade(c, a), fade(c, 0.0));
        }
    }
}

fn draw_mountain_ridge(l: f32, r: f32, base_y: f32, amp: f32, shift: f32, freq: f32, col: Color) {
    let steps = 32;
    let dx = (r - l) / steps as f32;
    let peak_y = |x: f32| {
        let p = (x + shift) * freq;
        let h = ((p.sin() * 0.5 + 0.5).powf(1.4) * 0.65 + ((p * 2.3 + 1.4).sin() * 0.5 + 0.5) * 0.35) * amp;
        base_y - h
    };
    for i in 0..steps {
        let x0 = l + i as f32 * dx;
        let x1 = x0 + dx + 1.0;
        let y0 = peak_y(x0);
        let y1 = peak_y(x1);
        let bot = base_y + 180.0;
        gfx::triangle(v(x0, y0), v(x0, bot), v(x1, bot), col);
        gfx::triangle(v(x0, y0), v(x1, bot), v(x1, y1), col);
    }
}

// ---- 3D World Rendering --------------------------------------------------

pub fn draw_3d(app: &mut App) {
    match app.screen {
        Screen::Title => draw_title_3d(app),
        Screen::Playing | Screen::Result => draw_run_3d(app),
        Screen::Icon => draw_icon_3d(app),
        Screen::Cover => draw_cover_3d(app),
    }
}

fn draw_icon_3d(app: &mut App) {
    let atm = Atmosphere::at_distance(0.0);
    // Tight heroic bust portrait with breathing room around the top pom-pom for rounded icon masks
    let cam_pos = v3(0.30, 1.24, 2.75);
    let cam_target = v3(0.0, 1.04, 0.0);
    let cam = Camera3D {
        position: ffi::Vector3 { x: cam_pos.x, y: cam_pos.y, z: cam_pos.z },
        target: ffi::Vector3 { x: cam_target.x, y: cam_target.y, z: cam_target.z },
        up: ffi::Vector3 { x: 0.0, y: 1.0, z: 0.0 },
        fovy: 34.0,
        projection: ffi::CameraProjection::CAMERA_PERSPECTIVE as i32,
    };
    app.gl.set_atmosphere(&atm, cam_pos);
    unsafe { ffi::BeginMode3D(cam) };
    let pose = Pose {
        style: Some(RideStyle::Skis),
        steer: 0.12,
        tuck: 0.0,
        speed_norm: 0.35,
        air_time: 0.0,
        grab: false,
        spin_yaw: 0.0,
        flip_pitch: 0.0,
        slope_pitch: -0.05,
        crashed: 0.0,
        snowball: 0.0,
        time: 0.8,
    };
    app.penguin.draw(&mut app.gl, v3(0.0, 0.0, 0.0), -0.18, &pose, 2.1);
    unsafe { ffi::EndMode3D() };
}

fn draw_cover_3d(app: &mut App) {
    let mountain = Mountain::new(2026);
    let atm = app.atmosphere();
    // Cover z from -28..+156 so bright snow ground fills the entire foreground and ridge
    app.terrain.update(&mountain, 0.0, 0.0, &[], &[]);

    let py = mountain.base_height(0.0, 0.0);
    let cam_pos = v3(0.0, py + 2.25, 6.2);
    let cam_target = v3(0.0, py + 1.05, 0.0);
    let cam = Camera3D {
        position: ffi::Vector3 { x: cam_pos.x, y: cam_pos.y, z: cam_pos.z },
        target: ffi::Vector3 { x: cam_target.x, y: cam_target.y, z: cam_target.z },
        up: ffi::Vector3 { x: 0.0, y: 1.0, z: 0.0 },
        fovy: 38.0,
        projection: ffi::CameraProjection::CAMERA_PERSPECTIVE as i32,
    };
    app.gl.set_atmosphere(&atm, cam_pos);
    unsafe { ffi::BeginMode3D(cam) };

    app.terrain.draw(&mut app.gl);

    // Scenic snow pines and glacier seracs anchored into the real snow terrain on left & right flanks
    for &(px, pz, sc) in &[
        (-5.2, -3.2, 0.72),
        (-3.6, -5.5, 0.60),
        (5.2, -3.0, 0.72),
        (3.6, -5.6, 0.60),
    ] {
        let y = mountain.base_height(px, pz) - 0.45;
        let m = M4::scale(sc, sc, sc).then(&M4::translate(v3(px, y, pz)));
        app.gl.draw_mesh(&app.props.pine, &m, rgb(0xFFFFFF), 0.35, 0.0, 0.5);
        app.gl.draw_outline(&app.props.pine, &m, 1.3, rgb(0x161B2E));
    }
    for &(sx, sz, sc) in &[(-6.4, -1.8, 0.65), (6.4, -1.8, 0.65)] {
        let y = mountain.base_height(sx, sz) - 0.55;
        let m = M4::scale(sc, sc * 1.05, sc).then(&M4::translate(v3(sx, y, sz)));
        app.gl.draw_mesh(&app.props.serac, &m, rgb(0xFFFFFF), 0.55, 0.08, 0.5);
        app.gl.draw_outline(&app.props.serac, &m, 1.2, rgb(0x1E3A5F));
    }

    // Left hero: Twin Skis speed carve grounded on snow!
    let y_skis = mountain.base_height(-1.55, 0.35);
    let p_skis = v3(-1.55, y_skis, 0.35);
    draw_blob_shadow(p_skis + v3(0.0, 0.04, 0.0), 0.88);
    let pose_skis = Pose {
        style: Some(RideStyle::Skis),
        steer: 0.36,
        tuck: 0.18,
        speed_norm: 0.85,
        air_time: 0.0,
        grab: false,
        spin_yaw: 0.0,
        flip_pitch: 0.0,
        slope_pitch: -0.05,
        crashed: 0.0,
        snowball: 0.0,
        time: 1.4,
    };
    app.penguin.draw(&mut app.gl, p_skis, 0.28, &pose_skis, 1.7);

    // Right hero: Snowboard airborne Method grab over snow!
    let y_board = mountain.base_height(1.55, 0.20);
    let p_board = v3(1.55, y_board + 0.45, 0.20);
    draw_blob_shadow(v3(1.55, y_board + 0.04, 0.20), 0.68);
    let pose_board = Pose {
        style: Some(RideStyle::Snowboard),
        steer: -0.45,
        tuck: 0.0,
        speed_norm: 0.9,
        air_time: 0.4,
        grab: true,
        spin_yaw: 0.0,
        flip_pitch: -0.08,
        slope_pitch: -0.04,
        crashed: 0.0,
        snowball: 0.0,
        time: 1.4,
    };
    app.penguin.draw(&mut app.gl, p_board, -0.25, &pose_board, 1.7);

    unsafe { ffi::EndMode3D() };
}

fn draw_title_3d(app: &mut App) {
    let mountain = Mountain::new(app.seed);
    let atm = Atmosphere::at_distance(0.0);

    // Update terrain around showcase hill
    app.terrain.update(&mountain, 0.0, 26.0, &[], &[]);

    let py = mountain.base_height(0.0, 0.0);
    // Position Supercell penguin cleanly in left-center with breathing room under SNOWRUSH
    let penguin_pos = v3(0.0, py, 0.0);
    let cam_pos = v3(1.22, py + 1.88, 5.05);
    let cam_target = v3(0.98, py + 0.96, 0.0);

    let cam = Camera3D {
        position: ffi::Vector3 { x: cam_pos.x, y: cam_pos.y, z: cam_pos.z },
        target: ffi::Vector3 { x: cam_target.x, y: cam_target.y, z: cam_target.z },
        up: ffi::Vector3 { x: 0.0, y: 1.0, z: 0.0 },
        fovy: 37.0,
        projection: ffi::CameraProjection::CAMERA_PERSPECTIVE as i32,
    };

    app.gl.set_atmosphere(&atm, cam_pos);

    unsafe { ffi::BeginMode3D(cam) };

    app.terrain.draw(&mut app.gl);

    // Decorative mid-distance snow pines cleanly framing the hero on the slope
    for &(px, pz, sc) in &[
        (-6.2, -13.5, 0.92),
        (-2.8, -19.0, 1.05),
        (2.4, -22.0, 0.88),
        (7.2, -17.0, 0.95),
    ] {
        let y = mountain.base_height(px, pz);
        let m = M4::scale(sc, sc, sc).then(&M4::translate(v3(px, y - 0.6, pz)));
        app.gl.draw_mesh(&app.props.pine, &m, rgb(0xFFFFFF), 0.3, 0.0, 1.0);
        app.gl.draw_outline(&app.props.pine, &m, 1.2, rgb(0x161B2E));
    }

    // Heroic gently-swaying showcase pose with hop animation on board switch!
    let pop_y = (app.swap_pop * std::f32::consts::PI).sin() * 0.48;
    let showcase_yaw = 0.25 + (app.time * 0.75).sin() * 0.38;
    let pose = Pose {
        style: Some(app.style),
        steer: (app.time * 1.4).sin() * 0.22,
        tuck: 0.0,
        speed_norm: 0.28,
        air_time: if pop_y > 0.05 { 0.2 } else { 0.0 },
        grab: false,
        spin_yaw: app.swap_pop * std::f32::consts::TAU * 0.5,
        flip_pitch: 0.0,
        slope_pitch: -0.06,
        crashed: 0.0,
        snowball: 0.0,
        time: app.time,
    };
    draw_blob_shadow(penguin_pos + v3(0.0, 0.04, 0.0), 0.85);
    app.penguin
        .draw(&mut app.gl, penguin_pos + v3(0.0, pop_y, 0.0), showcase_yaw, &pose, 1.55);

    unsafe { ffi::EndMode3D() };
}

fn draw_run_3d(app: &mut App) {
    let Some(ref run) = app.run else { return };
    let atm = Atmosphere::at_distance(run.distance);

    app.terrain
        .update(&run.mountain, run.pos.x, run.pos.z, &run.ice_patches, &run.kickers);

    // Camera: Frostbeaks high-speed chase cam, smoothly reversing when holding Look Back (Q/L1)
    let lb = run.look_back_blend;
    let speed_t = ((run.vz - 16.0) / 36.0).clamp(0.0, 1.0);
    let shake_x = (run.time * 52.0).sin() * run.shake * 0.26;
    let shake_y = (run.time * 63.0).cos() * run.shake * 0.22;

    let fwd_cam = run.pos + v3(-run.steer_smooth * 1.35 + shake_x, 4.35 + run.air_time.min(1.0) * 0.6 + shake_y, -8.8 - speed_t * 1.6);
    let fwd_tgt = run.pos + v3(run.vx * 0.22, 0.35 - 3.6, 16.0);

    let back_cam = run.pos + v3(shake_x, 3.6 + shake_y, 9.5);
    let back_tgt = run.pos + v3(0.0, 2.5, -18.0);

    let cam_pos = fwd_cam.lerp(back_cam, lb);
    let cam_tgt = fwd_tgt.lerp(back_tgt, lb);
    let fovy = 56.0 + speed_t * 14.0 + if run.on_ice { 4.0 } else { 0.0 };

    let cam = Camera3D {
        position: ffi::Vector3 { x: cam_pos.x, y: cam_pos.y, z: cam_pos.z },
        target: ffi::Vector3 { x: cam_tgt.x, y: cam_tgt.y, z: cam_tgt.z },
        up: ffi::Vector3 { x: -run.steer_smooth * 0.06 * (1.0 - lb), y: 1.0, z: 0.0 },
        fovy,
        projection: ffi::CameraProjection::CAMERA_PERSPECTIVE as i32,
    };

    app.gl.set_atmosphere(&atm, cam_pos);

    unsafe { ffi::BeginMode3D(cam) };

    // 1. Snow terrain
    app.terrain.draw(&mut app.gl);

    // 2. Twin ski tracks OR wide single snowboard carving track
    draw_trail_ribbons(run);

    // 3. Props inside view frustum (cull props colliding directly with the chase camera)
    let z_min = run.pos.z - 26.0;
    let z_max = run.pos.z + 150.0;
    for p in &run.props {
        if p.smashed || p.z < z_min || p.z > z_max {
            continue;
        }
        let y = run.mountain.height(p.x, p.z, &run.kickers);
        let cam_dx = p.x - cam_pos.x;
        let cam_dz = p.z - cam_pos.z;
        if cam_dx * cam_dx + cam_dz * cam_dz < 18.0 {
            continue;
        }
        app.props.draw_prop(&mut app.gl, p, y, run.time);
    }

    // 4. Supercell penguin hero + grounded shadow
    let ground_y = run.mountain.height(run.pos.x, run.pos.z, &run.kickers);
    let air_h = (run.pos.y - ground_y).max(0.0);
    let shadow_r = (0.85 - air_h * 0.06).clamp(0.32, 0.85);
    draw_blob_shadow(v3(run.pos.x, ground_y + 0.05, run.pos.z), shadow_r);
    let pose = run.pose();
    app.penguin.draw(&mut app.gl, run.pos, run.yaw, &pose, 1.45);

    // 5. Rolling Wall of Avalanche behind the player!
    draw_avalanche(run, &mut app.gl, &app.props.puff);

    // 6. Snow spray & smash particles
    for pt in &run.particles {
        let k = (pt.life / pt.max_life).clamp(0.0, 1.0);
        let s = pt.scale * (0.4 + 0.6 * k);
        let m = M4::scale(s, s, s).then(&M4::translate(pt.pos));
        app.gl.draw_mesh(&app.props.particle, &m, pt.color, 0.2, 0.25, 0.8);
    }

    unsafe { ffi::EndMode3D() };
}

fn draw_blob_shadow(p: V3, radius: f32) {
    unsafe {
        ffi::rlDisableBackfaceCulling();
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        let segs = 14;
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            ffi::rlColor4ub(18, 32, 62, 105);
            ffi::rlVertex3f(p.x, p.y, p.z);
            ffi::rlColor4ub(18, 32, 62, 0);
            ffi::rlVertex3f(p.x + a0.cos() * radius, p.y, p.z + a0.sin() * radius * 1.25);
            ffi::rlVertex3f(p.x + a1.cos() * radius, p.y, p.z + a1.sin() * radius * 1.25);
        }
        ffi::rlEnd();
        ffi::rlEnableBackfaceCulling();
    }
}

fn draw_trail_ribbons(run: &Run) {
    let trail = &run.trail;
    if trail.len() < 2 {
        return;
    }
    let lift = |p: V3| v3(p.x, run.mountain.height(p.x, p.z, &run.kickers) + 0.16, p.z);
    unsafe {
        ffi::rlDrawRenderBatchActive();
        ffi::rlSetTexture(0);
        ffi::rlDisableBackfaceCulling();
        ffi::rlDisableDepthMask();
        ffi::rlBegin(ffi::RL_QUADS as i32);
        let total = trail.len() as f32;
        for i in 0..trail.len() - 1 {
            let a = trail[i];
            let b = trail[i + 1];
            if a.airborne || b.airborne {
                continue;
            }
            let alpha = ((i as f32 / total).powf(0.55) * 220.0) as u8;
            match a.style {
                RideStyle::Skis => {
                    // Crisp twin parallel ski tracks (Frostbeaks signature look)
                    for offset in [-0.26f32, 0.26] {
                        let hw = 0.11;
                        let a_l = lift(a.pos + a.right * (offset - hw));
                        let a_r = lift(a.pos + a.right * (offset + hw));
                        let b_l = lift(b.pos + b.right * (offset - hw));
                        let b_r = lift(b.pos + b.right * (offset + hw));
                        ffi::rlColor4ub(138, 194, 245, alpha);
                        ffi::rlVertex3f(a_l.x, a_l.y, a_l.z);
                        ffi::rlVertex3f(a_r.x, a_r.y, a_r.z);
                        ffi::rlVertex3f(b_r.x, b_r.y, b_r.z);
                        ffi::rlVertex3f(b_l.x, b_l.y, b_l.z);
                    }
                }
                RideStyle::Snowboard => {
                    // Wide smooth single snowboard carving trench
                    let hwa = a.width * 0.65;
                    let hwb = b.width * 0.65;
                    let a_l = lift(a.pos - a.right * hwa);
                    let a_r = lift(a.pos + a.right * hwa);
                    let b_l = lift(b.pos - b.right * hwb);
                    let b_r = lift(b.pos + b.right * hwb);
                    ffi::rlColor4ub(122, 184, 242, alpha);
                    ffi::rlVertex3f(a_l.x, a_l.y, a_l.z);
                    ffi::rlVertex3f(a_r.x, a_r.y, a_r.z);
                    ffi::rlVertex3f(b_r.x, b_r.y, b_r.z);
                    ffi::rlVertex3f(b_l.x, b_l.y, b_l.z);
                }
            }
        }
        ffi::rlEnd();
        ffi::rlDrawRenderBatchActive();
        ffi::rlEnableDepthMask();
        ffi::rlEnableBackfaceCulling();
    }
}

fn draw_avalanche(run: &Run, gl: &mut Gl, puff: &ffi::Mesh) {
    let az = run.avalanche_z;
    if run.pos.z - az > 125.0 {
        return;
    }
    let cx = run.mountain.corridor_center(az);
    for i in -5..=5 {
        let fi = i as f32;
        let x = cx + fi * 4.6 + (run.time * 2.2 + fi).sin() * 1.1;
        let z = az - fi.abs() * 0.65 + (run.time * 3.1 + fi * 1.7).cos() * 1.2;
        let y = run.mountain.base_height(x, z);
        let r = 4.6 + (run.time * 4.0 + fi * 2.3).sin().abs() * 2.4;
        let m = M4::scale(r, r * 0.92, r)
            .then(&M4::pitch(run.time * 3.5 + fi))
            .then(&M4::translate(v3(x, y + r * 0.52, z)));
        gl.draw_mesh(puff, &m, rgb(0xF0F8FF), 0.35, 0.14, 0.75);
        gl.draw_outline(puff, &m, 1.2, rgb(0x6B8CB5));
    }
}

// ---- 2D Supercell / Frostbeaks Overlay UI --------------------------------

pub fn draw_2d(app: &App, controls: &Controls) {
    if app.screen == Screen::Icon {
        // Soft sunlit glow behind portrait + crisp snowflakes; zero text for clean 64x64 readability
        gfx::circle(72.0, 88.0, 12.0, fade(rgb(0xFFFFFF), 0.28));
        gfx::circle(548.0, 112.0, 15.0, fade(rgb(0xFFFFFF), 0.24));
        gfx::circle(108.0, 390.0, 10.0, fade(rgb(0xFFFFFF), 0.22));
        gfx::circle(534.0, 360.0, 12.0, fade(rgb(0xFFFFFF), 0.22));
        return;
    }
    if app.screen == Screen::Cover {
        draw_falling_snow(app);
        // Clean bold hero title centered at top of the 16:9 key art (no small text)
        gfx::text_outline("SNOWRUSH", 320.0, 26.0, 74.0, rgb(0xFFFFFF), rgb(0x14213D), 4.2, Align::Center);
        gfx::grad_h(176.0, 106.0, 288.0, 6.0, rgb(0x2DD4BF), rgb(0xFF7B00));
        return;
    }
    draw_falling_snow(app);
    match app.screen {
        Screen::Title => draw_title_ui(app, controls),
        Screen::Playing => {
            draw_hud(app, controls);
            if app.paused {
                draw_pause_overlay(app);
            }
        }
        Screen::Result => {
            draw_hud(app, controls);
            draw_result_overlay(app);
        }
        Screen::Icon | Screen::Cover => {}
    }
}

fn draw_falling_snow(app: &App) {
    let (l, t, r, b) = gfx::edges();
    let w = r - l;
    let h = b - t;
    let atm = app.atmosphere();
    let count = (26.0 * atm.snow_density).round() as usize;
    let speed = app.run.as_ref().map_or(32.0, |run| 45.0 + run.vz * 2.4);
    for i in 0..count {
        let fi = i as f32;
        let fx = ((fi * 97.3 + app.time * (18.0 + (i % 5) as f32 * 8.0) + (app.time + fi).sin() * 22.0).rem_euclid(w)) + l;
        let fy = ((fi * 61.7 + app.time * (speed + (i % 4) as f32 * 22.0)).rem_euclid(h)) + t;
        let rad = 2.0 + (i % 4) as f32 * 1.4;
        let alpha = 0.20 + (i % 3) as f32 * 0.12;
        gfx::circle(fx, fy, rad, fade(rgb(0xFFFFFF), alpha));
    }
}

fn draw_title_ui(app: &App, c: &Controls) {
    let zh = app.zh;

    // Top-left Frostbeaks / Supercell hero emblem
    gfx::text(
        if zh { "雪崩追击 · Q版极限速降" } else { "DOWNHILL · PENGUIN · MAYHEM" },
        28.0,
        22.0,
        13.0,
        fade(rgb(0xE0F2FE), 0.92),
        Align::Left,
    );
    gfx::text_outline("SNOWRUSH", 26.0, 38.0, 48.0, rgb(0xFFFFFF), rgb(0x14213D), 3.0, Align::Left);
    // Signature Frostbeaks gradient bar under title
    gfx::grad_h(28.0, 92.0, 176.0, 5.0, rgb(0x2DD4BF), rgb(0xFF7B00));

    // Best record badge bottom-left
    if app.save.best_distance > 0 {
        gfx::rrect(24.0, 396.0, 212.0, 44.0, 12.0, fade(rgb(0x0F172A), 0.65));
        gfx::rrect_lines(24.0, 396.0, 212.0, 44.0, 12.0, 1.5, fade(rgb(0x7DD3FC), 0.55));
        let lbl = if zh {
            format!("最高纪录  {}m  ·  {}分", app.save.best_distance, app.save.best_score)
        } else {
            format!("BEST  {}m  ·  {} PTS", app.save.best_distance, app.save.best_score)
        };
        gfx::text(&lbl, 36.0, 409.0, 14.0, rgb(0xFFE066), Align::Left);
    }

    // Right panel: Supercell-style chunky Gear Selector (Twin Skis vs Snowboard)
    let px = 342.0;
    let py = 36.0;
    let pw = 274.0;
    let ph = 374.0;
    gfx::rrect(px + 4.0, py + 6.0, pw, ph, 18.0, fade(rgb(0x091124), 0.45));
    gfx::rrect(px, py, pw, ph, 18.0, fade(rgb(0x132444), 0.88));
    gfx::rrect_lines(px, py, pw, ph, 18.0, 2.4, rgb(0x4EA8DE));

    gfx::text(
        if zh { "选择滑雪装备" } else { "CHOOSE YOUR GEAR" },
        px + pw * 0.5,
        py + 16.0,
        16.0,
        rgb(0xBAE6FD),
        Align::Center,
    );

    // Two selectable gear tabs: TWIN SKIS vs SNOWBOARD
    let tab_w = 118.0;
    let tab_h = 56.0;
    let tab_y = py + 44.0;
    for (idx, (st, en, cn, accent)) in [
        (RideStyle::Skis, "TWIN SKIS", "双板滑雪", rgb(0xFFD43B)),
        (RideStyle::Snowboard, "SNOWBOARD", "单板滑雪", rgb(0xFF6B2B)),
    ]
    .iter()
    .enumerate()
    {
        let tx = px + 14.0 + idx as f32 * (tab_w + 10.0);
        let active = app.style == *st;
        let fill = if active { *accent } else { rgb(0x1E355E) };
        let border = if active { rgb(0xFFFFFF) } else { fade(rgb(0x7DD3FC), 0.35) };
        let ink = if active { rgb(0x141E33) } else { rgb(0xCBD5E1) };
        gfx::rrect(tx, tab_y, tab_w, tab_h, 12.0, fill);
        gfx::rrect_lines(tx, tab_y, tab_w, tab_h, 12.0, if active { 2.6 } else { 1.2 }, border);
        gfx::text(if zh { cn } else { en }, tx + tab_w * 0.5, tab_y + 11.0, 17.0, ink, Align::Center);
        let sub = match (st, zh) {
            (RideStyle::Skis, true) => "高速稳定 · 双轨",
            (RideStyle::Skis, false) => "FAST · TWIN TRACK",
            (RideStyle::Snowboard, true) => "灵巧特技 · 单轨",
            (RideStyle::Snowboard, false) => "AGILE · +20% TRICK",
        };
        gfx::text(sub, tx + tab_w * 0.5, tab_y + 34.0, 11.0, fade(ink, 0.85), Align::Center);
    }

    // Stat bars comparing Skis vs Snowboard
    let (spd, crv, trk, desc) = match (app.style, zh) {
        (RideStyle::Skis, true) => (0.94, 0.72, 0.76, "极速更高、直线稳健，冰面控刃更强！"),
        (RideStyle::Skis, false) => (0.94, 0.72, 0.76, "Higher top speed & steadier grip on glare ice."),
        (RideStyle::Snowboard, true) => (0.82, 0.96, 0.98, "侧身炫酷刻滑，空中转体更快、特技分 +20%！"),
        (RideStyle::Snowboard, false) => (0.82, 0.96, 0.98, "Sideways carve stance, faster spins & +20% tricks!"),
    };

    let sy = py + 120.0;
    draw_stat_bar(px + 18.0, sy, pw - 36.0, if zh { "极速  SPEED" } else { "TOP SPEED" }, spd, rgb(0x38BDF8));
    draw_stat_bar(px + 18.0, sy + 42.0, pw - 36.0, if zh { "刻滑  CARVE" } else { "CARVE AGILITY" }, crv, rgb(0x4ADE80));
    draw_stat_bar(px + 18.0, sy + 84.0, pw - 36.0, if zh { "特技  TRICKS" } else { "AIR & TRICKS" }, trk, rgb(0xFFD43B));

    gfx::text(desc, px + pw * 0.5, sy + 130.0, 12.5, rgb(0xE2E8F0), Align::Center);

    // Seed selector pill
    let seed_y = py + 276.0;
    gfx::rrect(px + 18.0, seed_y, pw - 36.0, 28.0, 8.0, fade(rgb(0x0B1528), 0.7));
    let seed_lbl = if zh {
        format!("雪山种子  #{}   (上/下切换)", app.seed)
    } else {
        format!("MOUNTAIN SEED  #{}   (UP/DN)", app.seed)
    };
    gfx::text(&seed_lbl, px + pw * 0.5, seed_y + 6.0, 13.0, rgb(0x93C5FD), Align::Center);

    // Chunky Supercell yellow CTA button: DROP IN!
    let btn_y = py + 314.0;
    let pulse = (app.time * 4.5).sin() * 1.5;
    gfx::rrect(px + 18.0, btn_y + 4.0, pw - 36.0, 44.0, 14.0, rgb(0xB45309));
    gfx::rrect(px + 18.0, btn_y - pulse * 0.4, pw - 36.0, 42.0, 14.0, rgb(0xFFD43B));
    gfx::rrect(px + 22.0, btn_y + 2.0 - pulse * 0.4, pw - 44.0, 15.0, 8.0, fade(rgb(0xFFFFFF), 0.35));
    gfx::rrect_lines(px + 18.0, btn_y - pulse * 0.4, pw - 36.0, 42.0, 14.0, 2.2, rgb(0x14213D));
    gfx::text_outline(
        if zh { "出发滑雪!" } else { "DROP IN!" },
        px + pw * 0.5,
        btn_y + 10.0 - pulse * 0.4,
        22.0,
        rgb(0x14213D),
        rgb(0xFFFBEB),
        1.2,
        Align::Center,
    );

    // Bottom prompt bar
    let prompt = if zh {
        format!("←/→ 切换单双板  ·  {} 开始  ·  Select/L 中英切换", c.label(Button::A))
    } else {
        format!("←/→ Switch Gear  ·  {} Drop In  ·  Select/L Language", c.label(Button::A))
    };
    gfx::rrect(16.0, 448.0, 608.0, 24.0, 10.0, fade(rgb(0x0F172A), 0.6));
    gfx::text(&prompt, 320.0, 453.0, 12.5, rgb(0xE2E8F0), Align::Center);
}

fn draw_stat_bar(x: f32, y: f32, w: f32, label: &str, frac: f32, fill: Color) {
    gfx::text(label, x, y, 12.5, rgb(0xCBD5E1), Align::Left);
    gfx::text(&format!("{}%", (frac * 100.0).round() as i32), x + w, y, 12.5, fill, Align::Right);
    let by = y + 18.0;
    gfx::rrect(x, by, w, 12.0, 6.0, rgb(0x0B1528));
    gfx::rrect(x, by, (w * frac).max(12.0), 12.0, 6.0, fill);
    gfx::rrect(x + 2.0, by + 2.0, (w * frac - 4.0).max(8.0), 4.0, 2.0, fade(rgb(0xFFFFFF), 0.35));
}

fn draw_hud(app: &App, _c: &Controls) {
    let Some(ref run) = app.run else { return };
    let zh = app.zh;

    // 1. Top-left: Distance, Score, Herring count (clean Frostbeaks layout)
    gfx::text(if zh { "距离" } else { "DISTANCE" }, 20.0, 14.0, 11.0, fade(rgb(0xFFE066), 0.9), Align::Left);
    gfx::text_outline(
        &format!("{}m", run.distance.round() as i32),
        20.0,
        26.0,
        30.0,
        rgb(0xFFFFFF),
        rgb(0x0F172A),
        2.2,
        Align::Left,
    );

    gfx::text(if zh { "得分" } else { "SCORE" }, 20.0, 62.0, 11.0, fade(rgb(0x7DD3FC), 0.9), Align::Left);
    gfx::text_outline(
        &format!("{}", run.score),
        20.0,
        74.0,
        22.0,
        rgb(0xFFFFFF),
        rgb(0x0F172A),
        1.8,
        Align::Left,
    );

    // Herring pill
    gfx::rrect(20.0, 104.0, 82.0, 22.0, 10.0, fade(rgb(0x0F172A), 0.55));
    gfx::circle(33.0, 115.0, 5.5, rgb(0x38BDF8));
    gfx::text(
        &format!("{} {}", if zh { "鲱鱼" } else { "FISH" }, run.herrings),
        44.0,
        108.0,
        12.0,
        rgb(0xE0F2FE),
        Align::Left,
    );

    // 2. Top-right: Combo multiplier + decay bar + Current Mountain Band
    let (band, loop_num) = run.band();
    let band_str = if loop_num > 1 {
        format!("{} · L{}", band.name(zh), loop_num)
    } else {
        band.name(zh).to_string()
    };
    gfx::rrect(470.0, 14.0, 150.0, 22.0, 10.0, fade(rgb(0x0F172A), 0.52));
    gfx::text(&band_str, 545.0, 19.0, 11.5, rgb(0xBAE6FD), Align::Center);

    if run.combo > 1 || run.combo_timer > 0.0 {
        let col = if run.combo >= 5 { rgb(0xFF6B2B) } else { rgb(0xFFD43B) };
        gfx::text_outline(&format!("x{}", run.combo), 618.0, 42.0, 32.0, col, rgb(0x0F172A), 2.2, Align::Right);
        let frac = (run.combo_timer / 4.6).clamp(0.0, 1.0);
        gfx::rrect(522.0, 78.0, 96.0, 7.0, 3.5, fade(rgb(0x0F172A), 0.65));
        gfx::rrect(522.0, 78.0, 96.0 * frac, 7.0, 3.5, col);
    }

    // 3. Center-top: Dynamic trick / smash callouts & Glare Ice badge
    if run.on_ice {
        gfx::rrect(252.0, 18.0, 136.0, 24.0, 12.0, fade(rgb(0x0284C7), 0.85));
        gfx::rrect_lines(252.0, 18.0, 136.0, 24.0, 12.0, 1.5, rgb(0xBAE6FD));
        gfx::text(
            if zh { "冰面极速!" } else { "GLARE ICE!" },
            320.0,
            23.0,
            13.0,
            rgb(0xFFFFFF),
            Align::Center,
        );
    }

    for (idx, call) in run.callouts.iter().rev().enumerate() {
        let a = (call.timer / 0.45).min(1.0);
        let y = 112.0 + idx as f32 * 28.0 - (1.55 - call.timer) * 8.0;
        let label = if zh { &call.text_zh } else { &call.text_en };
        let msg = if call.points > 0 {
            format!("{label}  +{}", call.points)
        } else {
            label.clone()
        };
        gfx::text_outline(&msg, 320.0, y, 20.0, fade(call.color, a), fade(rgb(0x0F172A), a), 2.0, Align::Center);
    }

    // 4. Bottom-left: Frostbeaks Avalanche Distance & Gradient Danger Bar (with crisp dark pill)
    let danger = (1.0 - run.avalanche_gap / 60.0).clamp(0.0, 1.0);
    let flash = if run.avalanche_gap < 18.0 {
        0.55 + 0.45 * (run.time * 14.0).sin().abs()
    } else {
        1.0
    };
    let aval_col = if run.avalanche_gap < 18.0 {
        fade(rgb(0xFF4D5A), flash)
    } else {
        rgb(0xFFFFFF)
    };
    gfx::rrect(14.0, 412.0, 174.0, 44.0, 12.0, fade(rgb(0x0F172A), 0.62));
    gfx::text(if zh { "雪崩距离" } else { "AVALANCHE" }, 22.0, 418.0, 12.0, aval_col, Align::Left);
    gfx::text_outline(
        &format!("{}m", run.avalanche_gap.round() as i32),
        180.0,
        416.0,
        15.0,
        aval_col,
        rgb(0x0F172A),
        1.4,
        Align::Right,
    );
    gfx::rrect(22.0, 439.0, 158.0, 8.0, 4.0, fade(rgb(0x091124), 0.85));
    let fill_w = (158.0 * (0.12 + 0.88 * danger)).min(158.0);
    gfx::grad_h(22.0, 439.0, fill_w, 8.0, rgb(0x4ADE80), rgb(0xFF4D5A));

    // 5. Bottom-right: Circular Frostbeaks Speedometer + Active Gear Pill
    let cx = 576.0;
    let cy = 414.0;
    let kmh = run.speed_kmh();
    let speed_frac = (kmh as f32 / 185.0).clamp(0.0, 1.0);
    gfx::circle(cx, cy, 42.0, fade(rgb(0x0F172A), 0.68));
    gfx::ring(cx, cy, 33.0, 40.0, 135.0, 405.0, fade(rgb(0xFFFFFF), 0.22));
    let arc_col = if run.on_ice {
        rgb(0x38BDF8)
    } else if run.tuck_amount > 0.3 || run.boost_timer > 0.0 {
        rgb(0xFF6B2B)
    } else {
        rgb(0xFFD43B)
    };
    gfx::ring(cx, cy, 33.0, 40.0, 135.0, 135.0 + 270.0 * speed_frac, arc_col);
    gfx::text_outline(&format!("{kmh}"), cx, cy - 15.0, 24.0, rgb(0xFFFFFF), rgb(0x0F172A), 1.8, Align::Center);
    gfx::text("km/h", cx, cy + 12.0, 11.0, rgb(0xE2E8F0), Align::Center);

    // Gear badge beside speedometer
    let (gear_lbl, gear_col) = match (run.style, zh) {
        (RideStyle::Skis, true) => ("双板", rgb(0xFFD43B)),
        (RideStyle::Skis, false) => ("SKIS", rgb(0xFFD43B)),
        (RideStyle::Snowboard, true) => ("单板", rgb(0xFF6B2B)),
        (RideStyle::Snowboard, false) => ("BOARD", rgb(0xFF6B2B)),
    };
    gfx::rrect(460.0, 426.0, 64.0, 24.0, 11.0, gear_col);
    gfx::rrect_lines(460.0, 426.0, 64.0, 24.0, 11.0, 1.8, rgb(0x14213D));
    gfx::text(gear_lbl, 492.0, 431.0, 13.0, rgb(0x14213D), Align::Center);

    // Minimalist bottom control hint with dark backdrop pill for snow readability
    let hint = if zh {
        "A/D 转向 · Shift 俯冲 · Space 跳/抓板 · Q 回头 · X 切板"
    } else {
        "A/D Steer · Shift Tuck · Space Hop/Grab · Q Look Back · X Gear"
    };
    gfx::rrect(198.0, 456.0, 254.0, 19.0, 9.0, fade(rgb(0x0F172A), 0.56));
    gfx::text(hint, 325.0, 460.0, 10.0, rgb(0xF1F5F9), Align::Center);
}

fn draw_pause_overlay(app: &App) {
    let zh = app.zh;
    let (l, t, r, b) = gfx::edges();
    gfx::rect(l, t, r - l, b - t, fade(rgb(0x091124), 0.58));

    let (x, y, w, h) = (190.0, 130.0, 260.0, 210.0);
    gfx::rrect(x, y, w, h, 18.0, rgb(0x132444));
    gfx::rrect_lines(x, y, w, h, 18.0, 2.5, rgb(0x4EA8DE));
    gfx::text_outline(if zh { "游戏暂停" } else { "PAUSED" }, 320.0, y + 20.0, 28.0, rgb(0xFFFFFF), rgb(0x0F172A), 2.0, Align::Center);

    let items = if zh {
        ["继续滑雪", "重新开始", "返回选板"]
    } else {
        ["RESUME", "RESTART SEED", "GEAR SELECT"]
    };
    for (i, label) in items.iter().enumerate() {
        let by = y + 72.0 + i as f32 * 42.0;
        let sel = app.pause_sel == i;
        gfx::rrect(x + 28.0, by, w - 56.0, 34.0, 10.0, if sel { rgb(0xFFD43B) } else { rgb(0x1E355E) });
        gfx::text(label, 320.0, by + 8.0, 16.0, if sel { rgb(0x14213D) } else { rgb(0xE2E8F0) }, Align::Center);
    }
}

fn draw_result_overlay(app: &App) {
    let Some(ref run) = app.run else { return };
    let zh = app.zh;
    let (l, t, r, b) = gfx::edges();
    gfx::rect(l, t, r - l, b - t, fade(rgb(0x091124), 0.62));

    let (x, y, w, h) = (130.0, 78.0, 380.0, 324.0);
    gfx::rrect(x + 4.0, y + 6.0, w, h, 20.0, fade(rgb(0x000000), 0.4));
    gfx::rrect(x, y, w, h, 20.0, rgb(0x132444));
    gfx::rrect_lines(x, y, w, h, 20.0, 2.8, if app.new_record { rgb(0xFFD43B) } else { rgb(0x4EA8DE) });

    gfx::text_outline(
        if zh { "被雪崩吞没啦！" } else { "SWALLOWED BY AVALANCHE!" },
        320.0,
        y + 20.0,
        24.0,
        rgb(0xFFFFFF),
        rgb(0x0F172A),
        2.0,
        Align::Center,
    );
    if app.new_record {
        gfx::rrect(245.0, y + 52.0, 150.0, 22.0, 10.0, rgb(0xFFD43B));
        gfx::text(if zh { "新纪录 NEW BEST!" } else { "NEW RECORD!" }, 320.0, y + 56.0, 13.0, rgb(0x14213D), Align::Center);
    }

    let rows = [
        (if zh { "滑行距离" } else { "DISTANCE" }, format!("{} m", run.distance.round() as i32)),
        (if zh { "本局得分" } else { "SCORE" }, format!("{}", run.score)),
        (if zh { "最高时速" } else { "TOP SPEED" }, format!("{} km/h", run.best_speed_kmh)),
        (if zh { "最高连击" } else { "MAX COMBO" }, format!("x{}", run.max_combo)),
        (if zh { "收集鲱鱼" } else { "HERRINGS" }, format!("{}", run.herrings)),
    ];
    for (i, (k, val)) in rows.iter().enumerate() {
        let ry = y + 88.0 + i as f32 * 32.0;
        gfx::rrect(x + 24.0, ry, w - 48.0, 26.0, 8.0, fade(rgb(0x0B1528), 0.65));
        gfx::text(k, x + 36.0, ry + 5.0, 14.0, rgb(0x94A3B8), Align::Left);
        gfx::text(val, x + w - 36.0, ry + 5.0, 15.0, rgb(0xFFFFFF), Align::Right);
    }

    let btns = if zh {
        ["同图重滑", "换新雪山", "换板/主页"]
    } else {
        ["REPLAY", "NEW SEED", "GEAR"]
    };
    for (i, label) in btns.iter().enumerate() {
        let bx = x + 22.0 + i as f32 * 114.0;
        let by = y + 266.0;
        let sel = app.result_sel == i;
        gfx::rrect(bx, by, 106.0, 38.0, 11.0, if sel { rgb(0xFFD43B) } else { rgb(0x1E355E) });
        gfx::text(label, bx + 53.0, by + 10.0, 14.5, if sel { rgb(0x14213D) } else { rgb(0xE2E8F0) }, Align::Center);
    }
}
