//! The corner texts and the download counter: the app's own overlay, drawn over
//! the picture.

use std::{collections::HashMap, ops::Range, time::Duration};

use egui::Ui;

use crate::{HEADING_SIZE, MARGIN, hud_font, theme};

/// Multipliers on [`HEADING_SIZE`], one per corner HUD text, so each can be
/// sized on its own without touching [`egui::TextStyle::Heading`] elsewhere.
const TOP_LEFT_SCALE: f32 = 1.0;
const TOP_RIGHT_SCALE: f32 = 2.5;
const BOTTOM_LEFT_SCALE: f32 = 1.0;
const INFO_TEXT_SCALE: f32 = 1.0;

#[derive(Debug, Default, PartialEq, Eq, Hash, Clone, Copy)]
pub enum HudLocation {
    #[default]
    InfoText,
    BottomLeft,
    TopLeft,
    TopRight,
    Error,
    /// Left of the first line of [`HudLocation::InfoText`], shown only with it.
    Favorite,
}

#[derive(Default, Debug, Clone)]
struct HudText {
    text: String,
    duration: Range<f32>,
}

pub struct Hud {
    current_texts: HashMap<HudLocation, HudText>,
    scale: f32,
    /// On top of `scale`, for the error text.
    pub error_scale: f32,
    /// Instead of the theme's error colour.
    pub error_color: Option<egui::Color32>,
    /// Where [`HudLocation::InfoText`] goes instead of the screen's bottom right.
    pub info_place: Option<(egui::Rect, egui::Align2)>,
}

impl Default for Hud {
    fn default() -> Self {
        Self::scaled(1.0)
    }
}

const MIN_FIT_SIZE: f32 = 8.0;
const ERROR_AREA: &str = "overlay_error";

impl Hud {
    /// The layer the error text is drawn in.
    pub fn error_layer() -> egui::LayerId {
        egui::LayerId::new(egui::Order::Tooltip, egui::Id::new(ERROR_AREA))
    }

    /// A HUD whose corner texts are `scale` times the usual size.
    pub fn scaled(scale: f32) -> Self {
        Self {
            current_texts: HashMap::new(),
            scale,
            error_scale: 1.0,
            error_color: None,
            info_place: None,
        }
    }

    /// Shows `text` at `location` from `now + delay` for `duration`. `now` is
    /// on the same clock as the one handed to [`Hud::show`].
    pub fn set_text(
        &mut self,
        location: HudLocation,
        text: &str,
        now: f32,
        delay: Duration,
        duration: Duration,
    ) {
        // An empty text retires whatever is showing in that corner. The entry
        // is kept with its duration ended rather than dropped, because the
        // fade-out in `show` animates on the text's own id — remove the
        // entry and the text blinks out instead of fading.
        if text.is_empty() {
            if let Some(hud) = self.current_texts.get_mut(&location) {
                hud.duration.end = now;
            }
            return;
        }
        let start = now + delay.as_secs_f32();
        let stop = start + duration.as_secs_f32();
        self.current_texts.insert(
            location,
            HudText {
                text: text.to_owned(),
                duration: (start..stop),
            },
        );
    }

