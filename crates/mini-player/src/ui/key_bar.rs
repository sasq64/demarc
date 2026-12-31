//! The bar of keys over the emulator.

use super::*;

/// What a key bar button does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Option,
    Select,
    Start,
    F1,
    F3,
    F5,
    F7,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    MouseLeft,
    MouseRight,
    Tab,
    Esc,
    Space,
    Return,
    /// Toggles [`Ui::touch_input`].
    InputLock,
    /// The release's web page.
    Csdb,
    Disk,
    Reset,
    Pause,
    Warp,
    Prev,
    Next,
    Back,
    Stop,
    /// The heart left of the info text.
    Favorite,
}

/// The key bar's buttons.
pub(super) const ROWS: [&[Button]; 2] = {
    use Button::*;
    [
        &[F1, F3, F5, F7, Space, Return, InputLock, Csdb],
        &[Disk, Stop, Reset, Pause, Warp, Prev, Next, Back],
    ]
};

const AMIGA_ROWS: [&[Button]; 2] = {
    use Button::*;
    [
        &[
            MouseLeft, MouseRight, Tab, Esc, Space, Return, InputLock, Csdb,
        ],
        ROWS[1],
    ]
};

const DOS_ROWS: [&[Button]; 2] = {
    use Button::*;
    [&[Esc, Tab, F1, F3, Space, Return, InputLock, Csdb], ROWS[1]]
};

const ATARI_XL_ROWS: [&[Button]; 2] = {
    use Button::*;
    [
        &[Option, Select, Start, Esc, Space, Return, InputLock, Csdb],
        ROWS[1],
    ]
};

const SPECTRUM_ROWS: [&[Button]; 2] = {
    use Button::*;
    [
        &[
            Digit1, Digit2, Digit3, Digit4, Space, Return, InputLock, Csdb,
        ],
        ROWS[1],
    ]
};

pub(super) const BACK_COLOR: egui::Color32 = egui::Color32::from_rgb(0xff, 0xb8, 0x6c);
const WEB_COLOR: egui::Color32 = egui::Color32::from_rgb(0xa0, 0x80, 0xfc);

impl Button {
    /// Whether pressing it closes the key bar.
    pub fn closes_bar(self) -> bool {
        self == Button::Csdb || ROWS[1].contains(&self)
    }

    /// The key it holds down, if it is a key.
    pub fn key(self) -> Option<libretro::retro_key> {
        use libretro::*;
        Some(match self {
            Button::Option => RETROK_F2,
            Button::Select => RETROK_F3,
            Button::Start => RETROK_F4,
            Button::F1 => RETROK_F1,
            Button::F3 => RETROK_F3,
            Button::F5 => RETROK_F5,
            Button::F7 => RETROK_F7,
            Button::Digit1 => RETROK_1,
            Button::Digit2 => RETROK_2,
            Button::Digit3 => RETROK_3,
            Button::Digit4 => RETROK_4,
            Button::Space => RETROK_SPACE,
            Button::Return => RETROK_RETURN,
            Button::Esc => RETROK_ESCAPE,
            Button::Tab => RETROK_TAB,
            _ => return None,
        })
    }

    pub(super) fn label(self, paused: bool, mouse: bool) -> &'static str {
        match self {
            Button::Option => "Op",
            Button::Select => "Se",
            Button::Start => "St",
            Button::F1 => "F1",
            Button::F3 => "F3",
            Button::F5 => "F5",
            Button::F7 => "F7",
            Button::Digit1 => "1",
            Button::Digit2 => "2",
            Button::Digit3 => "3",
            Button::Digit4 => "4",
            Button::MouseLeft => "\u{f037d}L",
            Button::MouseRight => "\u{f037d}R",
            Button::Tab => "\u{f0312}",
            Button::Esc => "󱊷",
            Button::Space => "󱁐",
            Button::Return => "󰌑",
            Button::InputLock if mouse => "",
            Button::InputLock => "󰁁",
            Button::Csdb => "󰖟",
            Button::Back => "",
            Button::Stop => "",
            Button::Disk => "󰉉",
            Button::Reset => "󰜉",
            Button::Pause if paused => "",
            Button::Pause => "",
            Button::Warp => "",
            Button::Next => "",
            Button::Prev => "",
            Button::Favorite => HEART_OUTLINE,
        }
    }
}

