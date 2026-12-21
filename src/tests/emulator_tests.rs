use std::sync::Arc;
use std::time::Duration;

use ringbuf::traits::{Producer, Split};

use super::*;
use crate::emu_file::CompactDate;
use crate::fake_backend::FakeBackend;

/// An emulator running `core`, with the key map `Emulator::new` gives it.
fn emulator(core: &FakeBackend) -> Emulator {
    Emulator {
        core: core.boxed(),
        key_map: Emulator::build_keycode_map(),
        ..Default::default()
    }
}

/// A clock `ms` milliseconds past the previous frame.
fn time_after(ms: u64) -> Time {
    let mut time = Time::default();
    time.advance_by(Duration::from_millis(ms));
    time
}

fn rgba(r: u8, g: u8, b: u8) -> u32 {
    u32::from_ne_bytes([r, g, b, 255])
}

#[test]
fn input_mode_cycles_through_both_joystick_ports() {
    let mode = InputMode::default();
    assert_eq!(mode.joypad_port(), None);
    let mode = mode.next();
    assert_eq!((mode, mode.joypad_port()), (InputMode::Joystick1, Some(0)));
    let mode = mode.next();
    assert_eq!((mode, mode.joypad_port()), (InputMode::Joystick2, Some(1)));
    assert_eq!(mode.next(), InputMode::Keyboard);
}

#[test]
fn new_emulator_owns_a_raw_rgba_texture_and_wants_a_file() {
    let mut images = Assets::<Image>::default();
    let emu = Emulator::new(&mut images, Some(30), true, false);

    let image = images.get(&emu.image).expect("the texture is registered");
    assert_eq!(image.size(), UVec2::new(emu.width, emu.height));
    assert_eq!(image.texture_descriptor.format, TextureFormat::Rgba8Unorm);
    assert_eq!(
        image.data.as_ref().map(Vec::len),
        Some((emu.width * emu.height * 4) as usize)
    );
    assert!(emu.run_next, "a fresh emulator loads the first file");
    assert_eq!(emu.max_time, Some(30));
    assert!(emu.color_cycle);
    assert!(emu.core.is_none());
}

#[test]
fn keys_reach_the_core_with_the_held_modifiers() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let mut input = ButtonInput::<KeyCode>::default();
    input.press(KeyCode::ShiftLeft);
    input.press(KeyCode::KeyA);

    emu.feed_inputs(&input, &[], &default(), &default(), None);

    let shift = libretro::RETROKMOD_SHIFT as u16;
    assert!(
        core.lock()
            .keys
            .contains(&(libretro::RETROK_a, true, shift))
    );
    assert!(core.lock().joypad.is_empty());

    input.clear();
    input.release(KeyCode::KeyA);
    core.lock().keys.clear();
    emu.feed_inputs(&input, &[], &default(), &default(), None);
    assert_eq!(core.lock().keys, [(libretro::RETROK_a, false, shift)]);
}

#[test]
fn every_modifier_is_reported() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let mut input = ButtonInput::<KeyCode>::default();
    for key in [
        KeyCode::ControlLeft,
        KeyCode::AltLeft,
        KeyCode::SuperRight,
        KeyCode::NumLock,
        KeyCode::CapsLock,
        KeyCode::ScrollLock,
    ] {
        input.press(key);
    }
    input.clear();
    input.press(KeyCode::Space);

    emu.feed_inputs(&input, &[], &default(), &default(), None);

    let mods = libretro::RETROKMOD_CTRL
        | libretro::RETROKMOD_ALT
        | libretro::RETROKMOD_META
        | libretro::RETROKMOD_NUMLOCK
        | libretro::RETROKMOD_CAPSLOCK
        | libretro::RETROKMOD_SCROLLOCK;
    assert_eq!(
        core.lock().keys,
        [(libretro::RETROK_SPACE, true, mods as u16)]
    );
}

/// F12, RightCtrl and RightAlt are the frontend's own keys.
#[test]
fn frontend_hotkeys_never_reach_the_core() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let mut input = ButtonInput::<KeyCode>::default();
    for key in [KeyCode::F12, KeyCode::ControlRight, KeyCode::AltRight] {
        input.press(key);
    }
    emu.feed_inputs(&input, &[], &default(), &default(), None);

    input.clear();
    input.release_all();
    emu.feed_inputs(&input, &[], &default(), &default(), None);

    assert!(core.lock().keys.is_empty());
}