    /// Draws the corner texts, `download_bytes` left to download while there
    /// are any, and the recording time while recording. Returns where the
    /// info text is, if it is showing.
    pub fn show(
        &self,
        ctx: &egui::Context,
        now: f32,
        download_bytes: u64,
        recording: Option<Duration>,
    ) -> Option<egui::Rect> {
        let rect = ctx.content_rect().shrink2(MARGIN);
        let theme = theme(ctx);

        let info_rect = egui::Area::new(egui::Id::new("overlay"))
            .fixed_pos(rect.min)
            .constrain_to(ctx.viewport_rect())
            .order(egui::Order::Background)
            .show(ctx, |ui| {
                ui.set_min_size(rect.size());
                let mut info_line = None;
                let mut info_rect = None;
                for (text, corner, scale) in [
                    (HudLocation::TopLeft, egui::Align2::LEFT_TOP, TOP_LEFT_SCALE),
                    (
                        HudLocation::TopRight,
                        egui::Align2::RIGHT_TOP,
                        TOP_RIGHT_SCALE,
                    ),
                    (
                        HudLocation::BottomLeft,
                        egui::Align2::LEFT_BOTTOM,
                        BOTTOM_LEFT_SCALE,
                    ),
                    (
                        HudLocation::InfoText,
                        egui::Align2::RIGHT_BOTTOM,
                        INFO_TEXT_SCALE,
                    ),
                ] {
                    let (info, t) = self.fade(ctx, text, now);
                    if t > 0.0 {
                        let (rect, corner, wrap) = match self.info_place {
                            Some((place, corner)) if text == HudLocation::InfoText => {
                                (place, corner, place.width() / 2.0)
                            }
                            _ => (rect, corner, f32::INFINITY),
                        };
                        let quad =
                            egui::Rect::from_two_pos(corner.pos_in_rect(&rect), rect.center());
                        let layout = if corner.y() == egui::Align::Min {
                            egui::Layout::top_down(corner.x())
                        } else {
                            egui::Layout::bottom_up(corner.x())
                        };

                        let color = theme.hud.text.linear_multiply(t);

                        let shown = ui.scope_builder(
                            egui::UiBuilder::new().max_rect(quad).layout(layout),
                            |ui| {
                                let line = heading_with_shadow(
                                    ui,
                                    &info.text,
                                    HEADING_SIZE * scale * self.scale,
                                    color,
                                    corner.x(),
                                    wrap,
                                );
                                if text == HudLocation::InfoText {
                                    info_line = line;
                                }
                            },
                        );
                        if text == HudLocation::InfoText {
                            info_rect = Some(shown.response.rect);
                        }
                    }
                }
                let (info, t) = self.fade(ctx, HudLocation::Favorite, now);
                if t > 0.0
                    && let Some(line) = info_line
                {
                    let size = HEADING_SIZE * INFO_TEXT_SCALE * self.scale;
                    let galley = ui.painter().layout_no_wrap(
                        info.text,
                        hud_font(ctx, size),
                        egui::Color32::PLACEHOLDER,
                    );
                    let pos = line.left_center()
                        - egui::vec2(galley.size().x + size * 0.3, galley.size().y / 2.0);
                    paint_with_shadow(ui, pos, galley, size, theme.hud.favorite.linear_multiply(t));
                }
                info_rect
            })
            .inner;

        // Above the picker, which a failed load reopens over it in demarc.
        let (error, t) = self.fade(ctx, HudLocation::Error, now);
        if t > 0.0 {
            egui::Area::new(egui::Id::new(ERROR_AREA))
                .fixed_pos(rect.min)
                .constrain_to(ctx.viewport_rect())
                .order(egui::Order::Tooltip)
                .interactable(false)
                .show(ctx, |ui| {
                    ui.set_min_size(rect.size());
                    let size =
                        HEADING_SIZE * BOTTOM_LEFT_SCALE * 0.75 * self.scale * self.error_scale;
                    let (galley, size) = fit_galley(ui, &error.text, size, rect.size());
                    let offset = size * theme.hud.shadow_offset;
                    let pos = rect.left_bottom() - egui::vec2(0.0, galley.size().y + offset);
                    let color = self.error_color.unwrap_or(theme.hud.error);
                    paint_with_shadow(ui, pos, galley, size, color.linear_multiply(t));
                });
        }

        render_downloads(ctx, rect.min, download_bytes);
        if let Some(time) = recording {
            render_recording(ctx, rect.right_top(), time);
        }
        info_rect
    }

    /// The text at `location` and how far it is faded in.
    fn fade(&self, ctx: &egui::Context, location: HudLocation, now: f32) -> (HudText, f32) {
        let info = self
            .current_texts
            .get(&location)
            .cloned()
            .unwrap_or_default();
        let on = info.duration.contains(&now);
        let t = ctx.animate_bool_with_time(egui::Id::new(&info.text), on, 0.5);
        (info, t)
    }
}

/// Size of the download counter. Deliberately smaller than the corner HUD
/// texts: it is status, not a title.
const DOWNLOAD_SIZE: f32 = 32.0;

/// Draws how many bytes are left to download in the top-left corner, and
/// nothing at all while there are none.
fn render_downloads(ctx: &egui::Context, pos: egui::Pos2, bytes: u64) {
    let id = egui::Id::new("downloads");
    let t = ctx.animate_bool_with_time(id, bytes > 0, 1.0);
    if bytes == 0 || t < 0.5 {
        return;
    }
    let text = if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    };
    egui::Area::new(id)
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            heading_with_shadow(
                ui,
                format!("\u{f409} {text}").as_str(),
                DOWNLOAD_SIZE,
                theme(ctx).hud.download.linear_multiply((t - 0.5) * 2.0),
                egui::Align::Min,
                f32::INFINITY,
            );
        });
}

