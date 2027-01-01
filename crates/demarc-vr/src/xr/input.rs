//! Touches and keys, as egui and the app take them, without a winit window.

use super::*;

pub(super) struct Input {
    events: Vec<egui::Event>,
    /// Those of the dialog in the room.
    dialog: Vec<egui::Event>,
    began: Instant,
}

impl Input {
    pub(super) fn new() -> Self {
        Self {
            events: Vec::new(),
            dialog: Vec::new(),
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

    /// For the dialog, which has `size` points.
    pub(super) fn take_dialog(&mut self, size: egui::Vec2) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(self.began.elapsed().as_secs_f64()),
            events: std::mem::take(&mut self.dialog),
            focused: true,
            ..Default::default()
        }
    }

    pub(super) fn clear_dialog(&mut self) {
        self.dialog.clear();
    }

    /// A finger is the mouse too, as in egui-winit.
    pub(super) fn touch(&mut self, ctx: &egui::Context, screen: Screen, touch: &Touch) {
        let events = if screen == Screen::Dialog { &mut self.dialog } else { &mut self.events };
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
        events.push(egui::Event::Touch {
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
            TouchPhase::Started => events.extend([egui::Event::PointerMoved(pos), button(true)]),
            TouchPhase::Moved => events.push(egui::Event::PointerMoved(pos)),
            TouchPhase::Ended => events.extend([button(false), egui::Event::PointerGone]),
            TouchPhase::Cancelled => events.push(egui::Event::PointerGone),
        }
    }

    /// Whether the key was of any use.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn press(
        &mut self,
        app: &mut VrApp,
        code: Option<KeyCode>,
        logical: &Key,
        text: Option<char>,
        modifiers: egui::Modifiers,
        down: bool,
        repeat: bool,
    ) -> bool {
        let physical = code.map_or(
            PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified),
            PhysicalKey::Code,
        );
        app.player.redraw();
        if app.pages.is_typing() && !is_back(physical, logical) {
            egui_key(&mut self.dialog, code, text, modifiers, down, repeat);
            return true;
        }
        if app.terminal_key(code, logical, text, modifiers, down) || app.cartridge_key(code, logical, text, down) {
            return true;
        }
        if app.ui_key(physical, logical, down, repeat) {
            return true;
        }
        if app.player.ui.takes_input() {
            egui_key(&mut self.events, code, text, modifiers, down, repeat);
        } else if let Some(code) = code
            && !repeat
        {
            app.key(code, text, down);
        }
        true
    }
}

fn egui_key(
    events: &mut Vec<egui::Event>,
    code: Option<KeyCode>,
    text: Option<char>,
    modifiers: egui::Modifiers,
    down: bool,
    repeat: bool,
) {
    events.push(egui::Event::ModifiersChanged(modifiers));
    let name = code.map_or(String::new(), |code| format!("{code:?}"));
    let name = name
        .strip_prefix("Key")
        .or(name.strip_prefix("Digit"))
        .unwrap_or(&name);
    if let Some(key) = egui::Key::from_name(name) {
        events.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: down,
            repeat,
            modifiers,
        });
    }
    if let Some(c) = text
        && down
        && !modifiers.ctrl
    {
        events.push(egui::Event::Text(c.to_string()));
    }
}