#[test]
fn joystick_mode_turns_cursor_keys_into_a_joypad() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.input_mode = InputMode::Joystick2;
    let mut input = ButtonInput::<KeyCode>::default();
    input.press(KeyCode::ArrowUp);
    input.press(KeyCode::KeyQ);

    emu.feed_inputs(&input, &[], &default(), &default(), None);

    assert_eq!(
        core.lock().joypad,
        [(1, libretro::RETRO_DEVICE_ID_JOYPAD_UP, true)]
    );
    // Anything that is not a joypad button is still typed.
    assert_eq!(core.lock().keys, [(libretro::RETROK_q, true, 0)]);

    input.clear();
    input.release(KeyCode::ArrowUp);
    emu.feed_inputs(&input, &[], &default(), &default(), None);
    assert_eq!(
        core.lock().joypad.last(),
        Some(&(1, libretro::RETRO_DEVICE_ID_JOYPAD_UP, false))
    );
}

#[test]
fn joypad_buttons_cover_the_fire_keys() {
    use libretro::*;
    for (key, id) in [
        (KeyCode::ArrowDown, RETRO_DEVICE_ID_JOYPAD_DOWN),
        (KeyCode::ArrowLeft, RETRO_DEVICE_ID_JOYPAD_LEFT),
        (KeyCode::ArrowRight, RETRO_DEVICE_ID_JOYPAD_RIGHT),
        (KeyCode::KeyO, RETRO_DEVICE_ID_JOYPAD_A),
        (KeyCode::KeyX, RETRO_DEVICE_ID_JOYPAD_B),
        (KeyCode::Enter, RETRO_DEVICE_ID_JOYPAD_START),
        (KeyCode::Backspace, RETRO_DEVICE_ID_JOYPAD_SELECT),
    ] {
        assert_eq!(Emulator::joypad_button(key), Some(id), "{key:?}");
    }
    assert_eq!(Emulator::joypad_button(KeyCode::Space), None);
}

#[test]
fn mouse_motion_position_and_buttons_are_forwarded() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let keys = ButtonInput::<KeyCode>::default();
    let mut buttons = ButtonInput::<MouseButton>::default();
    buttons.press(MouseButton::Right);
    let motion = AccumulatedMouseMotion {
        delta: Vec2::new(3.0, -2.0),
    };

    emu.feed_inputs(&keys, &[], &buttons, &motion, Some(Vec2::new(0.25, 0.75)));

    let state = core.lock();
    assert_eq!(state.motion, [(3.0, -2.0)]);
    assert_eq!(state.pointer, [(0.25, 0.75)]);
    assert_eq!(state.buttons, [(false, true, false)]);
}

#[test]
fn a_still_mouse_sends_no_motion() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);

    emu.feed_inputs(&default(), &[], &default(), &default(), None);

    let state = core.lock();
    assert!(state.motion.is_empty());
    assert!(state.pointer.is_empty());
    assert_eq!(state.buttons, [(false, false, false)]);
}

/// A click injected with `set_mouse_buttons` is held for one frame only.
#[test]
fn an_injected_click_lasts_one_frame() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.set_mouse_buttons(1);

    emu.feed_inputs(&default(), &[], &default(), &default(), None);
    emu.feed_inputs(&default(), &[], &default(), &default(), None);

    assert_eq!(
        core.lock().buttons,
        [(true, false, false), (false, false, false)]
    );
}

#[test]
fn disk_and_reset_requests_go_to_the_core() {
    let core = FakeBackend::default();
    core.lock().disks = 3;
    let mut emu = emulator(&core);

    assert_eq!(emu.get_number_of_disks(), 3);
    emu.set_disk(2);
    emu.reset();

    assert_eq!(core.lock().disk, 2);
    assert_eq!(core.lock().resets, 1);
}

#[test]
fn focus_is_passed_on_when_there_is_a_core() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.focus(ViewFocus::Invisible);
    assert_eq!(core.lock().focus, [ViewFocus::Invisible]);

    Emulator::default().focus(ViewFocus::Focus);
}

#[test]
fn info_names_the_release_its_year_and_its_system() {
    let mut emu = Emulator::default();
    emu.work_file.set_meta("system", "C64");
    emu.emu_file.game_info = GameInfo {
        title: "Deus Ex Machina",
        group: "Crest",
        date: CompactDate::new(2000, 10, 1).unwrap(),
        category: "demo",
        ..Default::default()
    };
    assert_eq!(
        emu.get_info(),
        "\"Deus Ex Machina\"\nCrest (2000)\nC64 demo"
    );

    emu.favorite = true;
    let [info, heart] = emu.info_hud(Duration::ZERO, Duration::ZERO);
    assert_eq!(info.text, emu.get_info());
    assert_eq!(heart.location, HudLocation::Favorite);
    assert_eq!(heart.text, "\u{f02d1}");
}