fn render_recording(ctx: &egui::Context, pos: egui::Pos2, time: Duration) {
    let secs = time.as_secs();
    let text = format!("{:02}:{:02}", secs / 60, secs % 60);
    let hud = theme(ctx).hud.clone();
    egui::Area::new(egui::Id::new("recording"))
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                heading_with_shadow(ui, "\u{f044a}", DOWNLOAD_SIZE, hud.record, egui::Align::Min, f32::INFINITY);
                heading_with_shadow(ui, &text, DOWNLOAD_SIZE, hud.download, egui::Align::Min, f32::INFINITY);
            });
        });
}

/// Draws `text` as a heading with a solid black copy of itself painted first,
/// offset down and to the right, so it stays readable over a bright emulator
/// picture. Laid out by hand rather than as two [`Ui::heading`] calls, which
/// would stack the shadow below the text instead of behind it.
///
/// `align` is the edge the individual lines line up on, so a multi-line text in
/// a right-hand corner reads flush against that corner rather than ragged.
/// Returns where the first line was drawn.
fn heading_with_shadow(
    ui: &mut Ui,
    text: &str,
    size: f32,
    color: egui::Color32,
    align: egui::Align,
    wrap: f32,
) -> Option<egui::Rect> {
    // Laid out uncoloured so the one galley can be painted twice, with
    // `Painter::galley` filling in a colour each time. A job rather than
    // `layout_no_wrap`, which has no say over `halign`.
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(hud_font(ui.ctx(), size), egui::Color32::PLACEHOLDER),
    );
    job.halign = align;
    job.wrap.max_width = wrap;
    let galley = ui.painter().layout_job(job);
    let offset = egui::Vec2::splat(size * theme(ui.ctx()).hud.shadow_offset);
    // The shadow is part of the text as far as the layout is concerned, so the
    // corner it is anchored in leaves room for it.
    let (rect, _) = ui.allocate_exact_size(galley.size() + offset, egui::Sense::hover());
    // `halign` puts the galley's origin on that same edge (x = 0 is the right
    // edge for `Align::Max`), so the box just allocated is mapped onto it by
    // cancelling out where the galley starts.
    let pos = rect.min - galley.rect.min.to_vec2();
    let first_line = galley
        .rows
        .first()
        .map(|row| row.rect_without_leading_space().translate(pos.to_vec2()));
    paint_with_shadow(ui, pos, galley, size, color);
    first_line
}

/// Lays out `text` wrapped to `space`, at `size` or as much smaller as it takes
/// to fit. Returns the size used; text too long even for [`MIN_FIT_SIZE`] is cut.
fn fit_galley(
    ui: &Ui,
    text: &str,
    mut size: f32,
    space: egui::Vec2,
) -> (std::sync::Arc<egui::Galley>, f32) {
    let text = text.trim_end();
    loop {
        let space = space - egui::Vec2::splat(size * theme(ui.ctx()).hud.shadow_offset);
        let font = hud_font(ui.ctx(), size);
        let mut job = egui::text::LayoutJob::simple(
            text.to_owned(),
            font,
            egui::Color32::PLACEHOLDER,
            space.x.max(1.0),
        );
        let galley = ui.painter().layout_job(job.clone());
        if galley.size().y <= space.y {
            return (galley, size);
        }
        if size <= MIN_FIT_SIZE {
            let rows = galley.rows.len() as f32 * space.y / galley.size().y;
            job.wrap.max_rows = (rows as usize).max(1);
            return (ui.painter().layout_job(job), size);
        }
        size = (size * 0.9).max(MIN_FIT_SIZE);
    }
}

fn paint_with_shadow(
    ui: &Ui,
    pos: egui::Pos2,
    galley: std::sync::Arc<egui::Galley>,
    size: f32,
    color: egui::Color32,
) {
    let hud = &theme(ui.ctx()).hud;
    let offset = egui::Vec2::splat(size * hud.shadow_offset);
    let shadow = hud.shadow.gamma_multiply_u8(color.a());
    ui.painter().galley(pos + offset, galley.clone(), shadow);
    ui.painter().galley(pos, galley, color);
}

#[cfg(test)]
#[path = "tests/hud_tests.rs"]
mod tests;
