use super::*;
use database::emu_file::EmuFile;
use std::path::Path;

fn root(rel: &str) -> PathBuf {
    Path::new(env!("DEMARC_ROOT")).join(rel)
}

/// Step the app's loader until `done`, as the event loop would.
fn wait_for(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while !done(app) {
        app.poll_loader();
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{what} never happened"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn picking_an_entry_starts_it_and_a_second_pick_replaces_it() {
    retro_core::set_system_dir(root("system"));
    let mut app = App::new(vec![root("testdata/demos.txt")]);
    wait_for(&mut app, "the database", |app| app.ui.is_open());

    for (demo, frames) in [("quantum.prg", 60), ("Skaaneland.zip", 80)] {
        app.loader.load_demo(EmuFile {
            path: database::emu_file::FileSource::Path(root("testdata/c64").join(demo)),
            ..Default::default()
        });
        app.core_frames = u64::MAX;
        wait_for(&mut app, demo, |app| app.core_frames == 0);
        let core = app.core.as_mut().unwrap();
        let start = Instant::now();
        while core.frames_stepped() < frames {
            assert!(start.elapsed() < Duration::from_secs(20), "{demo} stalled");
            core.run();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(core.get_frame_size().0 > 0, "{demo} drew nothing");
    }
}

#[test]
fn the_picker_draws_and_enters_a_list() {
    let mut ui = Ui::new();
    let files: &'static [EmuFile] = Box::leak(Box::new([EmuFile::default()]));
    ui.set_db(vec![("CSDb".into(), files)]).unwrap();
    let ctx = ui.ctx.clone();
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |egui_ui| {
            assert!(ui.draw(egui_ui.ctx()).is_none());
        });
        output.textures_delta.clear();
    }
    assert!(ui.is_open());
}

#[test]
fn the_key_bar_finds_the_button_under_a_finger() {
    let mut ui = Ui::new();
    ui.keys_open = true;
    let ctx = ui.ctx.clone();
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |egui_ui| {
            ui.draw(egui_ui.ctx());
        });
        output.textures_delta.clear();
    }
    let screen = ctx.content_rect();
    let scale = ctx.pixels_per_point() as f64;
    let at = |x: f32, y: f32| ui.key_at(x as f64 * scale, y as f64 * scale);
    let (w, bottom) = (screen.width() / 8.0, screen.bottom());
    assert_eq!(at(w * 0.5, bottom - 90.0), Some(Button::F1));
    assert_eq!(at(w * 7.5, bottom - 90.0), Some(Button::Csdb));
    assert_eq!(at(w * 0.5, bottom - 30.0), Some(Button::Disk));
    assert_eq!(at(w * 7.5, bottom - 30.0), Some(Button::Back));
    assert_eq!(at(w * 0.5, screen.top() + 10.0), None);
}

#[test]
fn an_amiga_key_bar_has_the_mouse_buttons() {
    let mut ui = Ui::new();
    ui.keys_open = true;
    ui.amiga = true;
    let ctx = ui.ctx.clone();
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |egui_ui| {
            ui.draw(egui_ui.ctx());
        });
        output.textures_delta.clear();
    }
    let screen = ctx.content_rect();
    let scale = ctx.pixels_per_point() as f64;
    let at = |x: f32, y: f32| ui.key_at(x as f64 * scale, y as f64 * scale);
    let (w, bottom) = (screen.width() / 8.0, screen.bottom());
    assert_eq!(at(w * 0.5, bottom - 90.0), Some(Button::MouseLeft));
    assert_eq!(at(w * 2.5, bottom - 90.0), Some(Button::Tab));
    assert_eq!(at(w * 3.5, bottom - 90.0), Some(Button::Esc));
}

#[test]
fn the_crt_shader_validates() {
    use wgpu::naga;
    let module = naga::front::wgsl::parse_str(CRT_WGSL).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn override_key_names_resolve_to_retro_keys() {
    assert_eq!(key_by_name("Enter"), Some(libretro::RETROK_RETURN));
    assert_eq!(key_by_name("NumpadEnter"), Some(libretro::RETROK_RETURN));
    assert_eq!(key_by_name("KeyA"), Some(libretro::RETROK_a));
    assert_eq!(key_by_name("1"), Some(libretro::RETROK_1));
    assert_eq!(key_by_name("b"), Some(libretro::RETROK_b));
    assert_eq!(key_by_name("NoSuchKey"), None);
    assert_eq!(retro_key(KeyCode::F7), Some(libretro::RETROK_F7));
}

fn app_with_picker() -> App {
    let mut app = App::new(vec![root("testdata/demos.txt")]);
    let files: &'static [EmuFile] = Box::leak(Box::new([EmuFile::default()]));
    app.ui.set_db(vec![("CSDb".into(), files)]).unwrap();
    app
}

fn show_picture(app: &mut App) {
    app.picture = Some(Picture {
        width: 1,
        height: 1,
        pixels: vec![0],
        cycle: None,
    });
}

/// Route a finger's event as the event loop does. Whether it was the picker's.
fn finger(app: &mut App, id: u64, phase: TouchPhase, x: f64, y: f64) -> bool {
    let touch = Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: (x, y).into(),
        force: None,
        id,
    };
    let event = WindowEvent::Touch(touch);
    let ours = app.ui_event(&event);
    if !ours {
        app.touch(touch);
    }
    ours
}