#[test]
fn info_leaves_out_what_is_not_known() {
    let mut emu = Emulator::default();
    emu.emu_file.game_info.title = "Untitled";
    assert_eq!(emu.get_info(), "\"Untitled\"\n\n???");
}

#[test]
fn a_core_that_describes_itself_replaces_the_system_line() {
    let core = FakeBackend::default();
    core.lock().info = Some("4 channel MOD".into());
    let mut emu = emulator(&core);
    emu.work_file.set_meta("system", "Amiga");
    emu.emu_file.game_info.category = "music";

    assert!(emu.get_info().ends_with("\n4 channel MOD"));
}

#[test]
fn save_png_writes_the_cores_current_frame() {
    let core = FakeBackend::default();
    core.lock().frame = VideoFrame {
        width: 2,
        height: 1,
        pixels: Arc::new(vec![rgba(255, 0, 0), rgba(0, 0, 255)]),
        gpu: None,
    };
    let mut emu = emulator(&core);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shot.png");

    emu.save_png(&path).unwrap();

    let png = image::open(&path).unwrap().to_rgba8();
    assert_eq!(png.dimensions(), (2, 1));
    assert_eq!(png.get_pixel(0, 0).0, [255, 0, 0, 255]);
    assert_eq!(png.get_pixel(1, 0).0, [0, 0, 255, 255]);
}

#[test]
fn save_png_without_a_core_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shot.png");

    Emulator::default().save_png(&path).unwrap();

    assert!(!path.exists());
}

#[test]
fn update_reports_whether_audio_arrived() {
    assert!(!Emulator::default().update());

    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    assert!(!emu.update());
    assert!(!emu.audio_seen, "an empty batch is not audio");

    core.lock().audio = vec![0.1, 0.2, 0.3, 0.4];
    assert!(emu.update());
    assert!(emu.audio_seen);

    // Latched: a silent frame later does not make it a core without audio.
    core.lock().audio.clear();
    assert!(!emu.update());
    assert!(emu.audio_seen);
}

#[test]
fn skip_starts_the_core_skipping() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);

    emu.skip(500);

    assert_eq!(core.lock().skipped, 500);
    assert!(emu.skipping);
    assert!(!emu.paused);
}

/// A still image has nothing to skip through, so it stops on the result.
#[test]
fn skipping_an_image_pauses_it() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.is_image = true;

    emu.skip(1);

    assert!(emu.paused);
}

#[test]
fn skip_finished_fires_once_when_the_core_stops_skipping() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    assert!(!emu.skip_finished(), "nothing was skipped");

    emu.skip(500);
    core.lock().state = STATE_SKIPPING;
    assert!(!emu.skip_finished());

    core.lock().state = 0;
    assert!(emu.skip_finished());
    assert!(!emu.skip_finished());
}

#[test]
fn a_skip_without_a_core_still_takes_the_indicator_down() {
    let mut emu = Emulator::default();

    emu.skip(500);

    assert!(!emu.skipping);
    assert!(emu.skip_finished());
}

#[test]
fn reset_idle_restarts_the_idle_timer() {
    let mut emu = Emulator {
        idle_time: 30.0,
        ..Default::default()
    };

    emu.reset_idle(&time_after(5000));

    assert_eq!(emu.idle_time, 0.0);
    assert_eq!(emu.last_active_time, 5.0);
}

#[test]
fn display_fps_is_measured_then_smoothed() {
    let mut emu = Emulator::default();

    // Too slow to be a display refresh: a hitch, not a measurement.
    assert!(emu.run(&time_after(1000)));
    assert_eq!(emu.display_fps, 0.0);

    emu.run(&time_after(20));
    assert!((emu.display_fps - 50.0).abs() < 1e-6);

    emu.run(&time_after(10));
    assert!((emu.display_fps - 52.5).abs() < 1e-6);
}

#[test]
fn idle_time_counts_while_the_core_is_idle() {
    let core = FakeBackend::default();
    core.lock().idle = true;
    let mut emu = emulator(&core);
    let mut time = Time::default();

    time.advance_by(Duration::from_secs(3));
    emu.run(&time);
    assert_eq!(emu.idle_time, 3.0);

    core.lock().idle = false;
    time.advance_by(Duration::from_secs(1));
    emu.run(&time);
    assert_eq!(emu.idle_time, 0.0);
}

