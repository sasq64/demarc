use std::path::Path;
use std::time::Duration;

use database::emu_file::EmuFile;
use mini_player::load::Picture;
use mini_player::platform::Platform;
use mini_player::ui::Button;
use retro_core::backend::Backend;
use retro_core::libretro;

use super::*;

fn root(rel: &str) -> PathBuf {
    Path::new(env!("DEMARC_ROOT")).join(rel)
}

fn wait_for(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while !done(app) {
        app.player.poll_loader();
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
    let mut app = App::new(vec![root("testdata/demos.txt")], None);
    wait_for(&mut app, "the database", |app| app.player.ui.is_open());

    for (demo, frames) in [("quantum.prg", 60), ("Skaaneland.zip", 80)] {
        app.player.loader.load_demo(EmuFile {
            path: database::emu_file::FileSource::Path(root("testdata/c64").join(demo)),
            ..Default::default()
        });
        app.player.core_frames = u64::MAX;
        wait_for(&mut app, demo, |app| app.player.core_frames == 0);
        let core = app.player.core.as_mut().unwrap();
        let start = Instant::now();
        while core.frames_stepped() < frames {
            assert!(start.elapsed() < Duration::from_secs(20), "{demo} stalled");
            core.run();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(core.get_frame_size().0 > 0, "{demo} drew nothing");
    }
}

fn app_with_picker() -> App {
    let mut app = App::new(vec![root("testdata/demos.txt")], None);
    let files: &'static [EmuFile] = Box::leak(Box::new([EmuFile::default()]));
    app.player.ui.set_db(vec![("CSDb".into(), files)]).unwrap();
    app
}

fn show_picture(app: &mut App) {
    app.player.picture = Some(Picture {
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
        app.touch.touch(&mut app.player, touch);
        app.sync();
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
    assert!(!app.player.ui.is_open());
    assert!(!app.player.ui.keys_open);
    drag(&mut app, LEFT, RIGHT);
    assert!(app.player.ui.is_open());
    assert!(app.player.picture.is_some());
}

#[test]
fn there_is_no_page_to_drag_to_without_a_demo() {
    let mut app = app_with_picker();
    drag(&mut app, RIGHT, LEFT);
    assert!(app.player.ui.is_open());
    assert_eq!(app.player.ui.scroll_pos(), 0.0);
}

#[test]
fn only_a_tap_opens_the_key_bar() {
    let mut app = app_with_picker();
    app.player.ui.close();
    for platform in [Platform::C64, Platform::Amiga] {
        app.player.ui.platform = platform;
        for to in [(50.0, 310.0 + SWIPE_DIST), (50.0, 250.0)] {
            drag(&mut app, LEFT, to);
            assert!(!app.player.ui.keys_open && !app.player.ui.is_open());
            assert!(app.player.input.key_queue.is_empty());
        }
        drag(&mut app, LEFT, LEFT);
        assert!(app.player.ui.keys_open);
        app.player.ui.keys_open = false;
    }
}

#[test]
fn the_input_lock_keeps_the_key_bar_open() {
    let mut app = app_with_picker();
    app.player.ui.close();
    app.player.ui.keys_open = true;
    app.player.bar_button(Button::InputLock);
    for (platform, key) in [
        (Platform::C64, libretro::RETROK_SPACE),
        (Platform::Dos, libretro::RETROK_RETURN),
        (Platform::Spectrum, libretro::RETROK_SPACE),
    ] {
        app.player.ui.platform = platform;
        drag(&mut app, LEFT, LEFT);
        let keys: Vec<_> = app.player.input.key_queue.drain(..).map(|k| (k.0, k.1)).collect();
        assert_eq!(keys, [(key, true), (key, false)]);
        assert!(app.player.ui.keys_open);
    }
    app.player.ui.platform = Platform::Amiga;
    drag(&mut app, LEFT, LEFT);
    assert!(app.player.input.click.is_some() && app.player.input.key_queue.is_empty());
    app.player.end_click();
    assert!(app.player.input.click.is_some());
    app.player.core_frames += MIN_KEY_FRAMES;
    app.player.end_click();
    assert!(app.player.input.click.is_none());
    assert!(app.player.ui.keys_open);
}

#[test]
fn touch_input_gives_swipes_to_the_core() {
    let mut app = app_with_picker();
    app.player.ui.close();
    app.player.bar_button(Button::InputLock);
    assert!(app.player.ui.touch_input);
    drag(&mut app, LEFT, RIGHT);
    assert!(!app.player.ui.is_open());
    let keys: Vec<_> = app.player.input.key_queue.iter().map(|k| (k.0, k.1)).collect();
    let right = libretro::RETROK_RIGHT;
    assert_eq!(keys, [(right, true), (right, false)]);
    drag(&mut app, (50.0, 400.0), (50.0, 200.0));
    assert!(!app.player.ui.soft_keyboard);
}

#[test]
fn a_swipe_up_shows_the_soft_keyboard_and_one_down_hides_it() {
    let mut app = app_with_picker();
    app.player.ui.close();
    let (low, high) = ((50.0, 400.0), (60.0, 200.0));
    drag(&mut app, low, (50.0, 400.0 - SWIPE_DIST / 2.0));
    assert!(!app.player.ui.soft_keyboard);
    drag(&mut app, low, high);
    assert!(app.player.ui.soft_keyboard && !app.player.ui.keys_open);
    drag(&mut app, high, low);
    assert!(!app.player.ui.soft_keyboard);
}

#[test]
fn a_second_finger_cancels_a_swipe_up() {
    let mut app = app_with_picker();
    app.player.ui.close();
    finger(&mut app, 0, TouchPhase::Started, 50.0, 400.0);
    finger(&mut app, 0, TouchPhase::Moved, 50.0, 300.0);
    finger(&mut app, 1, TouchPhase::Started, 400.0, 300.0);
    finger(&mut app, 0, TouchPhase::Ended, 50.0, 200.0);
    assert!(!app.player.ui.soft_keyboard);
}

#[test]
fn a_cancelled_pan_still_snaps() {
    let mut app = app_with_picker();
    app.player.ui.close();
    finger(&mut app, 0, TouchPhase::Started, 50.0, 300.0);
    finger(&mut app, 0, TouchPhase::Moved, 100.0, 300.0);
    finger(&mut app, 0, TouchPhase::Moved, 300.0, 300.0);
    assert!(matches!(app.touch.gesture, Gesture::Pan { .. }));
    // Another finger does not take over.
    finger(&mut app, 1, TouchPhase::Started, 400.0, 300.0);
    assert!(matches!(app.touch.gesture, Gesture::Pan { .. }));
    assert!(app.touch.pinch.is_none());
    app.touch.cancel(&mut app.player);
    assert!(matches!(app.touch.gesture, Gesture::None));
    assert!(app.player.ui.scrolling());
}

#[test]
fn a_finger_stays_with_the_page_it_came_down_on() {
    let mut app = app_with_picker();
    assert!(finger(&mut app, 0, TouchPhase::Started, 50.0, 300.0));
    app.player.ui.close();
    assert!(finger(&mut app, 0, TouchPhase::Ended, 50.0, 300.0));
    assert!(!app.player.ui.keys_open);
    assert!(!finger(&mut app, 0, TouchPhase::Started, 50.0, 300.0));
    app.player.ui.open();
    assert!(!finger(&mut app, 0, TouchPhase::Ended, 50.0, 300.0));
}

#[test]
fn the_picker_waits_for_a_picked_release() {
    let mut app = app_with_picker();
    app.player.picked = true;
    app.reveal();
    assert!(app.player.ui.is_open());
    app.player.loader.load_demo(EmuFile {
        path: database::emu_file::FileSource::Path(root("testdata/c64/quantum.prg")),
        ..Default::default()
    });
    retro_core::set_system_dir(root("system"));
    wait_for(&mut app, "the demo", |app| app.player.core.is_some());
    assert!(app.player.reveal && !app.player.picked);
    // No frame on screen yet.
    app.reveal();
    assert!(app.player.ui.is_open());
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
    app.player.ui.close();
    mouse_to(&mut app, LEFT);
    mouse_button(&mut app, ElementState::Pressed);
    mouse_button(&mut app, ElementState::Released);
    assert!(app.player.ui.keys_open);
    // Moving without the button does nothing.
    mouse_to(&mut app, RIGHT);
    assert!(!app.player.ui.is_open() && matches!(app.touch.gesture, Gesture::None));

    mouse_to(&mut app, LEFT);
    mouse_button(&mut app, ElementState::Pressed);
    for x in [100.0, 300.0, 600.0] {
        mouse_to(&mut app, (x, 300.0));
    }
    assert!(matches!(app.touch.gesture, Gesture::Pan { .. }));
    mouse_button(&mut app, ElementState::Released);
    assert!(app.player.ui.is_open());

    // On the picker it is egui's.
    mouse_button(&mut app, ElementState::Pressed);
    assert!(!app.mouse_touch && app.touch.touches.is_empty());
}

#[test]
fn a_failed_load_shows_its_error_on_the_emulators_page() {
    let mut app = App::new(vec![root("testdata/demos.txt")], None);
    wait_for(&mut app, "the database", |app| app.player.ui.is_open());
    show_picture(&mut app);
    let missing = EmuFile {
        path: database::emu_file::FileSource::Path(root("testdata/no-such-file.prg")),
        ..Default::default()
    };
    app.player.picked = true;
    app.player.load(missing.clone());
    wait_for(&mut app, "the failure", |app| app.player.ui.load_failed);
    assert!(!app.player.ui.is_open());
    assert!(app.player.picture.is_none() && app.player.has_page());

    // A skip that fails leaves the picker up.
    app.player.ui.open();
    app.player.load(missing);
    assert!(!app.player.ui.load_failed);
    wait_for(&mut app, "the failure", |app| app.player.ui.load_failed);
    assert!(app.player.ui.is_open());

    app.player.stop();
    assert!(!app.player.has_page());
}

#[test]
fn a_message_on_the_emulators_page_gets_the_touches() {
    let mut app = app_with_picker();
    app.player.ui.close();
    assert!(!finger(&mut app, 0, TouchPhase::Started, 10.0, 10.0));
    finger(&mut app, 0, TouchPhase::Ended, 10.0, 10.0);
    app.player.ui.message("hello");
    assert!(finger(&mut app, 1, TouchPhase::Started, 10.0, 10.0));
}

#[test]
fn an_atari_xl_gets_the_right_hand_modifiers() {
    let mut app = app_with_picker();
    app.player.ui.close();
    app.player.ui.platform = Platform::AtariXl;
    app.key(KeyCode::KeyA, Some('!'), true);
    app.key(KeyCode::KeyA, None, false);
    let keys: Vec<_> = app.player.input.key_queue.drain(..).map(|k| (k.0, k.1)).collect();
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
