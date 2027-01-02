//! The settings page, and the page that picks the machine shown.

use super::*;

/// A switch in the settings, its name and what it does.
pub type Toggle<'a> = (&'a mut bool, &'static str, &'static str);

pub const SETTINGS_TEXT_SIZE: f32 = 36.0;
pub const SETTINGS_ROW_SIZE: f32 = 28.0;
pub const SETTINGS_SUB_SIZE: f32 = 20.0;
pub const SETTINGS_ROW_HEIGHT: f32 = (SETTINGS_ROW_SIZE + SETTINGS_SUB_SIZE) * 1.3 + 16.0;
pub const SETTINGS_FILL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(28, 23, 34, 242);

/// How much of the UI the setup picker takes, from the top, in points.
pub const SETUP_HEIGHT: f32 = 160.0;

pub fn boxed(text: egui::RichText, min_size: egui::Vec2) -> egui::Button<'static> {
    egui::Button::new(text)
        .fill(egui::Color32::BLACK)
        .stroke(egui::Stroke::new(2.0, egui::Color32::WHITE))
        .corner_radius(6.0)
        .min_size(min_size)
}

/// The look of the rows of settings in `ui`.
pub fn settings_style(ui: &mut egui::Ui) {
    let widgets = &mut ui.visuals_mut().widgets;
    for w in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
        w.bg_fill = egui::Color32::BLACK;
        w.bg_stroke = egui::Stroke::new(2.0, egui::Color32::WHITE);
        w.fg_stroke = egui::Stroke::new(3.0, egui::Color32::WHITE);
    }
    // Or a drag on one would not scroll.
    ui.style_mut().interaction.selectable_labels = false;
    let spacing = ui.spacing_mut();
    spacing.icon_width = SETTINGS_ROW_SIZE;
    spacing.icon_width_inner = SETTINGS_ROW_SIZE * 0.6;
    spacing.item_spacing.y = 0.0;
}

/// What a row says under its title, as large as fits: a second line would be in the next row.
pub fn sub_label(ui: &mut egui::Ui, sub: &str) {
    let color = retro_ui::theme::theme(ui.ctx()).picker.info;
    let font = |size: f32| retro_ui::picker_font(ui.ctx(), size);
    let width = ui.painter().layout_no_wrap(sub.into(), font(SETTINGS_SUB_SIZE), color).size().x;
    let fits = ((ui.available_width() - 1.0) / width).min(1.0);
    let sub = egui::RichText::new(sub).font(font(SETTINGS_SUB_SIZE * fits)).color(color);
    ui.label(sub);
}

/// A row that is the target as a whole, drawn widgets included. Whether it was clicked.
fn tap_row(ui: &mut egui::Ui, id: &str, add: &mut dyn FnMut(&mut egui::Ui)) -> bool {
    let size = egui::vec2(ui.available_width(), SETTINGS_ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(layout), add);
    ui.interact(rect, ui.id().with(id), egui::Sense::click()).clicked()
}

pub fn toggle_row(ui: &mut egui::Ui, (value, label, sub): Toggle) {
    let theme = retro_ui::theme::theme(ui.ctx());
    let mut shown = *value;
    let clicked = tap_row(ui, label, &mut |ui| {
        let font = retro_ui::picker_font(ui.ctx(), SETTINGS_ROW_SIZE);
        let title = egui::RichText::new(label).font(font).color(theme.picker.text);
        ui.checkbox(&mut shown, "");
        ui.vertical(|ui| {
            ui.label(title);
            sub_label(ui, sub);
        });
    });
    if clicked {
        *value = !*value;
    }
}

/// The switches for which releases there are.
fn release_toggles(settings: &mut Settings) -> Vec<Toggle<'_>> {
    vec![
        (&mut settings.hide_ai, "Hide AI", "New releases with AI content will not be shown"),
        (&mut settings.autoplay, "Autoplay", "Go to next demo on song end or silence"),
    ]
}

/// The switches for how those are played.
pub fn player_toggles(settings: &mut Settings) -> Vec<Toggle<'_>> {
    vec![
        (&mut settings.crt, "CRT Filter", "Use Lottes CRT shader"),
        (&mut settings.fast_load, "Fast Load", "Use Retro Replay for loading"),
        (&mut settings.disk_sound, "Disk Sound", "Emulate disk loading sounds"),
    ]
}