#[test]
fn a_paused_core_stands_still_without_going_idle() {
    let core = FakeBackend::default();
    core.lock().idle = true;
    let mut emu = emulator(&core);
    emu.paused = true;

    assert!(emu.run(&time_after(3000)));

    assert_eq!(core.lock().runs, 0);
    assert_eq!(emu.idle_time, 0.0);
    // Paused time counts towards neither the idle timeout nor `max_time`.
    assert_eq!(emu.start_time, 3.0);
    assert_eq!(emu.next_frame, 3.0);
}

/// Still images are paused by default and rely on both timers to advance.
#[test]
fn a_paused_image_still_times_out() {
    let core = FakeBackend::default();
    core.lock().idle = true;
    let mut emu = emulator(&core);
    emu.paused = true;
    emu.is_image = true;

    emu.run(&time_after(3000));

    assert_eq!(emu.idle_time, 3.0);
    assert_eq!(emu.start_time, 0.0);
}

#[test]
fn speed_test_steps_once_per_update_whatever_the_clock_says() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.speed_test = true;
    emu.paused = true;

    emu.run(&Time::default());
    emu.run(&Time::default());
    emu.run(&time_after(1000));

    assert_eq!(core.lock().runs, 3);
}

/// 50 fps core, 90 ms behind: the frames due at 0, 20, 40, 60 and 80 ms.
#[test]
fn the_core_catches_up_with_the_clock() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let mut time = Time::default();

    time.advance_by(Duration::from_millis(90));
    emu.run(&time);
    assert_eq!(core.lock().runs, 5);

    time.advance_by(Duration::from_millis(5));
    emu.run(&time);
    assert_eq!(core.lock().runs, 5, "the next frame is not due yet");
}

#[test]
fn a_core_reporting_no_fps_is_paced_at_60() {
    let core = FakeBackend::default();
    core.lock().fps = 0.0;
    let mut emu = emulator(&core);

    emu.run(&time_after(40));

    assert_eq!(core.lock().runs, 3);
}

/// One display frame at 60 Hz. The core has a new picture when `fresh`.
fn converted_tick(core: &FakeBackend, emu: &mut Emulator, time: &mut Time, fresh: bool) {
    tick_at(core, emu, time, fresh, 16667);
}

fn tick_at(core: &FakeBackend, emu: &mut Emulator, time: &mut Time, fresh: bool, micros: u64) {
    if fresh {
        core.lock().frame = VideoFrame {
            width: 1,
            height: 1,
            pixels: Arc::new(vec![0]),
            gpu: None,
        };
    }
    time.advance_by(Duration::from_micros(micros));
    emu.run(time);
}

#[test]
fn a_conversion_runs_five_source_frames_in_six_displays() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.frame_convert = FrameConvert::Always;
    let mut time = Time::default();
    for _ in 0..30 {
        converted_tick(&core, &mut emu, &mut time, true);
    }

    let runs = core.lock().runs;
    let mut phases = Vec::new();
    for _ in 0..60 {
        converted_tick(&core, &mut emu, &mut time, true);
        phases.push(frameconv::sixths(emu.conversion_pair().unwrap().2));
    }

    assert_eq!(core.lock().runs, runs + 50);
    assert!(
        phases.windows(2).all(|p| (p[0] + 5) % 6 == p[1]),
        "{phases:?}"
    );
}

#[test]
fn a_conversion_repeats_its_frame_while_the_core_has_none() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.frame_convert = FrameConvert::Always;
    emu.latency.video_delay = 0;
    let mut time = Time::default();
    for _ in 0..4 {
        converted_tick(&core, &mut emu, &mut time, true);
    }
    let (_, _, phase) = emu.conversion_pair().unwrap();
    converted_tick(&core, &mut emu, &mut time, false);
    let held = emu.conversion_pair().map(|(_, _, n)| n);
    assert_eq!(held, Some(phase));
}

#[test]
fn a_conversion_runs_fifty_source_frames_in_144_displays() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.frame_convert = FrameConvert::Matching;
    let mut time = Time::default();
    for _ in 0..100 {
        tick_at(&core, &mut emu, &mut time, true, 6944);
    }
    assert!(emu.converting());

    let runs = core.lock().runs;
    for _ in 0..144 {
        tick_at(&core, &mut emu, &mut time, true, 6944);
    }
    assert_eq!(core.lock().runs, runs + 50);
}

