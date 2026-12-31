//! The keys by the names winit has for them.

use retro_core::libretro;
use winit::keyboard::KeyCode;

/// winit physical key → libretro keycode, for the keys a C64 has (or that VICE
/// maps onto one).
fn key_table() -> &'static [(KeyCode, libretro::retro_key)] {
    use KeyCode::*;
    use libretro::*;
    &[
        (Backspace, RETROK_BACKSPACE),
        (Tab, RETROK_TAB),
        (Enter, RETROK_RETURN),
        (NumpadEnter, RETROK_RETURN),
        (Escape, RETROK_ESCAPE),
        (Space, RETROK_SPACE),
        (Quote, RETROK_QUOTE),
        (Comma, RETROK_COMMA),
        (Minus, RETROK_MINUS),
        (Period, RETROK_PERIOD),
        (Slash, RETROK_SLASH),
        (Digit0, RETROK_0),
        (Digit1, RETROK_1),
        (Digit2, RETROK_2),
        (Digit3, RETROK_3),
        (Digit4, RETROK_4),
        (Digit5, RETROK_5),
        (Digit6, RETROK_6),
        (Digit7, RETROK_7),
        (Digit8, RETROK_8),
        (Digit9, RETROK_9),
        (Semicolon, RETROK_SEMICOLON),
        (Equal, RETROK_EQUALS),
        (BracketLeft, RETROK_LEFTBRACKET),
        (Backslash, RETROK_BACKSLASH),
        (BracketRight, RETROK_RIGHTBRACKET),
        (Backquote, RETROK_BACKQUOTE),
        (KeyA, RETROK_a),
        (KeyB, RETROK_b),
        (KeyC, RETROK_c),
        (KeyD, RETROK_d),
        (KeyE, RETROK_e),
        (KeyF, RETROK_f),
        (KeyG, RETROK_g),
        (KeyH, RETROK_h),
        (KeyI, RETROK_i),
        (KeyJ, RETROK_j),
        (KeyK, RETROK_k),
        (KeyL, RETROK_l),
        (KeyM, RETROK_m),
        (KeyN, RETROK_n),
        (KeyO, RETROK_o),
        (KeyP, RETROK_p),
        (KeyQ, RETROK_q),
        (KeyR, RETROK_r),
        (KeyS, RETROK_s),
        (KeyT, RETROK_t),
        (KeyU, RETROK_u),
        (KeyV, RETROK_v),
        (KeyW, RETROK_w),
        (KeyX, RETROK_x),
        (KeyY, RETROK_y),
        (KeyZ, RETROK_z),
        (Delete, RETROK_DELETE),
        (Insert, RETROK_INSERT),
        (Home, RETROK_HOME),
        (End, RETROK_END),
        (PageUp, RETROK_PAGEUP),
        (PageDown, RETROK_PAGEDOWN),
        (ArrowUp, RETROK_UP),
        (ArrowDown, RETROK_DOWN),
        (ArrowLeft, RETROK_LEFT),
        (ArrowRight, RETROK_RIGHT),
        (F1, RETROK_F1),
        (F2, RETROK_F2),
        (F3, RETROK_F3),
        (F4, RETROK_F4),
        (F5, RETROK_F5),
        (F6, RETROK_F6),
        (F7, RETROK_F7),
        (F8, RETROK_F8),
        (F9, RETROK_F9),
        (F10, RETROK_F10),
        (F11, RETROK_F11),
        (F12, RETROK_F12),
        (ShiftLeft, RETROK_LSHIFT),
        (ShiftRight, RETROK_RSHIFT),
        (ControlLeft, RETROK_LCTRL),
        (ControlRight, RETROK_RCTRL),
        (AltLeft, RETROK_LALT),
        (AltRight, RETROK_RALT),
        (SuperLeft, RETROK_LSUPER),
        (SuperRight, RETROK_RSUPER),
        (CapsLock, RETROK_CAPSLOCK),
    ]
}

pub fn retro_key(key: KeyCode) -> Option<libretro::retro_key> {
    let (_, code) = key_table().iter().find(|(k, _)| *k == key)?;
    Some(*code)
}

/// A key as `overrides.toml` names it: a `KeyCode` name, or a lone letter or digit.
pub fn key_by_name(key: &str) -> Option<libretro::retro_key> {
    let name = match key {
        c if c.len() == 1 && c.as_bytes()[0].is_ascii_digit() => format!("Digit{c}"),
        c if c.len() == 1 && c.as_bytes()[0].is_ascii_alphabetic() => {
            format!("Key{}", c.to_ascii_uppercase())
        }
        name => name.to_string(),
    };
    let (_, code) = key_table().iter().find(|(k, _)| format!("{k:?}") == name)?;
    Some(*code)
}

#[cfg(test)]
#[path = "tests/key_table_tests.rs"]
mod tests;
