use super::*;
use crate::key_table::retro_key;

/// Core frames a key is held at least, see `Player::flush_keys`; also what makes
/// a tap shorter than a frame land.
pub(super) const MIN_KEY_FRAMES: u64 = 4;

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
    let c = crate::android::with_activity("Key map", |env, _| {
        let map = env
            .call_static_method(
                "android/view/KeyCharacterMap",
                "load",
                "(I)Landroid/view/KeyCharacterMap;",
                &[0.into()],
            )?
            .l()?;
        env.call_method(&map, "get", "(II)I", &[keycode.into(), meta.into()])?.i()
    });
    char::from_u32(c.filter(|&c| c > 0)? as u32)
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

const JOYSTICK_PORT: u32 = 0;

/// The keys and the mouse, between what the app says is down and what the core was told.
#[derive(Default)]
pub(super) struct InputState {
    pub(super) alt: bool,
    pub(super) shift: bool,
    /// The C64's, which stays down.
    pub(super) shift_lock: bool,
    pub(super) ctrl: bool,
    /// Android's meta state, which winit does not pass on.
    pub(super) meta: i32,
    /// What each held physical key sent, so its release cancels that key even
    /// if the modifiers changed in between, and the shift it forced on the C64.
    pub(super) pressed: HashMap<KeyCode, (libretro::retro_key, Option<bool>)>,
    /// Key changes not yet given to the core, see `flush_keys`.
    pub(super) key_queue: VecDeque<(libretro::retro_key, bool, u16)>,
    /// The core frame each key the core has down went down on.
    pub(super) keys_down: HashMap<libretro::retro_key, u64>,
    pub(super) last_key_frame: Option<u64>,
    /// The left and the right button of the mouse are held.
    buttons: [bool; 2],
    /// The core frame a tap's left click ends on.
    pub(super) click: Option<u64>,
    /// Mouse movement not yet a whole mouse unit.
    pub(super) mouse_rest: (f64, f64),
}

impl InputState {
    /// The core they were for is gone.
    pub(super) fn release_all(&mut self) {
        self.pressed.clear();
        self.key_queue.clear();
        self.keys_down.clear();
        self.shift_lock = false;
        self.last_key_frame = None;
        self.click = None;
    }

    pub(super) fn hold_meta(&mut self, code: KeyCode, down: bool) {
        let bit = meta_bit(code);
        self.meta = if down { self.meta | bit } else { self.meta & !bit };
    }
}

impl Player {
    pub fn press(&mut self, key: libretro::retro_key, down: bool, mods: u16) {
        // atari800 only looks at the right hand ones.
        let key = match key {
            libretro::RETROK_LSHIFT if self.ui.platform == Platform::AtariXl => {
                libretro::RETROK_RSHIFT
            }
            libretro::RETROK_LCTRL if self.ui.platform == Platform::AtariXl => libretro::RETROK_RCTRL,
            key => key,
        };
        // The core latches it.
        self.input.shift_lock ^= down && key == libretro::RETROK_CAPSLOCK;
        self.input.key_queue.push_back((key, down, mods));
        self.flush_keys();
    }