fn drag(app: &mut App, from: (f64, f64), to: (f64, f64)) {
    finger(app, 0, TouchPhase::Started, from.0, from.1);
    for i in 1..=10 {
        let at = |a: f64, b: f64| a + (b - a) * i as f64 / 10.0;
        finger(
            app,
            0,
            TouchPhase::Moved,
            at(from.0, to.0),
            at(from.1, to.1),
        );
    }
    finger(app, 0, TouchPhase::Ended, to.0, to.1);
}

const LEFT: (f64, f64) = (50.0, 300.0);
const RIGHT: (f64, f64) = (650.0, 300.0);

#[test]
fn dragging_scrolls_the_picker_out_and_in() {
    let mut app = app_with_picker();
    show_picture(&mut app);
    drag(&mut app, RIGHT, LEFT);
    assert!(!app.ui.is_open());
    assert!(!app.ui.keys_open);
    drag(&mut app, LEFT, RIGHT);
    assert!(app.ui.is_open());
    assert!(app.picture.is_some());
}

#[test]
fn there_is_no_page_to_drag_to_without_a_demo() {
    let mut app = app_with_picker();
    drag(&mut app, RIGHT, LEFT);
    assert!(app.ui.is_open());
    assert_eq!(app.ui.scroll_pos(), 0.0);
}

#[test]
fn only_a_tap_opens_the_key_bar() {
    let mut app = app_with_picker();
    app.ui.close();
    for amiga in [false, true] {
        app.ui.amiga = amiga;
        for to in [(50.0, 310.0 + SWIPE_DIST), (50.0, 250.0)] {
            drag(&mut app, LEFT, to);
            assert!(!app.ui.keys_open && !app.ui.is_open());
            assert!(app.key_queue.is_empty());
        }
        drag(&mut app, LEFT, LEFT);
        assert!(app.ui.keys_open);
        app.ui.keys_open = false;
    }
}

#[test]
fn the_input_lock_keeps_the_key_bar_open() {
    let mut app = app_with_picker();
    app.ui.close();
    app.ui.keys_open = true;
    app.bar_button(Button::InputLock);
    for (platform, key) in [
        (Platform::C64, libretro::RETROK_SPACE),
        (Platform::Dos, libretro::RETROK_RETURN),
        (Platform::Spectrum, libretro::RETROK_SPACE),
    ] {
        app.platform = platform;
        drag(&mut app, LEFT, LEFT);
        let keys: Vec<_> = app.key_queue.drain(..).map(|k| (k.0, k.1)).collect();
        assert_eq!(keys, [(key, true), (key, false)]);
        assert!(app.ui.keys_open);
    }
    app.platform = Platform::Amiga;
    app.ui.amiga = true;
    drag(&mut app, LEFT, LEFT);
    assert!(app.click.is_some() && app.key_queue.is_empty());
    app.end_click();
    assert!(app.click.is_some());
    app.core_frames += MIN_KEY_FRAMES;
    app.end_click();
    assert!(app.click.is_none());
    assert!(app.ui.keys_open);
}

#[test]
fn touch_input_gives_swipes_to_the_core() {
    let mut app = app_with_picker();
    app.ui.close();
    app.bar_button(Button::InputLock);
    assert!(app.ui.touch_input);
    drag(&mut app, LEFT, RIGHT);
    assert!(!app.ui.is_open());
    let keys: Vec<_> = app.key_queue.iter().map(|k| (k.0, k.1)).collect();
    let right = libretro::RETROK_RIGHT;
    assert_eq!(keys, [(right, true), (right, false)]);
    drag(&mut app, (50.0, 400.0), (50.0, 200.0));
    assert!(!app.ui.soft_keyboard);
}

