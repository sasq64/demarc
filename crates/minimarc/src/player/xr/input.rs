//! Touches and keys, as egui and the app take them, without a winit window.

use winit::keyboard::NativeKey;
use winit::platform::android::activity::input::{
    InputEvent, KeyAction, KeyEvent as AndroidKey, KeyMapChar,
};

use super::*;

pub(super) struct Input {
    events: Vec<egui::Event>,
    began: Instant,
}

impl Input {
    pub(super) fn new() -> Self {
        Self {
            events: Vec::new(),
            began: Instant::now(),
        }
    }

    pub(super) fn take(&mut self, ctx: &egui::Context, gfx: &Gfx) -> egui::RawInput {
        let points = gfx.scale as f32 * ctx.zoom_factor();
        let size = egui::vec2(gfx.size.0 as f32, gfx.size.1 as f32) / points;
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            max_texture_side: Some(gfx.device.limits().max_texture_dimension_2d as usize),
            time: Some(self.began.elapsed().as_secs_f64()),
            events: std::mem::take(&mut self.events),
            focused: true,
            ..Default::default()
        };
        raw.viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(gfx.scale as f32);
        raw
    }

    /// A finger is the mouse too, as in egui-winit.
    pub(super) fn touch(&mut self, ctx: &egui::Context, touch: &Touch) {
        let points = ctx.pixels_per_point();
        let pos = egui::pos2(
            touch.location.x as f32 / points,
            touch.location.y as f32 / points,
        );
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.events.push(egui::Event::Touch {
            device_id: egui::TouchDeviceId(0),
            id: egui::TouchId::from(touch.id),
            phase: match touch.phase {
                TouchPhase::Started => egui::TouchPhase::Start,
                TouchPhase::Moved => egui::TouchPhase::Move,
                TouchPhase::Ended => egui::TouchPhase::End,
                TouchPhase::Cancelled => egui::TouchPhase::Cancel,
            },
            pos,
            force: None,
        });
        match touch.phase {
            TouchPhase::Started => self
                .events
                .extend([egui::Event::PointerMoved(pos), button(true)]),
            TouchPhase::Moved => self.events.push(egui::Event::PointerMoved(pos)),
            TouchPhase::Ended => self
                .events
                .extend([button(false), egui::Event::PointerGone]),
            TouchPhase::Cancelled => self.events.push(egui::Event::PointerGone),
        }
    }

    pub(super) fn event(
        &mut self,
        android: &AndroidApp,
        app: &mut App,
        event: &InputEvent,
    ) -> InputStatus {
        match event {
            InputEvent::KeyEvent(key) => self.key(android, app, key),
            _ => InputStatus::Unhandled,
        }
    }

    fn key(&mut self, android: &AndroidApp, app: &mut App, key: &AndroidKey) -> InputStatus {
        let keycode: u32 = key.key_code().into();
        let down = match key.action() {
            KeyAction::Down => true,
            KeyAction::Up => false,
            _ => return InputStatus::Unhandled,
        };
        if let Some(m) = media::from_keycode(keycode as i32) {
            if down && key.repeat_count() == 0 {
                app.media(m);
            }
            return InputStatus::Handled;
        }
        const BACK: u32 = 4;
        let code = key_code(keycode);
        if code.is_none() && keycode != BACK {
            return InputStatus::Unhandled;
        }
        let text = android
            .device_key_character_map(key.device_id())
            .and_then(|map| map.get(key.key_code(), key.meta_state()))
            .ok()
            .and_then(|c| match c {
                KeyMapChar::Unicode(c) => Some(c),
                _ => None,
            })
            .filter(|c| !c.is_control());
        let logical = match text {
            _ if keycode == BACK => Key::Named(NamedKey::BrowserBack),
            Some(c) => Key::Character(c.to_string().into()),
            None => Key::Unidentified(NativeKey::Unidentified),
        };
        let physical = code.map_or(
            PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified),
            PhysicalKey::Code,
        );
        let repeat = key.repeat_count() > 0;
        app.redraw();
        if app.ui_key(physical, &logical, down, repeat) {
            return InputStatus::Handled;
        }
        let Some(code) = code else {
            return InputStatus::Unhandled;
        };
        if app.ui.takes_input() {
            self.egui_key(key, code, text, down, repeat);
        } else if !repeat {
            app.key(code, text, down);
        }
        InputStatus::Handled
    }

    fn egui_key(
        &mut self,
        key: &AndroidKey,
        code: KeyCode,
        text: Option<char>,
        down: bool,
        repeat: bool,
    ) {
        let meta = key.meta_state();
        let modifiers = egui::Modifiers {
            alt: meta.alt_on(),
            ctrl: meta.ctrl_on(),
            shift: meta.shift_on(),
            mac_cmd: false,
            command: meta.ctrl_on(),
        };
        self.events.push(egui::Event::ModifiersChanged(modifiers));
        let name = format!("{code:?}");
        let name = name
            .strip_prefix("Key")
            .or(name.strip_prefix("Digit"))
            .unwrap_or(&name);
        if let Some(key) = egui::Key::from_name(name) {
            self.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: down,
                repeat,
                modifiers,
            });
        }
        if let Some(c) = text
            && down
            && !meta.ctrl_on()
        {
            self.events.push(egui::Event::Text(c.to_string()));
        }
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