/// A settings row with a button. Whether it was clicked.
pub fn button_row(ui: &mut egui::Ui, title: &str, sub: &str, enabled: bool) -> bool {
    let theme = retro_ui::theme::theme(ui.ctx());
    let colors = &theme.picker;
    let size = egui::vec2(ui.available_width(), SETTINGS_ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let row = egui::UiBuilder::new().max_rect(rect).layout(layout);
    ui.scope_builder(row, |ui| {
        let text = |text: &str, size: f32| {
            egui::RichText::new(text).font(retro_ui::picker_font(ui.ctx(), size))
        };
        let title = text(title, SETTINGS_ROW_SIZE).color(colors.text);
        let sub = text(sub, SETTINGS_SUB_SIZE).color(colors.info);
        let button = boxed(title, egui::vec2(0.0, SETTINGS_ROW_SIZE * 1.8));
        let clicked = ui.add_enabled(enabled, button).clicked();
        ui.add_space(12.0);
        ui.label(sub);
        clicked
    })
    .inner
}

impl Ui {
    pub fn has_settings(&self) -> bool {
        self.settings.page() == SETTINGS
    }

    pub fn close_settings(&mut self) {
        self.settings.go(Page::Picker, Instant::now());
    }

    pub fn open_settings(&mut self) {
        self.settings.go(SETTINGS, Instant::now());
    }

    pub(super) fn draw_settings(&mut self, ctx: &egui::Context, dx: f32, pages: &mut dyn Pages) {
        let id = egui::Id::new("settings");
        ctx.set_transform_layer(
            egui::LayerId::new(egui::Order::Foreground, id),
            egui::emath::TSTransform::from_translation(egui::vec2(dx, 0.0)),
        );
        let font = retro_ui::picker_font(ctx, SETTINGS_TEXT_SIZE);
        let rect = ctx.content_rect();
        let mut new = crate::settings::get();
        egui::Area::new(id)
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(SETTINGS_FILL)
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.set_width(rect.width() - 32.0);
                        ui.set_min_height(rect.height() - 32.0);
                        settings_style(ui);
                        let back = tap_row(ui, "back", &mut |ui| {
                            ui.label(
                                egui::RichText::new(format!("{BACK_ARROW}  Settings"))
                                    .font(font.clone()),
                            );
                        });
                        if back {
                            self.close_settings();
                        }
                        let list = egui::ScrollArea::vertical()
                            .max_height(rect.height() - 32.0 - SETTINGS_ROW_HEIGHT)
                            .auto_shrink(false);
                        list.show(ui, |ui| {
                            release_toggles(&mut new).into_iter().for_each(|toggle| toggle_row(ui, toggle));
                            player_toggles(&mut new).into_iter().for_each(|toggle| toggle_row(ui, toggle));
                            pages.toggles(&mut new).into_iter().for_each(|toggle| toggle_row(ui, toggle));
                            pages.rows(self, ui, &mut new);
                            if let Some(updated) = &self.db_updated {
                                let sub = match updated {
                                    _ if self.db_updating => "Updating...".to_owned(),
                                    Some(day) => format!("Last updated {day}"),
                                    None => "Not downloaded".to_owned(),
                                };
                                if button_row(ui, "Update databases", &sub, !self.db_updating) {
                                    self.request(UiRequest::UpdateDbs);
                                }
                            }
                        });
                    });
            });
        self.change_settings(new);
    }

    /// Have `new` be the settings. Whether they were others.
    pub fn change_settings(&mut self, new: Settings) -> bool {
        let old = crate::settings::get();
        if new != old {
            crate::settings::set(new);
        }
        if new.hide_ai != old.hide_ai {
            self.new_releases_dirty = true;
        }
        new != old
    }

    /// The name of what is shown, the arrows to the others, and OK to have that one.
    pub(super) fn draw_setup(&mut self, ctx: &egui::Context, shown: Setup) {
        self.key_rects.clear();
        let area = egui::Rect::from_min_size(
            ctx.content_rect().min,
            egui::vec2(ctx.content_rect().width(), SETUP_HEIGHT),
        );
        let text = |text: &str| {
            egui::RichText::new(text)
                .font(retro_ui::picker_font(ctx, SETTINGS_TEXT_SIZE))
                .color(egui::Color32::WHITE)
        };
        let side = egui::Vec2::splat(64.0);
        let row = area.shrink(8.0).with_max_y(area.min.y + 8.0 + side.y);
        let left = egui::Rect::from_min_size(row.min, side);
        let right = egui::Rect::from_min_size(row.right_top() - egui::vec2(side.x, 0.0), side);
        let ok = egui::vec2(140.0, side.y);
        let ok = egui::Rect::from_min_size(egui::pos2(row.center().x - ok.x / 2.0, row.max.y + 8.0), ok);
        egui::Area::new(egui::Id::new("setup"))
            .order(egui::Order::Foreground)
            .fixed_pos(area.min)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.allocate_rect(area, egui::Sense::hover());
                let place = row.shrink2(egui::vec2(side.x + 8.0, 0.0));
                let name = |size| {
                    let font = retro_ui::picker_font(ctx, size);
                    ui.painter().layout_no_wrap(shown.name().into(), font, egui::Color32::WHITE)
                };
                let width = name(SETTINGS_TEXT_SIZE).size().x;
                let name = name(SETTINGS_TEXT_SIZE * (place.width() / width).min(1.0));
                ui.put(place, egui::Label::new(name).selectable(false));
                for (rect, sign, by) in [(left, "<", -1), (right, ">", 1)] {
                    if ui.put(rect, boxed(text(sign), side)).clicked() {
                        self.setup = Some(shown.step(by));
                    }
                }
                if ui.put(ok, boxed(text("OK"), ok.size())).clicked() {
                    let mut settings = crate::settings::get();
                    match shown {
                        Setup::Monitor(monitor) => settings.monitor = monitor,
                        Setup::Keyboard(keyboard) => settings.keyboard = keyboard,
                    }
                    crate::settings::set(settings);
                    self.setup = None;
                }
            });
    }
}
