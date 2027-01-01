//! The pages and the settings that only the VR app has.

use std::path::PathBuf;

use crate::documents::library::Design;
use crate::settings::{MSAA, REFRESH_RATES, RESOLUTIONS, Settings, Setup, Shader, step};
use crate::ui::*;
pub(super) use dialog::{DIALOG_WIDTH, Dialog};
pub(super) use ssh::SshRequest;

mod create;
mod dialog;
mod ssh;

const BRIGHTNESS_STEP: i32 = 10;
const MAX_BRIGHTNESS: i32 = 150;

/// What a page asks of the app.
pub(super) enum PageRequest {
    Ssh(SshRequest),
    /// Make this, or change the one in the directory, or the floppy with the image, to it.
    Design(Option<PathBuf>, Design),
    EmptyTrash,
}

#[derive(Default)]
pub(super) struct VrPages {
    /// The page that connects a terminal, while that is open.
    ssh: Option<ssh::Form>,
    /// There is a terminal.
    pub(super) ssh_open: bool,
    /// What makes or changes a box or a holder, while that is open. Of this and `dialog` one is, in the room.
    create: Option<create::Form>,
    /// What is asked, until it is answered.
    dialog: Option<Dialog>,
    dialogs: dialog::Dialogs,
    /// How long the GPU takes, for the settings.
    pub(super) render_stats: String,
    pub(super) requests: Vec<PageRequest>,
}

impl VrPages {
    pub(super) fn is_open(&self) -> bool {
        self.has_ssh() || self.has_create() || self.has_dialog()
    }

    /// Whether one was open.
    pub(super) fn close(&mut self, ui: &mut Ui) -> bool {
        self.close_dialog() || self.close_ssh(ui) || self.close_create(ui)
    }
}

impl Pages for VrPages {
    fn draw(&mut self, ui: &mut Ui, ctx: &egui::Context) -> bool {
        let is_open = self.has_ssh();
        self.draw_ssh(ui, ctx);
        is_open
    }

    fn toggles<'a>(&self, settings: &'a mut Settings) -> Vec<Toggle<'a>> {
        vec![
            (&mut settings.black_frames, "Black Frame Insertion", "Sharper motion at 100 and 120 Hz, but darker"),
            (&mut settings.bright, "Brighter Picture", "Makes up for black frames, needs the CRT Filter"),
            (&mut settings.mixed_reality, "Mixed Reality", "Show the monitor in your own room"),
            (&mut settings.hand_tracking, "Hand Tracking", "Touch the phone and the keyboard with a finger"),
            (&mut settings.spatial_audio, "3D Audio", "The sound comes from the monitor"),
            (&mut settings.fine_shadows, "Fine Shadows", "Smoother edges of the shadows on the desk"),
        ]
    }

    fn rows(&mut self, ui: &mut Ui, list: &mut egui::Ui, settings: &mut Settings) {
        brightness_row(list, &mut settings.room_brightness);
        if button_row(list, "Change monitor", settings.monitor.name(), true) {
            ui.setup = Some(Setup::Monitor(settings.monitor));
        }
        if button_row(list, "Change setup", settings.keyboard.name(), true) {
            ui.setup = Some(Setup::Keyboard(settings.keyboard));
        }
        let sub = "Where you sit without Mixed Reality";
        let by = step_row(list, ["<", ">"], settings.location.name().into(), sub);
        settings.location = settings.location.step(by);
        render_rows(list, &self.render_stats, settings);
        if self.ssh_open {
            if button_row(list, "Disconnect", "Close the terminal", true) {
                self.requests.push(PageRequest::Ssh(SshRequest::Disconnect));
            }
        } else if button_row(list, "Connect", "Open an ssh terminal", true) {
            self.open_ssh();
        }
    }
}

/// A settings row with a button for each way to step the value: -1, 0 or 1.
fn step_row(ui: &mut egui::Ui, signs: [&str; 2], title: String, sub: &str) -> i32 {
    let theme = retro_ui::theme::theme(ui.ctx());
    let (text, info) = (theme.picker.text, theme.picker.info);
    let mut stepped = 0;
    let size = egui::vec2(ui.available_width(), SETTINGS_ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let font = retro_ui::picker_font(ui.ctx(), SETTINGS_ROW_SIZE);
    let sub_font = retro_ui::picker_font(ui.ctx(), SETTINGS_SUB_SIZE);
    let label = |s: String| egui::RichText::new(s).font(font.clone()).color(text);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(layout), |ui| {
        let button = egui::Vec2::splat(SETTINGS_ROW_SIZE * 1.8);
        let mut step = |ui: &mut egui::Ui, sign: &str, by: i32| {
            if ui.add(boxed(label(sign.into()), button)).clicked() {
                stepped = by;
            }
        };
        step(ui, signs[0], -1);
        step(ui, signs[1], 1);
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(label(title));
            ui.label(egui::RichText::new(sub).font(sub_font).color(info));
        });
    });
    stepped
}

fn brightness_row(ui: &mut egui::Ui, value: &mut i32) {
    let title = format!("Room Brightness {value}%");
    let by = step_row(ui, ["-", "+"], title, "Light on the monitor in mixed reality");
    *value = (*value + by * BRIGHTNESS_STEP).clamp(0, MAX_BRIGHTNESS);
}

/// How VR is drawn, and what that costs.
fn render_rows(ui: &mut egui::Ui, stats: &str, settings: &mut Settings) {
    let Settings { resolution, msaa, shader, refresh_rate, .. } = settings;
    let mut row = |title: String, sub: &str| step_row(ui, ["<", ">"], title, sub);
    let title = format!("Resolution {resolution}%");
    let by = row(title, if stats.is_empty() { "Of what the headset recommends" } else { stats });
    *resolution = step(&RESOLUTIONS, *resolution, by);
    let title = match *msaa {
        1 => "MSAA Off".to_owned(),
        samples => format!("MSAA {samples}x"),
    };
    let by = row(title, "Smooth edges");
    *msaa = step(&MSAA, *msaa, by);
    let by = row(format!("Shader {}", shader.name()), "Cheap has no highlights and no relief");
    *shader = step(&Shader::ALL, *shader, by);
    let title = match *refresh_rate {
        0 => "Refresh Rate Auto".to_owned(),
        rate => format!("Refresh Rate {rate} Hz"),
    };
    let by = row(title, "Auto fits what is running");
    *refresh_rate = step(&REFRESH_RATES, *refresh_rate, by);
}

#[cfg(test)]
#[path = "tests/pages_tests.rs"]
mod tests;
