use super::*;

/// Core frames a key is held at least, see `App::flush_keys`; also what makes
/// a tap shorter than a frame land.
pub(super) const MIN_KEY_FRAMES: u64 = 4;

/// winit physical key → libretro keycode, for the keys a C64 has (or that VICE
/// maps onto one).
pub(super) fn key_table() -> &'static [(KeyCode, libretro::retro_key)] {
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

pub(super) fn retro_key(key: KeyCode) -> Option<libretro::retro_key> {
    let (_, code) = key_table().iter().find(|(k, _)| *k == key)?;
    Some(*code)
}

/// A key as `overrides.toml` names it: a `KeyCode` name, or a lone letter or digit.
pub(crate) fn key_by_name(key: &str) -> Option<libretro::retro_key> {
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

/// The character a key types, if it types exactly one.
pub(super) fn typed_char(key: &Key) -> Option<char> {
    let Key::Character(s) = key else { return None };
    let mut chars = s.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// The bit of Android's meta state `code` holds.
pub(super) fn meta_bit(code: KeyCode) -> i32 {
    match code {
        KeyCode::AltLeft => 0x10,
        KeyCode::AltRight => 0x20,
        KeyCode::ShiftLeft => 0x40,
        KeyCode::ShiftRight => 0x80,
        _ => 0,
    }
}

/// `meta` with the bits that say "either side" added.
pub(super) fn full_meta(meta: i32) -> i32 {
    let alt = if meta & 0x30 != 0 { 0x02 } else { 0 };
    let shift = if meta & 0xc0 != 0 { 0x01 } else { 0 };
    meta | alt | shift
}

/// The Android keycode of a letter key, going by the letter winit fell back to.
pub(super) fn letter_keycode(key: &Key) -> Option<i32> {
    let c = typed_char(key)?;
    c.is_ascii_lowercase().then(|| 29 + (c as i32 - 'a' as i32))
}

/// What a built-in keyboard types. It can be device 0 (the Unihertz Titan 2
/// Elite), which android-activity refuses a key map for.
#[cfg(target_os = "android")]
pub(super) fn builtin_char(keycode: i32, meta: i32) -> Option<char> {
    use jni::JavaVM;
    use jni::objects::JValue;

    let app = crate::web::app()?;
    let result = (|| -> jni::errors::Result<i32> {
        // SAFETY: the pointer stays valid for as long as the activity.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread()?;
        let call = env.call_static_method(
            "android/view/KeyCharacterMap",
            "load",
            "(I)Landroid/view/KeyCharacterMap;",
            &[JValue::Int(0)],
        );
        if call.is_err() {
            let _ = env.exception_clear();
        }
        let map = call?.l()?;
        env.call_method(
            &map,
            "get",
            "(II)I",
            &[JValue::Int(keycode), JValue::Int(meta)],
        )?
        .i()
    })();
    let c = result.ok().filter(|&c| c > 0)?;
    char::from_u32(c as u32)
}

#[cfg(not(target_os = "android"))]
pub(super) fn builtin_char(_keycode: i32, _meta: i32) -> Option<char> {
    None
}

/// The keys a C64 needs that a compact keyboard does not have: Alt picks a
/// digit, Shift+Alt the function key above it.
pub(super) fn alt_key(key: KeyCode, shift: bool) -> Option<libretro::retro_key> {
    use KeyCode::*;
    use libretro::*;
    let i = match key {
        KeyQ => 0,
        KeyW => 1,
        KeyE => 2,
        KeyR => 3,
        KeyS => 4,
        KeyD => 5,
        KeyF => 6,
        KeyZ => 7,
        KeyX => 8,
        KeyC => 9,
        _ => return None,
    };
    let fkeys = [
        RETROK_ESCAPE,
        RETROK_F1,
        RETROK_F2,
        RETROK_F3,
        RETROK_F4,
        RETROK_F5,
        RETROK_F6,
        RETROK_F7,
    ];
    if shift {
        fkeys.get(i).copied()
    } else {
        Some(RETROK_0 + i as retro_key)
    }
}

/// The punctuation the other Alt combos reach, as the C64 key at that place
/// plus whether shift is part of the symbol. VICE's default keymap is
/// positional and has no entry for RETROK_DOLLAR and friends, so a shifted
/// symbol has to arrive as a genuine shifted keypress.
pub(super) fn alt_symbol(key: KeyCode) -> Option<(libretro::retro_key, bool)> {
    use KeyCode::*;
    use libretro::*;
    Some(match key {
        KeyP => (RETROK_4, true),          // $
        KeyJ => (RETROK_3, true),          // #
        KeyL => (RETROK_2, true),          // "
        KeyN => (RETROK_COMMA, false),     // ,
        KeyM => (RETROK_PERIOD, false),    // .
        KeyO => (RETROK_MINUS, false),     // +
        KeyI => (RETROK_EQUALS, false),    // -
        KeyH => (RETROK_SEMICOLON, false), // :
        KeyK => (RETROK_QUOTE, false),     // ;
        KeyU => (RETROK_BACKQUOTE, false), // the C64's own left-arrow key
        _ => return None,
    })
}

/// What VICE's positional keymap has for the key `name` of the C64's model.
#[cfg(any(test, feature = "quest"))]
pub(super) fn c64_key(name: &str) -> Option<libretro::retro_key> {
    use libretro::*;
    Some(match name {
        "LEFTARROW" => RETROK_BACKQUOTE,
        "PLUS" => RETROK_MINUS,
        "MINUS" => RETROK_EQUALS,
        "POUND" => RETROK_INSERT,
        "CLR_HOME" => RETROK_HOME,
        "INST_DEL" => RETROK_BACKSPACE,
        "CTRL" => RETROK_TAB,
        "AT" => RETROK_LEFTBRACKET,
        "ASTERISK" => RETROK_RIGHTBRACKET,
        "UPARROW" => RETROK_DELETE,
        "RESTORE" => RETROK_PAGEUP,
        "RUN_STOP" => RETROK_ESCAPE,
        "SHIFT_LOCK" => RETROK_CAPSLOCK,
        "COLON" => RETROK_SEMICOLON,
        "SEMICOLON" => RETROK_QUOTE,
        "EQUALS" => RETROK_BACKSLASH,
        "RETURN" => RETROK_RETURN,
        "COMMODORE" => RETROK_LCTRL,
        "LSHIFT" => RETROK_LSHIFT,
        "RSHIFT" => RETROK_RSHIFT,
        "COMMA" => RETROK_COMMA,
        "PERIOD" => RETROK_PERIOD,
        "SLASH" => RETROK_SLASH,
        "CRSR_UD" => RETROK_DOWN,
        "CRSR_LR" => RETROK_RIGHT,
        "SPACE" => RETROK_SPACE,
        "F1" => RETROK_F1,
        "F3" => RETROK_F3,
        "F5" => RETROK_F5,
        "F7" => RETROK_F7,
        name => match name.as_bytes() {
            [c @ (b'A'..=b'Z' | b'0'..=b'9')] => c.to_ascii_lowercase() as retro_key,
            _ => return None,
        },
    })
}

/// What amiberry has for the key `name` of the A1200's model.
#[cfg(any(test, feature = "quest"))]
pub(super) fn a1200_key(name: &str) -> Option<libretro::retro_key> {
    use libretro::*;
    Some(match name {
        "ESC" => RETROK_ESCAPE,
        "BACKQUOTE" => RETROK_BACKQUOTE,
        "MINUS" => RETROK_MINUS,
        "EQUALS" => RETROK_EQUALS,
        // The key above Return has what a PC calls backslash.
        "BACKSLASH" => RETROK_F11,
        "INTL_HASH" => RETROK_BACKSLASH,
        "INTL_LEFT" => RETROK_OEM_102,
        "BACKSPACE" => RETROK_BACKSPACE,
        "TAB" => RETROK_TAB,
        "LBRACKET" => RETROK_LEFTBRACKET,
        "RBRACKET" => RETROK_RIGHTBRACKET,
        "RETURN" => RETROK_RETURN,
        "CTRL" => RETROK_LCTRL,
        "CAPS_LOCK" => RETROK_CAPSLOCK,
        "SEMICOLON" => RETROK_SEMICOLON,
        "QUOTE" => RETROK_QUOTE,
        "LSHIFT" => RETROK_LSHIFT,
        "RSHIFT" => RETROK_RSHIFT,
        "COMMA" => RETROK_COMMA,
        "PERIOD" => RETROK_PERIOD,
        "SLASH" => RETROK_SLASH,
        "LALT" => RETROK_LALT,
        "RALT" => RETROK_RALT,
        "LAMIGA" => RETROK_LSUPER,
        "RAMIGA" => RETROK_RSUPER,
        "SPACE" => RETROK_SPACE,
        "DEL" => RETROK_DELETE,
        "HELP" => RETROK_PAGEDOWN,
        "UP" => RETROK_UP,
        "DOWN" => RETROK_DOWN,
        "LEFT" => RETROK_LEFT,
        "RIGHT" => RETROK_RIGHT,
        // The core does not take these two yet.
        "KP_LPAREN" => RETROK_F14,
        "KP_RPAREN" => RETROK_F15,
        "KP_DIVIDE" => RETROK_KP_DIVIDE,
        "KP_MULTIPLY" => RETROK_KP_MULTIPLY,
        "KP_MINUS" => RETROK_KP_MINUS,
        "KP_PLUS" => RETROK_KP_PLUS,
        "KP_ENTER" => RETROK_KP_ENTER,
        "KP_PERIOD" => RETROK_KP_PERIOD,
        name => match name.as_bytes() {
            [c @ (b'A'..=b'Z' | b'0'..=b'9')] => c.to_ascii_lowercase() as retro_key,
            [b'K', b'P', b'_', c @ b'0'..=b'9'] => RETROK_KP0 + (c - b'0') as retro_key,
            [b'F', c @ b'1'..=b'9'] => RETROK_F1 + (c - b'1') as retro_key,
            b"F10" => RETROK_F10,
            _ => return None,
        },
    })
}

/// What hatari has for the key `name` of the Atari ST's model.
#[cfg(any(test, feature = "quest"))]
pub(super) fn st_key(name: &str) -> Option<libretro::retro_key> {
    use libretro::*;
    Some(match name {
        "ESC" => RETROK_ESCAPE,
        // The core has the slash for RETROK_MINUS.
        "MINUS" => RETROK_UNDERSCORE,
        "EQUALS" => RETROK_EQUALS,
        "BACKQUOTE" => RETROK_BACKQUOTE,
        "BACKSPACE" => RETROK_BACKSPACE,
        "TAB" => RETROK_TAB,
        "LBRACKET" => RETROK_LEFTBRACKET,
        "RBRACKET" => RETROK_RIGHTBRACKET,
        "RETURN" => RETROK_RETURN,
        "DELETE" => RETROK_DELETE,
        "CTRL" => RETROK_LCTRL,
        "SEMICOLON" => RETROK_SEMICOLON,
        "QUOTE" => RETROK_QUOTE,
        "BACKSLASH" => RETROK_BACKSLASH,
        "INTL_LEFT" => RETROK_LESS,
        "LSHIFT" => RETROK_LSHIFT,
        "RSHIFT" => RETROK_RSHIFT,
        "COMMA" => RETROK_COMMA,
        "PERIOD" => RETROK_PERIOD,
        "SLASH" => RETROK_SLASH,
        "ALT" => RETROK_LALT,
        "SPACE" => RETROK_SPACE,
        "CAPS_LOCK" => RETROK_CAPSLOCK,
        "HELP" => RETROK_HELP,
        "UNDO" => RETROK_UNDO,
        "INSERT" => RETROK_INSERT,
        "CLR_HOME" => RETROK_HOME,
        "UP" => RETROK_UP,
        "DOWN" => RETROK_DOWN,
        "LEFT" => RETROK_LEFT,
        "RIGHT" => RETROK_RIGHT,
        "KP_LPAREN" => RETROK_PAGEUP,
        "KP_RPAREN" => RETROK_PAGEDOWN,
        "KP_DIVIDE" => RETROK_KP_DIVIDE,
        "KP_MULTIPLY" => RETROK_KP_MULTIPLY,
        "KP_MINUS" => RETROK_KP_MINUS,
        "KP_PLUS" => RETROK_KP_PLUS,
        "KP_ENTER" => RETROK_KP_ENTER,
        "KP_PERIOD" => RETROK_KP_PERIOD,
        name => match name.as_bytes() {
            [c @ (b'A'..=b'Z' | b'0'..=b'9')] => c.to_ascii_lowercase() as retro_key,
            [b'K', b'P', b'_', c @ b'0'..=b'9'] => RETROK_KP0 + (c - b'0') as retro_key,
            [b'F', c @ b'1'..=b'9'] => RETROK_F1 + (c - b'1') as retro_key,
            b"F10" => RETROK_F10,
            _ => return None,
        },
    })
}

/// The key `name` of the PC keyboard's model.
#[cfg(any(test, feature = "quest"))]
pub(super) fn pc_key(name: &str) -> Option<libretro::retro_key> {
    use libretro::*;
    Some(match name {
        "ESC" => RETROK_ESCAPE,
        "F11" => RETROK_F11,
        "F12" => RETROK_F12,
        "PRINT_SCREEN" => RETROK_PRINT,
        "SCROLL_LOCK" => RETROK_SCROLLOCK,
        "PAUSE" => RETROK_PAUSE,
        "BACKQUOTE" => RETROK_BACKQUOTE,
        "MINUS" => RETROK_MINUS,
        "EQUALS" => RETROK_EQUALS,
        "BACKSPACE" => RETROK_BACKSPACE,
        "TAB" => RETROK_TAB,
        "LBRACKET" => RETROK_LEFTBRACKET,
        "RBRACKET" => RETROK_RIGHTBRACKET,
        "BACKSLASH" => RETROK_BACKSLASH,
        "CAPS_LOCK" => RETROK_CAPSLOCK,
        "SEMICOLON" => RETROK_SEMICOLON,
        "QUOTE" => RETROK_QUOTE,
        "RETURN" => RETROK_RETURN,
        "LSHIFT" => RETROK_LSHIFT,
        "RSHIFT" => RETROK_RSHIFT,
        "COMMA" => RETROK_COMMA,
        "PERIOD" => RETROK_PERIOD,
        "SLASH" => RETROK_SLASH,
        "LCTRL" => RETROK_LCTRL,
        "RCTRL" => RETROK_RCTRL,
        "LALT" => RETROK_LALT,
        "RALT" => RETROK_RALT,
        "SPACE" => RETROK_SPACE,
        "INSERT" => RETROK_INSERT,
        "DELETE" => RETROK_DELETE,
        "HOME" => RETROK_HOME,
        "END" => RETROK_END,
        "PAGE_UP" => RETROK_PAGEUP,
        "PAGE_DOWN" => RETROK_PAGEDOWN,
        "UP" => RETROK_UP,
        "DOWN" => RETROK_DOWN,
        "LEFT" => RETROK_LEFT,
        "RIGHT" => RETROK_RIGHT,
        "NUM_LOCK" => RETROK_NUMLOCK,
        "KP_DIVIDE" => RETROK_KP_DIVIDE,
        "KP_MULTIPLY" => RETROK_KP_MULTIPLY,
        "KP_MINUS" => RETROK_KP_MINUS,
        "KP_PLUS" => RETROK_KP_PLUS,
        "KP_ENTER" => RETROK_KP_ENTER,
        "KP_PERIOD" => RETROK_KP_PERIOD,
        name => match name.as_bytes() {
            [c @ (b'A'..=b'Z' | b'0'..=b'9')] => c.to_ascii_lowercase() as retro_key,
            [b'K', b'P', b'_', c @ b'0'..=b'9'] => RETROK_KP0 + (c - b'0') as retro_key,
            [b'F', c @ b'1'..=b'9'] => RETROK_F1 + (c - b'1') as retro_key,
            b"F10" => RETROK_F10,
            _ => return None,
        },
    })
}

/// What fuse has for the key `name` of the Spectrum's model.
#[cfg(any(test, feature = "quest"))]
pub(super) fn spectrum_key(name: &str) -> Option<libretro::retro_key> {
    use libretro::*;
    Some(match name {
        "ENTER" => RETROK_RETURN,
        "CAPS_SHIFT" => RETROK_LSHIFT,
        "SYMBOL_SHIFT" => RETROK_LCTRL,
        "SPACE" => RETROK_SPACE,
        name => match name.as_bytes() {
            [c @ (b'A'..=b'Z' | b'0'..=b'9')] => c.to_ascii_lowercase() as retro_key,
            _ => return None,
        },
    })
}

/// What atari800 has for the key `name` of the 800XL's model.
#[cfg(any(test, feature = "quest"))]
pub(super) fn atari_key(name: &str) -> Option<libretro::retro_key> {
    use libretro::*;
    Some(match name {
        "ESC" => RETROK_ESCAPE,
        "LESS" => RETROK_LESS,
        "GREATER" => RETROK_GREATER,
        "DELETE" => RETROK_BACKSPACE,
        "BREAK" => RETROK_PAUSE,
        "TAB" => RETROK_TAB,
        "MINUS" => RETROK_MINUS,
        "EQUALS" => RETROK_EQUALS,
        "RETURN" => RETROK_RETURN,
        "CONTROL" => RETROK_LCTRL,
        "SEMICOLON" => RETROK_SEMICOLON,
        "PLUS" => RETROK_PLUS,
        "ASTERISK" => RETROK_ASTERISK,
        "CAPS" => RETROK_CAPSLOCK,
        "LSHIFT" => RETROK_LSHIFT,
        "RSHIFT" => RETROK_RSHIFT,
        "COMMA" => RETROK_COMMA,
        "PERIOD" => RETROK_PERIOD,
        "SLASH" => RETROK_SLASH,
        "INVERSE" => RETROK_BACKQUOTE,
        "SPACE" => RETROK_SPACE,
        "RESET" => RETROK_F5,
        "OPTION" => RETROK_F2,
        "SELECT" => RETROK_F3,
        "START" => RETROK_F4,
        "HELP" => RETROK_F6,
        name => match name.as_bytes() {
            [c @ (b'A'..=b'Z' | b'0'..=b'9')] => c.to_ascii_lowercase() as retro_key,
            _ => return None,
        },
    })
}

/// The C64's own key that `key` presses, with or without shift.
#[cfg(any(test, feature = "quest"))]
pub(super) fn unshifted(key: libretro::retro_key) -> libretro::retro_key {
    use libretro::*;
    match key {
        RETROK_UP => RETROK_DOWN,
        RETROK_LEFT => RETROK_RIGHT,
        RETROK_F2 => RETROK_F1,
        RETROK_F4 => RETROK_F3,
        RETROK_F6 => RETROK_F5,
        RETROK_F8 => RETROK_F7,
        key => key,
    }
}

impl App {
    pub(super) fn press(&mut self, key: libretro::retro_key, down: bool, mods: u16) {
        // atari800 only looks at the right hand ones.
        let key = match key {
            libretro::RETROK_LSHIFT if self.platform == Platform::AtariXl => {
                libretro::RETROK_RSHIFT
            }
            libretro::RETROK_LCTRL if self.platform == Platform::AtariXl => libretro::RETROK_RCTRL,
            key => key,
        };
        // The core latches it.
        self.shift_lock ^= down && key == libretro::RETROK_CAPSLOCK;
        self.key_queue.push_back((key, down, mods));
        self.flush_keys();
    }

    pub(super) fn mods(&self) -> u16 {
        use libretro::*;
        let mut out = RETROKMOD_NONE;
        // Alt only selects a key here, and a shift held with it picks a
        // function key, so neither reaches the core as a modifier.
        if self.shift && !self.alt {
            out |= RETROKMOD_SHIFT;
        }
        if self.ctrl {
            out |= RETROKMOD_CTRL;
        }
        out as u16
    }

    pub(super) fn mods_with(&self, shift: Option<bool>) -> u16 {
        let bit = libretro::RETROKMOD_SHIFT as u16;
        match shift {
            Some(true) => self.mods() | bit,
            Some(false) => self.mods() & !bit,
            None => self.mods(),
        }
    }

    /// The key to send for `code`, typing `text`, and the shift it needs.
    pub(super) fn key_for(
        &self,
        code: KeyCode,
        text: Option<char>,
    ) -> Option<(libretro::retro_key, Option<bool>)> {
        if self.alt {
            return alt_key(code, self.shift)
                .map(|key| (key, None))
                .or_else(|| alt_symbol(code).map(|(key, shifted)| (key, shifted.then_some(true))));
        }
        // A C64 has one Ctrl and no right shift.
        if code == KeyCode::ShiftRight {
            return Some((libretro::RETROK_LCTRL, None));
        }
        let char_key = match self.platform {
            Platform::Dos
            | Platform::AtariSt
            | Platform::AtariXl
            | Platform::Cpc
            | Platform::Tic80 => release_io::dos::char_key,
            Platform::Spectrum => release_io::spectrum::char_key,
            _ => release_io::c64::char_key,
        };
        if !self.ctrl
            && let Some((key, shifted)) = text.and_then(char_key)
        {
            return Some((key, Some(shifted)));
        }
        retro_key(code).map(|key| (key, None))
    }

    /// Modifiers are tracked here rather than taken from `ModifiersChanged`,
    /// which never arrives.
    pub(super) fn key(&mut self, code: KeyCode, text: Option<char>, down: bool) {
        // The touchpad is over the keyboard, so typing drags fingers across it
        // and the lift of such a finger may never arrive. Drop the gesture and
        // everything it was waiting for rather than leave a cursor key down.
        self.cancel_touch();
        match code {
            KeyCode::AltLeft | KeyCode::AltRight => {
                self.alt = down;
                // Alt is a prefix, not a key, so a shift held across it has to
                // be lifted and put back.
                if down {
                    self.send(KeyCode::ShiftLeft, None, false);
                } else if self.shift {
                    self.send(KeyCode::ShiftLeft, None, true);
                }
                return;
            }
            KeyCode::ShiftLeft => self.shift = down,
            KeyCode::ShiftRight => self.ctrl = down,
            KeyCode::Backspace if down && self.alt && self.shift => {
                if let Some(core) = self.core.as_mut() {
                    core.reset();
                }
                return;
            }
            _ => {}
        }
        self.send(code, text, down);
    }

    pub(super) fn send(&mut self, code: KeyCode, text: Option<char>, down: bool) {
        let held = self.shift && !self.alt;
        if !down {
            if let Some((key, shift)) = self.pressed.remove(&code) {
                self.press(key, false, self.mods_with(shift));
                if shift.is_some_and(|want| want != held) {
                    self.press(libretro::RETROK_LSHIFT, held, self.mods());
                }
            }
        } else if !self.pressed.contains_key(&code)
            && let Some((key, shift)) = self.key_for(code, text)
        {
            let shift = shift.filter(|&want| want != held);
            self.pressed.insert(code, (key, shift));
            let mods = self.mods_with(shift);
            if let Some(want) = shift {
                self.press(libretro::RETROK_LSHIFT, want, mods);
            }
            self.press(key, true, mods);
        }
    }

    /// Hand queued key changes to the core, a frame apart: VICE only sees a
    /// shift that was down before the key, and the soft keyboard sends shift,
    /// key and both releases at once. A release also waits until its key has
    /// been down for `MIN_KEY_FRAMES`, or the C64 never scans it.
    pub(super) fn flush_keys(&mut self) {
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let now = self.core_frames;
        while let Some(&(key, down, mods)) = self.key_queue.front() {
            // The core may be in the middle of the frame counted.
            if self.last_key_frame.is_some_and(|at| now < at + 2) {
                break;
            }
            if down {
                self.keys_down.insert(key, now);
            } else if let Some(&at) = self.keys_down.get(&key) {
                if at + MIN_KEY_FRAMES > now {
                    break;
                }
                self.keys_down.remove(&key);
            }
            self.key_queue.pop_front();
            core.press_key(key, down, mods);
            self.last_key_frame = Some(now);
        }
    }
}
