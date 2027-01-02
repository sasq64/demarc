//! The dialogs, which `xr/dialog.rs` has in the room: one asks something, with a button for each answer.

use super::*;

/// How wide a dialog is, in points.
pub(crate) const DIALOG_WIDTH: f32 = 560.0;
const MARGIN: f32 = 20.0;

/// What the dialogs are drawn with. The phone has its own.
pub(super) struct Dialogs {
    ctx: egui::Context,
    /// How many have been opened.
    opened: u32,
    /// A field of the one that is open has the keys.
    typing: bool,
}

impl Default for Dialogs {
    fn default() -> Self {
        Self { ctx: styled_context(), opened: 0, typing: false }
    }
}

pub(crate) struct Dialog {
    title: String,
    /// What each button says, and what it asks of the app.
    answers: Vec<(String, Option<PageRequest>)>,
}

impl Dialog {
    /// Yes asks for `request`, No for nothing.
    pub(crate) fn confirm(title: &str, request: PageRequest) -> Self {
        Self { title: title.into(), answers: vec![("Yes".into(), Some(request)), ("No".into(), None)] }
    }
}

/// What `add` draws under `title`, in black, and how large that is.
pub(super) fn frame(ctx: &egui::Context, title: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Vec2 {
    let theme = retro_ui::theme::theme(ctx);
    let font = retro_ui::picker_font(ctx, SETTINGS_TEXT_SIZE);
    let title = egui::RichText::new(title).font(font).color(theme.picker.text);
    let area = egui::Area::new(egui::Id::new("dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::Pos2::ZERO)
        .constrain(false)
        .fade_in(false);
    let shown = area.show(ctx, |ui| {
        egui::Frame::new().fill(egui::Color32::BLACK).inner_margin(MARGIN).show(ui, |ui| {
            ui.set_width(DIALOG_WIDTH - 2.0 * MARGIN);
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.add(egui::Label::new(title).selectable(false));
            add(ui);
        });
    });
    shown.response.rect.size()
}

impl VrPages {
    pub(crate) fn has_dialog(&self) -> bool {
        self.dialog.is_some()
    }

    pub(crate) fn open_dialog(&mut self, dialog: Dialog) {
        self.create = None;
        self.close_settings();
        self.dialog = Some(dialog);
        self.opened();
    }

    pub(super) fn opened(&mut self) {
        self.dialogs.opened += 1;
    }

    /// Whether it was there.
    pub(crate) fn close_dialog(&mut self) -> bool {
        self.dialog.take().is_some()
    }

    /// The one that is open in the room, by a number of its own.
    pub(crate) fn in_room(&self) -> Option<u32> {
        (self.has_dialog() || self.has_create() || self.has_settings()).then_some(self.dialogs.opened)
    }

    pub(crate) fn dialog_ctx(&self) -> &egui::Context {
        &self.dialogs.ctx
    }

    /// Whether the keys are for the one in the room.
    pub(crate) fn is_typing(&self) -> bool {
        self.dialogs.typing && self.in_room().is_some()
    }

    /// The system's keyboard comes and goes with the field.
    pub(super) fn set_typing(&mut self, base: &mut Ui, typing: bool) {
        if typing || self.dialogs.typing {
            base.soft_keyboard = typing;
        }
        self.dialogs.typing = typing;
    }

    /// Take the focus from a field that has it, which would open the keyboard again.
    pub(crate) fn stop_typing(&mut self, base: &mut Ui) {
        self.dialogs.ctx.memory_mut(|m| m.stop_text_input());
        self.set_typing(base, false);
    }

    /// Draw the one that is open in the room, and how large that is, in points.
    pub(crate) fn draw_in_room(&mut self, base: &mut Ui, ctx: &egui::Context) -> egui::Vec2 {
        if self.has_create() {
            self.draw_create(base, ctx)
        } else if self.has_settings() {
            self.draw_settings(base, ctx)
        } else {
            self.draw_dialog(ctx)
        }
    }

    fn draw_dialog(&mut self, ctx: &egui::Context) -> egui::Vec2 {
        let Some(mut dialog) = self.dialog.take() else {
            return egui::Vec2::ZERO;
        };
        let theme = retro_ui::theme::theme(ctx);
        let font = retro_ui::picker_font(ctx, SETTINGS_ROW_SIZE);
        let tall = egui::vec2(0.0, SETTINGS_ROW_SIZE * 1.8);
        let mut answered = None;
        let size = frame(ctx, &dialog.title, |ui| {
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                for (i, (name, _)) in dialog.answers.iter().enumerate() {
                    let name = egui::RichText::new(name).font(font.clone()).color(theme.picker.text);
                    if ui.add(boxed(name, tall)).clicked() {
                        answered = Some(i);
                    }
                }
            });
        });
        match answered {
            Some(i) => self.requests.extend(dialog.answers.swap_remove(i).1),
            None => self.dialog = Some(dialog),
        }
        size
    }
}