const KEY_SIZE: f32 = 26.0;
impl Ui {
    pub(super) fn bar_visible(&self) -> bool {
        self.one_page || (self.keys_open && !self.is_open())
    }

    /// The key bar button at a physical position.
    pub fn key_at(&self, x: f64, y: f64) -> Option<Button> {
        if !self.bar_visible() || self.setup.is_some() {
            return None;
        }
        let scale = self.ctx.pixels_per_point();
        let pos = egui::pos2(x as f32 / scale, y as f32 / scale);
        let gap = self.ctx.global_style().spacing.item_spacing.x / 2.0;
        self.key_rects
            .iter()
            .find(|(_, r)| r.expand(gap).contains(pos))
            .map(|&(b, _)| b)
    }

    pub(super) fn draw_keys(&mut self, ctx: &egui::Context) {
        self.key_rects.clear();
        let gap = ctx.global_style().spacing.item_spacing.x;
        let order = if self.one_page {
            egui::Order::Tooltip
        } else {
            egui::Order::Middle
        };
        let area = egui::Area::new(egui::Id::new("key_bar")).order(order);
        let area = match self.bar_top {
            _ if self.one_page => area
                .pivot(egui::Align2::CENTER_BOTTOM)
                .constrain_to(ctx.viewport_rect())
                .fixed_pos(ctx.viewport_rect().center_bottom() - egui::vec2(0.0, gap)),
            Some(top) => area
                .pivot(egui::Align2::CENTER_TOP)
                .fixed_pos(egui::pos2(ctx.content_rect().center().x, top + gap)),
            None => area.anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -gap)),
        };
        area.show(ctx, |ui| {
            let key_bar = self.platform.info().key_bar;
            let rows = match key_bar {
                KeyBar::C64 => ROWS,
                KeyBar::Mouse => AMIGA_ROWS,
                KeyBar::Dos => DOS_ROWS,
                KeyBar::Spectrum => SPECTRUM_ROWS,
                KeyBar::AtariXl => ATARI_XL_ROWS,
            };
            let rows = if self.one_page { &rows[1..] } else { &rows[..] };
            for row in rows {
                let width = ctx.content_rect().width() / row.len() as f32 - gap;
                let size = egui::vec2(width, KEY_SIZE * 2.0);
                ui.horizontal(|ui| {
                    for &button in *row {
                        let mut text = egui::RichText::new(button.label(self.paused, key_bar == KeyBar::Mouse))
                            .font(retro_ui::picker_font(ctx, KEY_SIZE));
                        if button == Button::Back {
                            text = text.color(BACK_COLOR);
                        } else if button == Button::Csdb {
                            text = text.color(WEB_COLOR);
                        }
                        let widget = egui::Button::new(text)
                            .selected(
                                self.key_held == Some(button)
                                    || (button == Button::InputLock && self.touch_input),
                            )
                            .min_size(size);
                        self.key_rects.push((button, ui.add(widget).rect));
                    }
                });
            }
        });
    }

    /// Height of the key bar, in points, while it is open.
    pub fn key_bar_height(&self) -> f32 {
        if !self.bar_visible() {
            return 0.0;
        }
        let gap = self.ctx.global_style().spacing.item_spacing.x;
        let rect = self
            .key_rects
            .iter()
            .filter(|(b, _)| *b != Button::Favorite)
            .fold(egui::Rect::NOTHING, |a, (_, r)| a.union(*r));
        if rect.is_positive() {
            rect.height() + gap
        } else {
            0.0
        }
    }
}