#[test]
fn a_swipe_up_shows_the_soft_keyboard_and_one_down_hides_it() {
    let mut app = app_with_picker();
    app.ui.close();
    let (low, high) = ((50.0, 400.0), (60.0, 200.0));
    drag(&mut app, low, (50.0, 400.0 - SWIPE_DIST / 2.0));
    assert!(!app.ui.soft_keyboard);
    drag(&mut app, low, high);
    assert!(app.ui.soft_keyboard && !app.ui.keys_open);
    drag(&mut app, high, low);
    assert!(!app.ui.soft_keyboard);
}

#[test]
fn a_second_finger_cancels_a_swipe_up() {
    let mut app = app_with_picker();
    app.ui.close();
    finger(&mut app, 0, TouchPhase::Started, 50.0, 400.0);
    finger(&mut app, 0, TouchPhase::Moved, 50.0, 300.0);
    finger(&mut app, 1, TouchPhase::Started, 400.0, 300.0);
    finger(&mut app, 0, TouchPhase::Ended, 50.0, 200.0);
    assert!(!app.ui.soft_keyboard);
}

#[test]
fn a_cancelled_pan_still_snaps() {
    let mut app = app_with_picker();
    app.ui.close();
    finger(&mut app, 0, TouchPhase::Started, 50.0, 300.0);
    finger(&mut app, 0, TouchPhase::Moved, 100.0, 300.0);
    finger(&mut app, 0, TouchPhase::Moved, 300.0, 300.0);
    assert!(matches!(app.gesture, Gesture::Pan { .. }));
    // Another finger does not take over.
    finger(&mut app, 1, TouchPhase::Started, 400.0, 300.0);
    assert!(matches!(app.gesture, Gesture::Pan { .. }));
    assert!(app.pinch.is_none());
    app.cancel_touch();
    assert!(matches!(app.gesture, Gesture::None));
    assert!(app.ui.scrolling());
}

#[test]
fn a_finger_stays_with_the_page_it_came_down_on() {
    let mut app = app_with_picker();
    assert!(finger(&mut app, 0, TouchPhase::Started, 50.0, 300.0));
    app.ui.close();
    assert!(finger(&mut app, 0, TouchPhase::Ended, 50.0, 300.0));
    assert!(!app.ui.keys_open);
    assert!(!finger(&mut app, 0, TouchPhase::Started, 50.0, 300.0));
    app.ui.open();
    assert!(!finger(&mut app, 0, TouchPhase::Ended, 50.0, 300.0));
}

#[test]
fn the_picker_waits_for_a_picked_release() {
    let mut app = app_with_picker();
    app.picked = true;
    app.reveal();
    assert!(app.ui.is_open());
    app.loader.load_demo(EmuFile {
        path: database::emu_file::FileSource::Path(root("testdata/c64/quantum.prg")),
        ..Default::default()
    });
    retro_core::set_system_dir(root("system"));
    wait_for(&mut app, "the demo", |app| app.core.is_some());
    assert!(app.reveal && !app.picked);
    // No frame on screen yet.
    app.reveal();
    assert!(app.ui.is_open());
}

fn mouse(app: &mut App, event: WindowEvent) {
    if !app.mouse_event(&event) {
        app.ui_event(&event);
    }
}

fn mouse_to(app: &mut App, (x, y): (f64, f64)) {
    let device_id = DeviceId::dummy();
    let position = (x, y).into();
    mouse(
        app,
        WindowEvent::CursorMoved {
            device_id,
            position,
        },
    );
}

fn mouse_button(app: &mut App, state: ElementState) {
    let (device_id, button) = (DeviceId::dummy(), MouseButton::Left);
    mouse(
        app,
        WindowEvent::MouseInput {
            device_id,
            state,
            button,
        },
    );
}

#[test]
fn the_mouse_is_a_finger_on_the_emulator() {
    let mut app = app_with_picker();
    show_picture(&mut app);
    app.ui.close();
    mouse_to(&mut app, LEFT);
    mouse_button(&mut app, ElementState::Pressed);
    mouse_button(&mut app, ElementState::Released);
    assert!(app.ui.keys_open);
    // Moving without the button does nothing.
    mouse_to(&mut app, RIGHT);
    assert!(!app.ui.is_open() && matches!(app.gesture, Gesture::None));

    mouse_to(&mut app, LEFT);
    mouse_button(&mut app, ElementState::Pressed);
    for x in [100.0, 300.0, 600.0] {
        mouse_to(&mut app, (x, 300.0));
    }
    assert!(matches!(app.gesture, Gesture::Pan { .. }));
    mouse_button(&mut app, ElementState::Released);
    assert!(app.ui.is_open());

    // On the picker it is egui's.
    mouse_button(&mut app, ElementState::Pressed);
    assert!(!app.mouse_touch && app.touches.is_empty());
}

