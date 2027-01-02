//! The dialog that makes a disk box or a magazine holder in VR, or changes one or a floppy.

use super::*;
use crate::documents::library::{FONTS, LabelType, TextDirection, What};
use crate::made::Kind;

/// What a thing can be made of, sRGB: the first is a box's own colour.
const COLORS: [[u8; 3]; 7] =
    [[255; 3], [40, 70, 150], [120, 120, 125], [25, 25, 28], [170, 35, 35], [205, 170, 40], [50, 120, 70]];
/// What a label can be printed in.
const INKS: [[u8; 3]; 6] =
    [[28, 28, 36], [200, 45, 40], [45, 85, 180], [50, 140, 75], [130, 70, 150], [235, 140, 30]];
const SWATCH: f32 = 44.0;

pub(super) struct Form {
    /// The directory of the one that is changed, or the image of a floppy.
    path: Option<PathBuf>,
    design: Design,
}

impl Default for Design {
    fn default() -> Self {
        Self {
            what: What::Box35,
            color: COLORS[0],
            label_type: LabelType::Blank,
            label_color: INKS[0],
            text_direction: TextDirection::Down,
            text: String::new(),
            font: 0,
        }
    }
}

/// A row of colours to choose from, with `chosen` among them.
fn swatches(ui: &mut egui::Ui, all: &[[u8; 3]], chosen: &mut [u8; 3]) {
    ui.horizontal_wrapped(|ui| {
        let own = (!all.contains(chosen)).then_some(*chosen);
        for color in all.iter().copied().chain(own) {
            let (rect, swatch) = ui.allocate_exact_size(egui::Vec2::splat(SWATCH), egui::Sense::click());
            let stroke = match color == *chosen {
                true => egui::Stroke::new(4.0, egui::Color32::WHITE),
                false => egui::Stroke::new(1.0, egui::Color32::GRAY),
            };
            let fill = egui::Color32::from_rgb(color[0], color[1], color[2]);
            ui.painter().rect(rect.shrink(4.0), 6.0, fill, stroke, egui::StrokeKind::Inside);
            if swatch.clicked() {
                *chosen = color;
            }
        }
    });
}

impl VrPages {
    pub(crate) fn has_create(&self) -> bool {
        self.create.is_some()
    }

    /// Ask what to make, or how the one of `path` is to be.
    pub(crate) fn open_create(&mut self, path: Option<PathBuf>, design: Design) {
        self.close_dialog();
        self.close_settings();
        self.create = Some(Form { path, design });
        self.opened();
    }

    /// Whether it was there.
    pub(crate) fn close_create(&mut self, ui: &mut Ui) -> bool {
        if self.create.is_some() {
            self.stop_typing(ui);
        }
        self.create.take().is_some()
    }

    pub(super) fn draw_create(&mut self, base: &mut Ui, ctx: &egui::Context) -> egui::Vec2 {
        let Some(mut form) = self.create.take() else {
            return egui::Vec2::ZERO;
        };
        let theme = retro_ui::theme::theme(ctx);
        let text = |text: &str, size: f32, color: egui::Color32| {
            egui::RichText::new(text).font(retro_ui::picker_font(ctx, size)).color(color)
        };
        let (white, info) = (theme.picker.text, theme.picker.info);
        let row = |t: &str| text(t, SETTINGS_ROW_SIZE, white);
        let sub = |t: &str| text(t, SETTINGS_SUB_SIZE, info);
        let tall = egui::vec2(0.0, SETTINGS_ROW_SIZE * 1.8);
        let choice = |t: &str, on: bool| match on {
            true => boxed(text(t, SETTINGS_ROW_SIZE, egui::Color32::BLACK), tall).fill(egui::Color32::WHITE),
            false => boxed(row(t), tall),
        };
        let is_new = form.path.is_none();
        let action = if is_new { "Create" } else { "Change" };
        let design = &mut form.design;
        let is_medium = matches!(design.what, What::Medium(_));
        let (mut close, mut done, mut typing) = (false, false, false);
        let size = dialog::frame(ctx, action, |ui| {
            if !is_medium {
                ui.label(sub("What"));
                ui.horizontal_wrapped(|ui| {
                    for what in What::ALL {
                        let button = choice(what.name(), design.what == what);
                        if ui.add_enabled(is_new, button).clicked() {
                            design.what = what;
                        }
                    }
                });
            }
            // Those are always black.
            if design.what != What::Medium(Kind::Floppy525) {
                ui.label(sub("Color"));
                swatches(ui, &COLORS, &mut design.color);
            }
            ui.label(sub("Label Type"));
            ui.horizontal_wrapped(|ui| {
                for kind in LabelType::ALL {
                    if ui.add(choice(kind.name(), design.label_type == kind)).clicked() {
                        design.label_type = kind;
                    }
                }
            });
            ui.label(sub("Label Color"));
            swatches(ui, &INKS, &mut design.label_color);
            ui.label(sub("Label Text"));
            let field = match is_medium {
                true => egui::TextEdit::multiline(&mut design.text).desired_rows(3),
                false => egui::TextEdit::singleline(&mut design.text),
            };
            let field = field
                .id(egui::Id::new("create text"))
                .font(retro_ui::picker_font(ctx, SETTINGS_ROW_SIZE))
                .desired_width(f32::INFINITY);
            typing = ui.add(field).has_focus();
            if !is_medium {
                // Always there, or the rest would move under the beam.
                ui.add_enabled_ui(design.what == What::Holder, |ui| {
                    ui.label(sub("Text Direction"));
                    ui.horizontal_wrapped(|ui| {
                        for direction in TextDirection::ALL {
                            let button = choice(direction.name(), design.text_direction == direction);
                            if ui.add(button).clicked() {
                                design.text_direction = direction;
                            }
                        }
                    });
                });
            }
            ui.label(sub("Font"));
            ui.horizontal_wrapped(|ui| {
                for (i, name) in FONTS.iter().enumerate() {
                    if ui.add(choice(name, design.font == i)).clicked() {
                        design.font = i;
                    }
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                done = ui.add(boxed(row(action), tall)).clicked();
                close = ui.add(boxed(row("Cancel"), tall)).clicked();
            });
        });
        self.set_typing(base, typing);
        if done {
            self.requests.push(PageRequest::Design(form.path.take(), form.design.clone()));
        }
        self.create = Some(form);
        if close || done {
            self.close_create(base);
        }
        size
    }
}