#[test]
fn a_conversion_waits_for_the_display_rate_to_settle() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.frame_convert = FrameConvert::Matching;
    let mut time = Time::default();
    tick_at(&core, &mut emu, &mut time, true, 19608);
    for _ in 0..300 {
        converted_tick(&core, &mut emu, &mut time, true);
    }
    let (_, _, t) = emu.conversion_pair().unwrap();
    assert!((t * 6.0 - (t * 6.0).round()).abs() < 1e-4, "{t}");
}

#[test]
fn a_conversion_starts_only_on_a_display_faster_than_the_core() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.frame_convert = FrameConvert::Matching;
    let mut time = Time::default();
    for _ in 0..60 {
        converted_tick(&core, &mut emu, &mut time, true);
    }
    assert!(!emu.converting());
    converted_tick(&core, &mut emu, &mut time, true);
    assert!(emu.converting());

    let core = FakeBackend::default();
    core.lock().fps = 60.0;
    let mut emu = emulator(&core);
    emu.frame_convert = FrameConvert::Matching;
    for _ in 0..30 {
        converted_tick(&core, &mut emu, &mut time, true);
    }
    assert!(!emu.converting());
}

#[test]
fn a_display_at_the_cores_rate_is_followed_frame_for_frame() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let mut time = Time::default();

    for _ in 0..7 {
        time.advance_by(Duration::from_millis(20));
        emu.run(&time);
    }
    assert!(!emu.match_fps);
    time.advance_by(Duration::from_millis(20));
    emu.run(&time);
    assert!(emu.match_fps);

    // One step per update from here on, however late the update is.
    let runs = core.lock().runs;
    time.advance_by(Duration::from_millis(200));
    emu.run(&time);
    assert_eq!(core.lock().runs, runs + 1);
}

#[test]
fn a_dry_audio_buffer_steps_an_extra_frame() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.audio_seen = true;
    emu.latency.audio_buf_min = emu.sink.occupied_len() + 1;

    emu.run(&Time::default());

    assert_eq!(core.lock().runs, 2);
}

#[test]
fn a_silent_core_is_not_stepped_twice() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);

    emu.run(&Time::default());

    assert_eq!(core.lock().runs, 1);
}

#[test]
fn a_full_audio_buffer_drops_the_frame() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let max = emu.latency.audio_buf_max;
    let (mut producer, _consumer) = ringbuf::HeapRb::<f32>::new(max * 2).split();
    producer.push_iter(std::iter::repeat_n(0.0, max + 1));
    emu.sink.set_producer(producer);

    assert!(emu.run(&Time::default()));

    assert_eq!(core.lock().runs, 0);
    assert_eq!(emu.next_frame, 1.0 / 50.0);
}

#[test]
fn a_skip_ends_when_audio_comes_back() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.audio_seen = true;
    emu.skip(500);

    emu.run(&Time::default());
    assert!(emu.skipping, "no audio yet, so the skip is still running");
    assert_eq!(core.lock().runs, 1, "no catch-up frame during a skip");

    core.lock().audio = vec![0.0; 64];
    emu.run(&Time::default());
    assert!(!emu.skipping);
    assert_eq!(
        emu.audio_fill, 0.0,
        "the drained fill is not carried past the skip"
    );
}

#[test]
fn the_key_map_covers_letters_digits_and_cursor_keys() {
    let map = Emulator::build_keycode_map();
    assert_eq!(map[&KeyCode::KeyZ], libretro::RETROK_z);
    assert_eq!(map[&KeyCode::Digit7], libretro::RETROK_7);
    assert_eq!(map[&KeyCode::ArrowLeft], libretro::RETROK_LEFT);
    assert_eq!(map[&KeyCode::NumpadEnter], libretro::RETROK_KP_ENTER);
    assert_eq!(map[&KeyCode::F12], libretro::RETROK_F12);
}

#[test]
fn override_key_names_resolve_like_remote_scripts() {
    let resolve = Emulator::resolve_key_name;
    assert_eq!(resolve("Enter"), Some(libretro::RETROK_RETURN));
    assert_eq!(resolve("KeyA"), Some(libretro::RETROK_a));
    assert_eq!(resolve("1"), Some(libretro::RETROK_1));
    assert_eq!(resolve("b"), Some(libretro::RETROK_b));
    assert_eq!(resolve("NoSuchKey"), None);
}