#[test]
fn a_frame_moved_off_the_left_edge_is_cropped() {
    let (rect, crop) = clip_rect((1000.0, 800.0), (0.0, 0.0, 1000.0, 800.0), -250.0);
    assert_eq!(rect, (0.0, 0.0, 750.0, 800.0));
    assert_eq!(crop, [0.25, 0.0, 0.75, 1.0]);
}

#[cfg(feature = "quest")]
#[test]
fn a_stretched_picture_is_cropped_or_gets_borders() {
    let win = (3072.0, 2304.0);
    let fits = (0.0, 0.0, 3072.0, 2304.0);
    assert_eq!(gfx::stretched(win, fits, 272.0, (1.0, 1.0)), fits);
    let (rect, crop) = clip_rect(win, gfx::stretched(win, fits, 272.0, (1.2, 1.36)), 0.0);
    assert_eq!(rect, fits);
    assert!((crop[2] - 1.0 / 1.2).abs() < 1e-3 && (crop[3] - 200.0 / 272.0).abs() < 1e-3);
    assert!((crop[1] - 36.0 / 272.0).abs() < 1e-3);
    let (rect, crop) = clip_rect(win, gfx::stretched(win, fits, 272.0, (0.5, 0.8)), 0.0);
    assert_eq!((rect.0, rect.2), (768.0, 1536.0));
    assert!((rect.3 / win.1 - 0.8).abs() < 1e-3);
    assert!(crop.iter().zip([0.0, 0.0, 1.0, 1.0]).all(|(a, b)| (a - b).abs() < 1e-3));
}

#[test]
fn a_zoomed_frame_stays_on_its_page() {
    let win = (1000.0, 800.0);
    let zoomed = (-500.0, 0.0, 2000.0, 800.0);
    let (rect, crop) = clip_rect(win, zoomed, 600.0);
    assert_eq!(rect, (600.0, 0.0, 400.0, 800.0));
    assert_eq!(crop, [0.25, 0.0, 0.2, 1.0]);
    let (rect, crop) = clip_rect(win, zoomed, -200.0);
    assert_eq!(rect, (0.0, 0.0, 800.0, 800.0));
    assert_eq!(crop, [0.35, 0.0, 0.4, 1.0]);
    // Nothing is left in view once the picker covers the window.
    assert_eq!(clip_rect(win, zoomed, 1000.0).0.0, 1000.0);
}

#[test]
fn a_failed_load_shows_its_error_on_the_emulators_page() {
    let mut app = App::new(vec![root("testdata/demos.txt")]);
    wait_for(&mut app, "the database", |app| app.ui.is_open());
    show_picture(&mut app);
    let missing = EmuFile {
        path: database::emu_file::FileSource::Path(root("testdata/no-such-file.prg")),
        ..Default::default()
    };
    app.picked = true;
    app.load(missing.clone());
    wait_for(&mut app, "the failure", |app| app.ui.load_failed);
    assert!(!app.ui.is_open());
    assert!(app.picture.is_none() && app.has_page());

    // A skip that fails leaves the picker up.
    app.ui.open();
    app.load(missing);
    assert!(!app.ui.load_failed);
    wait_for(&mut app, "the failure", |app| app.ui.load_failed);
    assert!(app.ui.is_open());

    app.stop();
    assert!(!app.has_page());
}

#[test]
fn a_message_on_the_emulators_page_gets_the_touches() {
    let mut app = app_with_picker();
    app.ui.close();
    assert!(!finger(&mut app, 0, TouchPhase::Started, 10.0, 10.0));
    finger(&mut app, 0, TouchPhase::Ended, 10.0, 10.0);
    app.ui.message("hello");
    assert!(finger(&mut app, 1, TouchPhase::Started, 10.0, 10.0));
}

#[test]
fn an_atari_xl_gets_the_right_hand_modifiers() {
    let mut app = app_with_picker();
    app.ui.close();
    app.platform = Platform::AtariXl;
    app.key(KeyCode::KeyA, Some('!'), true);
    app.key(KeyCode::KeyA, None, false);
    let keys: Vec<_> = app.key_queue.drain(..).map(|k| (k.0, k.1)).collect();
    assert_eq!(
        keys,
        [
            (libretro::RETROK_RSHIFT, true),
            (libretro::RETROK_1, true),
            (libretro::RETROK_1, false),
            (libretro::RETROK_RSHIFT, false),
        ]
    );
}

