//! The step loop: the field cadence (real-ROM regression).

use crate::app::App;
use crate::app::test_support::map_options;
use dq9_core::Hero;
use glam::Vec3;

/// The original updates the field on one VBlank out of two: this walks a flat, straight
/// segment of `X01M05` from the capture's start pose and asserts the exact raw angle and
/// fx position at every VBlank. Expected values are the verified samples of
/// `build/v01-20261107/review/cadence-30hz-field-review.md` §7 (original
/// `original-prep.jsonl` and `Hero::step(ticks = 2)` model): even steps hold the previous
/// pose, odd steps turn by `0x324 × 2` and accelerate/move by two ticks.
#[test]
fn field_cadence_holds_the_pose_and_matches_the_original_every_vblank() {
    let Some(rom) = testrom::load() else { return };
    let mut app = App::new_headless(map_options("X01M05", (1, 1, 1, true)), Some(rom.to_vec()));
    assert_eq!(app.tick, 0, "a fresh app starts on phase 0");
    assert!(
        !app.events.is_active() && app.events.pending_start().is_none(),
        "the flat segment must not be interrupted by an event"
    );
    let y = app
        .collision
        .ground_height(1.756, -3.041, 3.0)
        .expect("ground under the capture's start pose");
    // App yaw π is raw angle 0, facing +z at speed 0: the original's prepared state.
    app.hero = Some(Hero::at(Vec3::new(1.756, y, -3.041), std::f32::consts::PI));
    let hero = app.hero.expect("the map placed a hero");
    assert_eq!(hero.angle(), 0);
    assert_eq!(hero.speed(), 0);
    assert_eq!(hero.position_fx(), [7192, (y * 4096.0) as i32, -12455]);

    // `Hero::at` truncates -3.041 × 4096; the original's exact fx is not observable.
    const BASE_Z: i32 = -12455;
    const BASE_X: i32 = 7192;
    const ANGLES: [i32; 10] = [0, 1608, 3216, 4824, 6432, 8040, 9648, 11256, 12864, 12868];
    const Z_OFFSETS: [i32; 10] = [0, 0, -160, -454, -846, -1338, -1928, -2616, -3402, -4188];

    let mut held = app.hero.expect("hero").position_fx();
    let mut held_angle = 0;
    for step in 1..=19u64 {
        app.walk_step(Vec3::NEG_Z);
        assert_eq!(app.tick, step);
        let hero = app.hero.expect("the hero stays placed");
        let position = hero.position_fx();
        if step % 2 == 0 {
            // The intermediate VBlank holds the pose byte for byte; the camera still
            // follows it (per VBlank, not per game update).
            assert_eq!(hero.angle(), held_angle, "angle held on step {step}");
            assert_eq!(position, held, "position held on step {step}");
            assert_eq!(
                app.view.camera.target.z,
                hero.position().z,
                "camera follows the held pose on step {step}"
            );
            continue;
        }
        let sample = (step as usize - 1) / 2;
        assert_eq!(hero.angle(), ANGLES[sample], "raw angle on step {step}");
        assert!(
            (position[2] - (BASE_Z + Z_OFFSETS[sample])).abs() <= 2,
            "z fx on step {step}: {} (expected {} ± 2)",
            position[2],
            BASE_Z + Z_OFFSETS[sample]
        );
        assert!(
            (position[0] - BASE_X).abs() <= 1,
            "x fx on step {step}: {} (expected {BASE_X} ± 1)",
            position[0]
        );
        held = position;
        held_angle = hero.angle();
    }
    assert_eq!(held_angle, 12868, "the turn clamps on the target");
    assert!(!app.events.is_active());
}

/// The credits' event (`data/evspt_lv5/ev29350`) is what the scenario starts at the end of the
/// story: entering it puts the parsed roll on the screen (`docs/app/credits.md`).
#[test]
fn the_scenario_credits_event_starts_the_roll() {
    let Some(rom) = testrom::load() else { return };
    let mut app = App::new_headless(map_options("X01M05", (1, 1, 1, true)), Some(rom.to_vec()));
    app.events.queue(dq9_core::scenario::CREDITS_EVENT);
    let mut entered = false;
    for _ in 0..600 {
        app.run_steps(1);
        entered |= app.credits.is_some();
        if entered {
            break;
        }
    }
    assert!(
        entered,
        "ev29350 did not enter the roll: started {:?}",
        app.events.started()
    );
    let credits = app.credits.as_ref().expect("the roll");
    assert_eq!(credits.roll.room, 470);
    assert_eq!(credits.roll.lines.len(), 470);
    assert_eq!(credits.roll.end(), 13_666);
    assert!(
        (credits.roll.speed - 0.86).abs() < 1e-6,
        "speed {}",
        credits.roll.speed
    );
    assert!(!credits.done());
}