#[test]
fn cover_art_crops_the_middle_square_at_full_height() {
    let mut shot = image::RgbaImage::from_pixel(400, 200, image::Rgba([0, 0, 255, 255]));
    for y in 0..200 {
        for x in 100..300 {
            shot.put_pixel(x, y, image::Rgba([255, 0, 0, 255]));
        }
    }
    let png = cover_art(&shot).unwrap();
    let cover = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .unwrap()
        .into_rgb8();
    assert_eq!(cover.dimensions(), (200, 200));
    assert!(cover.get_pixel(100, 100)[0] > 200);
    assert!(cover.get_pixel(5, 100)[2] < 100);
}

#[test]
fn a_conversion_holds_its_source_frame_while_the_queue_is_short() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.frame_convert = FrameConvert::Always;
    emu.latency.video_delay = 6;
    let mut time = Time::default();
    for _ in 0..30 {
        converted_tick(&core, &mut emu, &mut time, true);
    }
    let front = |emu: &Emulator| Arc::as_ptr(&emu.conversion_pair().unwrap().0.pixels);
    let mut fronts = vec![front(&emu)];
    for _ in 0..30 {
        converted_tick(&core, &mut emu, &mut time, false);
        fronts.push(front(&emu));
    }
    fronts.dedup();
    // Eight frames queued, and a move needs seven: two moves, where running
    // the queue down to two frames would have made six.
    assert_eq!(fronts.len(), 3, "{} source frames shown", fronts.len());
}

#[test]
fn typed_characters_reach_a_c64_with_the_shift_they_need() {
    use libretro::*;
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    emu.work_file.set_meta("system", "C64");
    let mut input = ButtonInput::<KeyCode>::default();
    input.press(KeyCode::ShiftLeft);
    emu.feed_inputs(&input, &[], &default(), &default(), None);
    input.clear();

    // Shift+2 types '@' here, which a C64 has unshifted.
    input.press(KeyCode::Digit2);
    emu.feed_inputs(
        &input,
        &[(KeyCode::Digit2, '@')],
        &default(),
        &default(),
        None,
    );
    assert_eq!(
        core.lock().events,
        [
            (0, InputEvent::KeyState(RETROK_LSHIFT, false)),
            (1, InputEvent::KeyState(RETROK_LEFTBRACKET, true)),
        ]
    );

    input.clear();
    input.release(KeyCode::Digit2);
    core.lock().events.clear();
    emu.feed_inputs(&input, &[], &default(), &default(), None);
    assert_eq!(
        core.lock().events,
        [
            (0, InputEvent::KeyState(RETROK_LEFTBRACKET, false)),
            (1, InputEvent::KeyState(RETROK_LSHIFT, true)),
        ]
    );
}

#[test]
fn a_display_at_twice_the_cores_rate_steps_every_other_frame() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let mut time = Time::default();

    for _ in 0..8 {
        time.advance_by(Duration::from_millis(10));
        emu.run(&time);
    }
    assert!(emu.match_fps);

    let mut stepped = vec![];
    for _ in 0..6 {
        let runs = core.lock().runs;
        time.advance_by(Duration::from_millis(10));
        emu.run(&time);
        assert_eq!(core.lock().runs - runs, emu.stepped as u32);
        stepped.push(emu.stepped);
    }
    assert!(stepped.windows(2).all(|w| w[0] != w[1]), "{stepped:?}");
}

#[test]
fn a_starved_step_keeps_the_cadence() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let mut time = Time::default();
    let mut tick = |emu: &mut Emulator| {
        time.advance_by(Duration::from_millis(10));
        emu.run(&time);
        emu.stepped
    };
    while !emu.match_fps {
        tick(&mut emu);
    }
    while tick(&mut emu) {}
    core.lock().starve = 1;
    let stepped: Vec<bool> = (0..6).map(|_| tick(&mut emu)).collect();
    assert_eq!(stepped, [true, false, true, false, true, false]);
}

#[test]
fn low_sound_runs_two_frames_on_a_lit_frame_and_none_on_a_black_one() {
    let core = FakeBackend::default();
    let mut emu = emulator(&core);
    let mut time = Time::default();
    while !emu.match_fps {
        time.advance_by(Duration::from_millis(10));
        emu.run(&time);
    }
    emu.audio_seen = true;
    let (producer, _consumer) = ringbuf::HeapRb::<f32>::new(1024).split();
    emu.sink.set_producer(producer);
    for _ in 0..6 {
        let runs = core.lock().runs;
        time.advance_by(Duration::from_millis(10));
        emu.run(&time);
        let ran = core.lock().runs - runs;
        assert_eq!(ran, if emu.stepped { 2 } else { 0 });
    }
}