#[test]
fn letter_keys_and_modifiers_map_to_android_values() {
    assert_eq!(letter_keycode(&Key::Character("a".into())), Some(29));
    assert_eq!(letter_keycode(&Key::Character("w".into())), Some(51));
    assert_eq!(letter_keycode(&Key::Character("1".into())), None);
    assert_eq!(full_meta(meta_bit(KeyCode::AltLeft)), 0x12);
    assert_eq!(full_meta(meta_bit(KeyCode::ShiftRight)), 0x81);
    assert_eq!(full_meta(0), 0);
}

#[test]
fn video_delay_follows_the_output_latency() {
    let delay = |latency| delay_frames(Duration::from_millis(20), latency);
    assert_eq!(delay(Duration::ZERO), 12);
    assert_eq!(delay(SPEAKER_LATENCY), 12);
    assert_eq!(delay(SPEAKER_LATENCY + Duration::from_millis(200)), 22);
    assert_eq!(delay(Duration::from_secs(9)), 62);
}

#[test]
fn only_a_lasting_change_of_the_queue_settles() {
    let mut avg = 4.0;
    let mut waiting = settle(4, &mut avg, 0);
    assert_eq!(waiting, 4, "one late frame");
    for _ in 0..500 {
        waiting = settle(waiting, &mut avg, 2);
    }
    assert_eq!(waiting, 2);
    for _ in 0..500 {
        waiting = settle(waiting, &mut avg, 4);
    }
    assert_eq!(waiting, 4);
}

#[test]
fn a_c64_key_moves_for_what_presses_it() {
    use libretro::*;
    assert_eq!(c64_key("Q"), Some(RETROK_q));
    assert_eq!(c64_key("0"), Some(RETROK_0));
    assert_eq!(c64_key("RESTORE"), Some(RETROK_PAGEUP));
    assert_eq!(c64_key("Body"), None);
    // Typing goes to the key with that legend.
    for (c, name) in [
        ('+', "PLUS"),
        ('-', "MINUS"),
        (':', "COLON"),
        ('=', "EQUALS"),
    ] {
        let (key, shift) = release_io::c64::char_key(c).unwrap();
        assert_eq!((c64_key(name), shift), (Some(key), false));
    }
    assert_eq!(Some(unshifted(RETROK_UP)), c64_key("CRSR_UD"));
    assert_eq!(Some(unshifted(RETROK_F8)), c64_key("F7"));
}

#[test]
fn an_a1200_key_is_what_amiberry_takes() {
    use libretro::*;
    assert_eq!(a1200_key("A"), Some(RETROK_a));
    assert_eq!(a1200_key("F1"), Some(RETROK_F1));
    assert_eq!(a1200_key("F10"), Some(RETROK_F10));
    assert_eq!(a1200_key("KP_7"), Some(RETROK_KP7));
    assert_eq!(a1200_key("LAMIGA"), Some(RETROK_LSUPER));
    assert_eq!(a1200_key("LED_Power"), None);
}

#[test]
fn an_st_key_is_what_hatari_takes() {
    use libretro::*;
    assert_eq!(st_key("A"), Some(RETROK_a));
    assert_eq!(st_key("F10"), Some(RETROK_F10));
    assert_eq!(st_key("MINUS"), Some(RETROK_UNDERSCORE));
    assert_eq!(st_key("UNDO"), Some(RETROK_UNDO));
    assert_eq!(st_key("KP_LPAREN"), Some(RETROK_PAGEUP));
    assert_eq!(st_key("LED_Power"), None);
}

#[test]
fn an_atari_key_is_what_atari800_takes() {
    use libretro::*;
    assert_eq!(atari_key("Q"), Some(RETROK_q));
    assert_eq!(atari_key("DELETE"), Some(RETROK_BACKSPACE));
    assert_eq!(atari_key("BREAK"), Some(RETROK_PAUSE));
    assert_eq!(atari_key("START"), Some(RETROK_F4));
    assert_eq!(atari_key("RESET"), Some(RETROK_F5));
    assert_eq!(atari_key("LED_Power"), None);
}

#[test]
fn a_spectrum_key_is_what_fuse_takes() {
    use libretro::*;
    assert_eq!(spectrum_key("Q"), Some(RETROK_q));
    assert_eq!(spectrum_key("0"), Some(RETROK_0));
    assert_eq!(spectrum_key("CAPS_SHIFT"), Some(RETROK_LSHIFT));
    assert_eq!(spectrum_key("SYMBOL_SHIFT"), Some(RETROK_LCTRL));
}