/// The roll scrolls at the file's speed for as long as it has lines to pass, then stands: a
/// second call after the end does not wrap it (`021d942c`, state 3).
#[test]
fn the_roll_plays_once_and_stands() {
    let Some(rom) = testrom::load() else { return };
    let mut credits = super::credits::Credits::new(rom).expect("the roll parses");
    // The set-up's fade does not scroll yet.
    for _ in 0..super::credits::FADE_FRAMES {
        credits.step();
    }
    assert_eq!(credits.scroll, 0.0);
    assert!(!credits.done());
    for _ in 0..15_000 {
        credits.step();
    }
    assert!(!credits.done(), "the roll still has lines at 15,000 frames");
    for _ in 0..1_000 {
        credits.step();
    }
    assert!(credits.done());
    assert_eq!(credits.scroll, credits.roll.end() as f32);
    credits.step();
    assert_eq!(credits.scroll, credits.roll.end() as f32, "it stands");
}

/// The first second of the roll: the ground and the opening headings, at `top - scroll`.
/// With `DQ9_EVIDENCE_DIR`, the frame's quads are rasterised to a PNG (local evidence).
#[test]
fn the_opening_frame_shows_the_roll() {
    let Some(rom) = testrom::load() else { return };
    let mut app = App::new_headless(map_options("X01M05", (1, 1, 1, true)), Some(rom.to_vec()));
    app.talk.set_rom(rom);
    let mut credits = super::credits::Credits::new(rom).expect("the roll parses");
    for _ in 0..super::credits::FADE_FRAMES + 60 {
        credits.step();
    }
    let quads = app
        .talk
        .with_ui(|atlas, font| credits.quads(atlas, font))
        .expect("the message font's atlas");
    assert_eq!(quads[0].dst, [0.0, 0.0, 256.0, 192.0], "the ground");
    let glyphs = &quads[1..];
    assert!(glyphs.len() > 20, "the headings' glyphs: {}", glyphs.len());
    let rows: std::collections::BTreeSet<i32> =
        glyphs.iter().map(|quad| quad.dst[1] as i32).collect();
    // "SQUARE ENIX CO., LTD." starts at 209 px, less the 51.6 px scrolled.
    assert!(rows.iter().any(|y| (150..165).contains(y)), "${rows:?}");
    assert!(rows.iter().all(|y| (0..192).contains(y)), "${rows:?}");

    if let Some(dir) = std::env::var_os("DQ9_EVIDENCE_DIR") {
        let atlas = app
            .talk
            .with_ui(|atlas, _| atlas.clone())
            .expect("the atlas");
        let rgba = rasterise(&atlas, &quads);
        std::fs::create_dir_all(&dir).unwrap();
        let file =
            std::fs::File::create(std::path::Path::new(&dir).join("credits-first-frame.png"))
                .unwrap();
        let mut encoder = png::Encoder::new(file, 256, 192);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&rgba)
            .unwrap();
    }
}

/// The quads of the credits on a 256×192 RGBA frame, nearest-sampled from the atlas: the same
/// rectangles the window's `Ui` draws, without a GPU.
#[cfg(all(test, windows))]
fn rasterise(atlas: &dq9_render::ui::Atlas, quads: &[dq9_render::ui::Quad]) -> Vec<u8> {
    let (w, h) = (256usize, 192usize);
    let mut pixels = vec![0u8; w * h * 4];
    for quad in quads {
        let [x, y, qw, qh] = quad.dst;
        let [sx, sy, sw, sh] = quad.src;
        let color = quad.color;
        for dy in 0..qh as i32 {
            for dx in 0..qw as i32 {
                let (px, py) = (x as i32 + dx, y as i32 + dy);
                if !(0..w as i32).contains(&px) || !(0..h as i32).contains(&py) {
                    continue;
                }
                let u = sx as f32 + (dx as f32 + 0.5) / qw * sw as f32;
                let v = sy as f32 + (dy as f32 + 0.5) / qh * sh as f32;
                let at = ((v as u32).min(atlas.height - 1) * atlas.width
                    + (u as u32).min(atlas.width - 1)) as usize
                    * 4;
                let src = &atlas.rgba[at..at + 4];
                let alpha = f32::from(src[3]) / 255.0 * color[3];
                let dst = (py as usize * w + px as usize) * 4;
                for (channel, &s) in src.iter().take(3).enumerate() {
                    let blended = f32::from(s) / 255.0 * color[channel] * alpha
                        + f32::from(pixels[dst + channel]) / 255.0 * (1.0 - alpha);
                    pixels[dst + channel] = (blended * 255.0).round() as u8;
                }
                pixels[dst + 3] = 255;
            }
        }
    }
    pixels
}
