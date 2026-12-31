//! The page that connects a terminal in VR.

use super::*;
use crate::ssh::{Target, public_key};

/// What the page asks of the base.
pub(in crate::player::vr) enum SshRequest {
    /// In a window that `floats`, or on the monitor.
    Connect { target: Target, password: String, floats: bool },
    Trust,
    Cancel,
    Disconnect,
}

pub(super) struct Form {
    target: String,
    password: String,
    /// Our key, for the server.
    key: String,
    state: State,
}

enum State {
    Edit { error: String },
    Connecting,
    /// The unknown host's fingerprint.
    Unknown(String),
}

/// The last target that was connected to.
fn target_file() -> std::path::PathBuf {
    crate::ssh::dir().join("target")
}

impl VrPages {
    pub(in crate::player::vr) fn has_ssh(&self) -> bool {
        self.ssh.is_some()
    }

    pub(in crate::player::vr) fn open_ssh(&mut self) {
        let (key, error) = match public_key(&crate::ssh::dir()) {
            Ok(key) => (key, String::new()),
            Err(e) => (String::new(), format!("{e:#}")),
        };
        self.ssh = Some(Form {
            target: std::fs::read_to_string(target_file()).unwrap_or_default(),
            password: String::new(),
            key,
            state: State::Edit { error },
        });
    }

    /// Whether the page was there.
    pub(in crate::player::vr) fn close_ssh(&mut self, ui: &mut Ui) -> bool {
        let Some(form) = self.ssh.take() else {
            return false;
        };
        ui.soft_keyboard = false;
        if !matches!(form.state, State::Edit { .. }) {
            self.requests.push(PageRequest::Ssh(SshRequest::Cancel));
        }
        true
    }

    pub(in crate::player::vr) fn ssh_unknown(&mut self, fingerprint: String) {
        if let Some(form) = &mut self.ssh {
            form.state = State::Unknown(fingerprint);
        }
    }

    pub(in crate::player::vr) fn ssh_failed(&mut self, error: String) {
        if let Some(form) = &mut self.ssh {
            form.state = State::Edit { error };
        }
    }

    /// The terminal is there.
    pub(in crate::player::vr) fn ssh_opened(&mut self, ui: &mut Ui) {
        self.ssh_open = true;
        self.ssh = None;
        ui.soft_keyboard = false;
        ui.close_settings();
    }

    pub(super) fn draw_ssh(&mut self, base: &mut Ui, ctx: &egui::Context) {
        let Some(mut form) = self.ssh.take() else {
            return;
        };
        let theme = retro_ui::theme::theme(ctx);
        let rect = ctx.viewport_rect();
        let text = |text: &str, size: f32, color: egui::Color32| {
            egui::RichText::new(text).font(retro_ui::picker_font(ctx, size)).color(color)
        };
        let (white, info) = (theme.picker.text, theme.picker.info);
        let row = |t: &str| text(t, SETTINGS_ROW_SIZE, white);
        let sub = |t: &str| text(t, SETTINGS_SUB_SIZE, info);
        let tall = egui::vec2(0.0, SETTINGS_ROW_SIZE * 1.8);
        let mut close = false;
        let mut typing = false;
        egui::Area::new(egui::Id::new("ssh"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                egui::Frame::new().fill(SETTINGS_FILL).inner_margin(16.0).show(ui, |ui| {
                    ui.set_width(rect.width() - 32.0);
                    ui.set_min_height(rect.height() - 32.0);
                    ui.spacing_mut().item_spacing.y = 10.0;
                    let title = format!("{BACK_ARROW}  Connect");
                    let title = egui::Label::new(text(&title, SETTINGS_TEXT_SIZE, white))
                        .selectable(false)
                        .sense(egui::Sense::click());
                    close = ui.add(title).clicked();
                    match &form.state {
                        State::Edit { error } => {
                            let font = retro_ui::picker_font(ctx, SETTINGS_ROW_SIZE);
                            let mut enter = false;
                            for (hint, value, secret) in [
                                ("user@host", &mut form.target, false),
                                ("password", &mut form.password, true),
                            ] {
                                let field = egui::TextEdit::singleline(value)
                                    .id(egui::Id::new(("ssh", hint)))
                                    .font(font.clone())
                                    .hint_text(hint)
                                    .password(secret)
                                    .desired_width(f32::INFINITY);
                                let field = ui.add(field);
                                typing |= field.has_focus();
                                enter |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            }
                            let error = error.clone();
                            let chosen = ui.horizontal(|ui| {
                                let window = ui.add(boxed(row("In a window"), tall)).clicked();
                                let monitor = ui.add(boxed(row("On the monitor"), tall)).clicked();
                                (window || enter || monitor).then_some(!monitor)
                            });
                            if let Some(floats) = chosen.inner {
                                form.state = match form.target.parse() {
                                    Ok(target) => {
                                        let _ = std::fs::write(target_file(), form.target.trim());
                                        let password = std::mem::take(&mut form.password);
                                        let connect = SshRequest::Connect { target, password, floats };
                                        self.requests.push(PageRequest::Ssh(connect));
                                        State::Connecting
                                    }
                                    Err(e) => State::Edit { error: format!("{e:#}") },
                                };
                            }
                            if !error.is_empty() {
                                ui.label(text(&error, SETTINGS_SUB_SIZE, ERROR_COLOR));
                            }
                            ui.label(sub("Without a password, add this to authorized_keys on the server:"));
                            ui.add(egui::Label::new(sub(&form.key)).wrap_mode(egui::TextWrapMode::Wrap));
                        }
                        State::Connecting => {
                            ui.label(sub("Connecting..."));
                        }
                        State::Unknown(fingerprint) => {
                            ui.label(sub("This host is not known. Its key is"));
                            ui.label(row(fingerprint));
                            if ui.add(boxed(row("Trust"), tall)).clicked() {
                                self.requests.push(PageRequest::Ssh(SshRequest::Trust));
                                form.state = State::Connecting;
                            }
                        }
                    }
                });
            });
        base.soft_keyboard = typing;
        self.ssh = Some(form);
        if close {
            self.close_ssh(base);
        }
    }
}
