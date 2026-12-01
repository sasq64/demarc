//! A small modal menu that pops up where the pointer is.

use crate::dialog::{ROW_SPACING, scale_widgets};
use crate::{picker_font, show_panel};

const ROW_SIZE: f32 = 32.0;
const ROW_PADDING: egui::Vec2 = egui::vec2(24.0, 14.0);

#[derive(Default)]
pub struct PopupMenu {
    rows: Vec<String>,
    pos: egui::Pos2,
}

impl PopupMenu {
    pub fn open(&mut self, pos: egui::Pos2, rows: Vec<String>) {
        self.rows = rows;
        self.pos = pos;
    }

    pub fn is_open(&self) -> bool {
        !self.rows.is_empty()
    }

    pub fn close(&mut self) {
        self.rows.clear();
    }

    /// Returns the row clicked. That, or a click outside, closes the menu.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<usize> {
        if !self.is_open() {
            return None;
        }
        ctx.input_mut(|i| {
            i.events
                .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)))
        });
        let id = egui::Id::new("popup_menu");
        let area = egui::Area::new(id)
            .kind(egui::UiKind::Modal)
            .sense(egui::Sense::hover())
            .order(egui::Order::Tooltip)
            .fixed_pos(self.pos);
        let modal = egui::Modal::new(id)
            .area(area)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let mut clicked = None;
                show_panel(ui, |ui| {
                    scale_widgets(ui);
                    ui.spacing_mut().button_padding = ROW_PADDING;
                    ui.spacing_mut().item_spacing.y = ROW_SPACING.y;
                    for (i, row) in self.rows.iter().enumerate() {
                        let text = egui::RichText::new(row).font(picker_font(ctx, ROW_SIZE));
                        let button =
                            egui::Button::new(text).wrap_mode(egui::TextWrapMode::Extend);
                        if ui.add(button).clicked() {
                            clicked = Some(i);
                        }
                    }
                });
                clicked
            });
        if modal.inner.is_some() || modal.backdrop_response.clicked() {
            self.close();
        }
        modal.inner
    }
}

#[cfg(test)]
#[path = "tests/popup_menu_tests.rs"]
mod tests;