    pub(super) fn mods(&self) -> u16 {
        use libretro::*;
        let mut out = RETROKMOD_NONE;
        // Alt only selects a key here, and a shift held with it picks a
        // function key, so neither reaches the core as a modifier.
        if self.input.shift && !self.input.alt {
            out |= RETROKMOD_SHIFT;
        }
        if self.input.ctrl {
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
        if self.input.alt {
            return alt_key(code, self.input.shift)
                .map(|key| (key, None))
                .or_else(|| alt_symbol(code).map(|(key, shifted)| (key, shifted.then_some(true))));
        }
        // A C64 has one Ctrl and no right shift.
        if code == KeyCode::ShiftRight {
            return Some((libretro::RETROK_LCTRL, None));
        }
        if !self.input.ctrl
            && let Some((key, shifted)) = text.and_then(self.ui.platform.info().typing)
        {
            return Some((key, Some(shifted)));
        }
        retro_key(code).map(|key| (key, None))
    }

    /// Modifiers are tracked here rather than taken from `ModifiersChanged`,
    /// which never arrives.
    pub(super) fn key(&mut self, code: KeyCode, text: Option<char>, down: bool) {
        match code {
            KeyCode::AltLeft | KeyCode::AltRight => {
                self.input.alt = down;
                // Alt is a prefix, not a key, so a shift held across it has to
                // be lifted and put back.
                if down {
                    self.send(KeyCode::ShiftLeft, None, false);
                } else if self.input.shift {
                    self.send(KeyCode::ShiftLeft, None, true);
                }
                return;
            }
            KeyCode::ShiftLeft => self.input.shift = down,
            KeyCode::ShiftRight => self.input.ctrl = down,
            KeyCode::Backspace if down && self.input.alt && self.input.shift => {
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
        let held = self.input.shift && !self.input.alt;
        if !down {
            if let Some((key, shift)) = self.input.pressed.remove(&code) {
                self.press(key, false, self.mods_with(shift));
                if shift.is_some_and(|want| want != held) {
                    self.press(libretro::RETROK_LSHIFT, held, self.mods());
                }
            }
        } else if !self.input.pressed.contains_key(&code)
            && let Some((key, shift)) = self.key_for(code, text)
        {
            let shift = shift.filter(|&want| want != held);
            self.input.pressed.insert(code, (key, shift));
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
        while let Some(&(key, down, mods)) = self.input.key_queue.front() {
            // The core may be in the middle of the frame counted.
            if self.input.last_key_frame.is_some_and(|at| now < at + 2) {
                break;
            }
            if down {
                self.input.keys_down.insert(key, now);
            } else if let Some(&at) = self.input.keys_down.get(&key) {
                if at + MIN_KEY_FRAMES > now {
                    break;
                }
                self.input.keys_down.remove(&key);
            }
            self.input.key_queue.pop_front();
            core.press_key(key, down, mods);
            self.input.last_key_frame = Some(now);
        }
    }
    /// Hold the left and the right button of the mouse, or let them go.
    pub(super) fn set_mouse_buttons(&mut self, buttons: [bool; 2]) {
        if buttons != std::mem::replace(&mut self.input.buttons, buttons) {
            self.update_mouse_buttons();
        }
    }

    fn update_mouse_buttons(&mut self) {
        let [left, right] = self.input.buttons;
        let left = left || self.input.click.is_some();
        if let Some(core) = self.core.as_mut() {
            Backend::set_mouse_buttons(core, left, right, false);
        }
    }

    /// Tell the core which of the joypad's bits in `changed` are now in `held`.
    pub fn set_pad(&mut self, held: u16, changed: u16) {
        if let Some(core) = self.core.as_mut() {
            for id in (0..16).filter(|id| changed >> id & 1 != 0) {
                Backend::set_joypad(core, JOYSTICK_PORT, id, held >> id & 1 != 0);
            }
        }
    }

    pub fn move_mouse(&mut self, dx: f64, dy: f64) {
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let rest = &mut self.input.mouse_rest;
        let (x, y) = (rest.0 + dx * MOUSE_SPEED, rest.1 + dy * MOUSE_SPEED);
        *rest = (x.fract(), y.fract());
        Backend::add_mouse_motion(core, x.trunc() as f32, y.trunc() as f32);
    }

    /// Click the left button.
    pub(super) fn click(&mut self) {
        self.input.click = Some(self.core_frames + MIN_KEY_FRAMES);
        self.update_mouse_buttons();
    }

    /// Let go of the button `click` pressed.
    pub(super) fn end_click(&mut self) {
        if self.input.click.is_some_and(|until| self.core_frames >= until) {
            self.input.click = None;
            self.update_mouse_buttons();
        }
    }
}
