//! What the emulators have for the keys of the keyboards in the room, by their names in the models.

use retro_core::libretro;

/// What VICE's positional keymap has for the key `name` of the C64's model.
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

#[cfg(test)]
#[path = "../../tests/model_keys_tests.rs"]
mod tests;
