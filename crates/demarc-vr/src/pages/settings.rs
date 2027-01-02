//! The dialog with the settings of the picture, the sound and the room. The phone's page has more.

use super::*;

/// How much of the list is seen, in points.
const LIST_HEIGHT: f32 = 11.5 * SETTINGS_ROW_HEIGHT;

impl VrPages {
    pub(crate) fn has_settings(&self) -> bool {
        self.settings
    }

    pub(crate) fn open_settings(&mut self) {
        self.close_dialog();
        self.create = None;
        self.settings = true;
        self.opened();
    }

    /// Whether it was there.
    pub(crate) fn close_settings(&mut self) -> bool {
        std::mem::take(&mut self.settings)
    }

    pub(super) fn draw_settings(&mut self, base: &mut Ui, ctx: &egui::Context) -> egui::Vec2 {
        let theme = retro_ui::theme::theme(ctx);
        let font = retro_ui::picker_font(ctx, SETTINGS_ROW_SIZE);
        let mut new = crate::settings::get();
        let size = dialog::frame(ctx, "Settings", |ui| {
            // The area it is in starts low, and would keep it so.
            let list = egui::ScrollArea::vertical().min_scrolled_height(LIST_HEIGHT).max_height(LIST_HEIGHT);
            // By default the first drag of all does nothing.
            let drag = egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Always, ..Default::default() };
            let list = list.auto_shrink(false).scroll_source(drag);
            list.show(ui, |ui| {
                settings_style(ui);
                player_toggles(&mut new).into_iter().for_each(|toggle| toggle_row(ui, toggle));
                self.toggles(&mut new).into_iter().for_each(|toggle| toggle_row(ui, toggle));
                brightness_row(ui, &mut new.room_brightness);
                render_rows(ui, &self.render_stats, &mut new);
            });
            let close = egui::RichText::new("Close").font(font).color(theme.picker.text);
            if ui.add(boxed(close, egui::vec2(0.0, SETTINGS_ROW_SIZE * 1.8))).clicked() {
                self.close_settings();
            }
        });
        if base.change_settings(new) {
            ctx.request_repaint();
        }
        size
    }
}
