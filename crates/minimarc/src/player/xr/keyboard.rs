//! Android's keys, from a real keyboard or the system's own, and its gamepads.

use winit::keyboard::NativeKey;
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::activity::InputStatus;
use winit::platform::android::activity::input::{
    Axis, InputEvent, KeyAction, KeyEvent as AndroidKey, KeyMapChar, MotionEvent,
};

use super::*;
use crate::player::gamepad::Axes;

pub(super) fn event(
    input: &mut Input,
    android: &AndroidApp,
    app: &mut App,
    event: &InputEvent,
) -> InputStatus {
    match event {
        InputEvent::KeyEvent(key) => key_event(input, android, app, key),
        InputEvent::MotionEvent(motion) if motion.source().is_joystick_class() => {
            move_gamepad(app, motion);
            InputStatus::Handled
        }
        _ => InputStatus::Unhandled,
    }
}

fn move_gamepad(app: &mut App, motion: &MotionEvent) {
    let pointer = motion.pointer_at_index(0);
    let axis = |axis| pointer.axis_value(axis);
    app.gamepad.set_axes(&Axes {
        stick: (axis(Axis::X), axis(Axis::Y)),
        hat: (axis(Axis::HatX), axis(Axis::HatY)),
        triggers: (axis(Axis::Ltrigger), axis(Axis::Rtrigger)),
    });
}

fn key_event(
    input: &mut Input,
    android: &AndroidApp,
    app: &mut App,
    key: &AndroidKey,
) -> InputStatus {
    let keycode: u32 = key.key_code().into();
    let down = match key.action() {
        KeyAction::Down => true,
        KeyAction::Up => false,
        _ => return InputStatus::Unhandled,
    };
    if app.gamepad.button(keycode, down) {
        return InputStatus::Handled;
    }
    let text = android
        .device_key_character_map(key.device_id())
        .and_then(|map| map.get(key.key_code(), key.meta_state()))
        .ok()
        .and_then(|c| match c {
            KeyMapChar::Unicode(c) => Some(c),
            _ => None,
        });
    let meta = key.meta_state();
    let modifiers = egui::Modifiers {
        alt: meta.alt_on(),
        ctrl: meta.ctrl_on(),
        shift: meta.shift_on(),
        mac_cmd: false,
        command: meta.ctrl_on(),
    };
    let repeat = key.repeat_count() > 0;
    if press(input, app, keycode, text, modifiers, down, repeat) {
        InputStatus::Handled
    } else {
        InputStatus::Unhandled
    }
}

/// Press what was typed on the system's keyboard since the last call.
pub(super) fn typed(input: &mut Input, app: &mut App) {
    for typed in std::mem::take(&mut *TYPED.lock().unwrap()) {
        let (keycode, text) = match typed {
            Typed::Key(keycode) => (keycode, None),
            Typed::Char(c) => (char_keycode(c), Some(c)),
        };
        let modifiers = egui::Modifiers {
            shift: text.is_some_and(char::is_uppercase),
            ..Default::default()
        };
        for down in [true, false] {
            press(input, app, keycode, text, modifiers, down, false);
        }
    }
}

/// Whether the key was of any use.
fn press(
    input: &mut Input,
    app: &mut App,
    keycode: u32,
    text: Option<char>,
    modifiers: egui::Modifiers,
    down: bool,
    repeat: bool,
) -> bool {
    if let Some(m) = media::from_keycode(keycode as i32) {
        if down && !repeat {
            app.media(m);
        }
        return true;
    }
    const BACK: u32 = 4;
    let code = key_code(keycode);
    let text = text.filter(|c| !c.is_control());
    if code.is_none() && text.is_none() && keycode != BACK {
        return false;
    }
    let logical = match text {
        _ if keycode == BACK => Key::Named(NamedKey::BrowserBack),
        Some(c) => Key::Character(c.to_string().into()),
        None => Key::Unidentified(NativeKey::Unidentified),
    };
    input.press(app, code, &logical, text, modifiers, down, repeat)
}

/// From the system's keyboard.
enum Typed {
    Char(char),
    /// An Android keycode.
    Key(u32),
}

static TYPED: std::sync::Mutex<Vec<Typed>> = std::sync::Mutex::new(Vec::new());

/// `KeyboardView.nativeChar(int)`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_demarc_c64_KeyboardView_nativeChar(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    c: i32,
) {
    if let Some(c) = char::from_u32(c as u32) {
        TYPED.lock().unwrap().push(Typed::Char(c));
    }
}

/// `KeyboardView.nativeKey(int)`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_demarc_c64_KeyboardView_nativeKey(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    keycode: i32,
) {
    TYPED.lock().unwrap().push(Typed::Key(keycode as u32));
}

/// The Android keycode `c` is typed with, 0 for none.
fn char_keycode(c: char) -> u32 {
    match c.to_ascii_lowercase() {
        c @ '0'..='9' => c as u32 - '0' as u32 + 7,
        c @ 'a'..='z' => c as u32 - 'a' as u32 + 29,
        ',' => 55,
        '.' => 56,
        ' ' => 62,
        '\n' => 66,
        '-' => 69,
        '=' => 70,
        ';' => 74,
        '\'' => 75,
        '/' => 76,
        _ => 0,
    }
}

/// `MiniActivity.showKeyboard`. What is typed ends up in `TYPED`.
pub(super) fn show(app: &AndroidApp, show: bool) {
    let result = (|| -> jni::errors::Result<()> {
        // SAFETY: both pointers stay valid for as long as the activity.
        let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
        let mut env = vm.attach_current_thread()?;
        let call = env.call_method(&activity, "showKeyboard", "(Z)V", &[show.into()]);
        if call.is_err() {
            let _ = env.exception_clear();
        }
        call.map(|_| ())
    })();
    if let Err(e) = result {
        tracing::warn!("Keyboard: {e}");
    }
}

/// The key an Android keycode is.
fn key_code(keycode: u32) -> Option<KeyCode> {
    use KeyCode::*;
    const DIGITS: [KeyCode; 10] = [
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ];
    const LETTERS: [KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    const FUNCTIONS: [KeyCode; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    Some(match keycode {
        7..=16 => DIGITS[keycode as usize - 7],
        19 => ArrowUp,
        20 => ArrowDown,
        21 => ArrowLeft,
        22 => ArrowRight,
        29..=54 => LETTERS[keycode as usize - 29],
        55 => Comma,
        56 => Period,
        57 => AltLeft,
        58 => AltRight,
        59 => ShiftLeft,
        60 => ShiftRight,
        61 => Tab,
        62 => Space,
        66 => Enter,
        67 => Backspace,
        68 => Backquote,
        69 => Minus,
        70 => Equal,
        71 => BracketLeft,
        72 => BracketRight,
        73 => Backslash,
        74 => Semicolon,
        75 => Quote,
        76 => Slash,
        92 => PageUp,
        93 => PageDown,
        111 => Escape,
        112 => Delete,
        113 => ControlLeft,
        114 => ControlRight,
        115 => CapsLock,
        122 => Home,
        123 => End,
        124 => Insert,
        131..=142 => FUNCTIONS[keycode as usize - 131],
        160 => NumpadEnter,
        _ => return None,
    })
}
