//! Media made while the app runs: a cassette, a floppy or a cartridge of `models/media`, in a
//! colour and with text on its label.

use std::path::Path;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use anyhow::{Context, Result};
use database::emu_file::EmuFile;
use glam::{Quat, Vec3};
use serde::Deserialize;

use super::objects::Object;
use crate::disks::Disk;
use crate::documents::library::{self, Design, Holder, LabelType, TextDirection, What};
use crate::drawing::{draw_line, line_length, with_levels};
use crate::platform::{Medium, Platform};

/// What a thing is, for what it goes on and in.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Cassette,
    Floppy525,
    Floppy35,
    Cartridge,
    /// Of magazines.
    Holder,
    /// Of 3.5" floppies.
    DiskBox35,
    /// Of 5.25" floppies.
    DiskBox525,
    /// A PDF or a comic, which is never `Made`. Its model has no file: see `book`.
    Document,
    /// A box of a game, and a 3D model that is in one. They are not `Made` either.
    GameBox,
    Prop,
    /// On the notice board, and not `Made`.
    Note,
}

impl Kind {
    /// The file in `models/packs`.
    pub(super) fn model(self) -> &'static str {
        match self {
            Self::Cassette => "cassette",
            Self::Floppy525 => "floppy525",
            Self::Floppy35 => "floppy35",
            Self::Cartridge => "cartridge",
            Self::Holder => "magholder",
            Self::DiskBox35 => "diskbox35",
            Self::DiskBox525 => "diskbox525",
            Self::Document => "document",
            Self::GameBox => "gamebox",
            Self::Prop => "prop",
            Self::Note => "note",
        }
    }

    /// Width and height of its label, in mm.
    fn label(self) -> (f32, f32) {
        match self {
            Self::Cassette => (89.0, 39.0),
            Self::Floppy525 => (101.6, 38.1),
            Self::Floppy35 => (70.0, 54.0),
            Self::Cartridge => (54.3, 13.2),
            Self::Holder => (50.0, 150.0),
            Self::DiskBox35 | Self::DiskBox525 => (80.0, 40.0),
            Self::Document | Self::GameBox | Self::Prop | Self::Note => unreachable!("it has no label"),
        }
    }

    /// The size of the picture on it.
    fn label_pixels(self) -> (u32, u32) {
        let (wide, high) = self.label();
        (LABEL_WIDTH, (LABEL_WIDTH as f32 * high / wide / 4.0).round() as u32 * 4)
    }

    /// How much of its label is written on, from the top: a cassette's hubs are under that.
    fn written(self) -> f32 {
        if matches!(self, Self::Cassette | Self::Holder) { 0.3 } else { 1.0 }
    }

    /// The top of its label is at the model's near end, away from the shutter.
    fn is_turned(self) -> bool {
        self == Self::Floppy35
    }

    /// Where along the desk its stack is.
    fn stack(self) -> f32 {
        if self == Self::Floppy35 { -0.42 } else { -0.6 }
    }

    /// How wide, thick and long it is, lying on its back.
    fn size(self) -> Vec3 {
        match self {
            Self::Cassette => Vec3::new(0.1004, 0.012, 0.0638),
            Self::Floppy525 => Vec3::new(0.13335, 0.0016, 0.13335),
            Self::Floppy35 => Vec3::new(0.09, 0.0036, 0.094),
            Self::Cartridge => Vec3::new(0.0685, 0.02, 0.089),
            Self::Holder => super::shelf::HOLDER,
            Self::DiskBox35 => super::shelf::BOX_35.size,
            Self::DiskBox525 => super::shelf::BOX_525.size,
            Self::Document | Self::GameBox | Self::Prop | Self::Note => unreachable!("each has its own"),
        }
    }
}

/// The picture on a label: sRGB with an alpha of 1, with all of its smaller copies.
pub(super) struct Label {
    pub(super) size: (u32, u32),
    pub(super) pixels: Vec<u8>,
}

const LABEL_WIDTH: u32 = 512;
const PAPER: [u8; 3] = [236, 232, 220];
const INK: [u8; 3] = [28, 28, 36];
/// Around the text, of the label's height.
const MARGIN: f32 = 0.09;
/// The size of the lines after the first, of its.
const SMALL: f32 = 0.62;
/// From one line to the next, of its size.
const LEADING: f32 = 1.12;
/// The bar on the left, of the label's width, and the one on top, of its height.
const BAR: (f32, f32) = (0.1, 0.16);
/// From one rule to the next, of the label's width.
const ROW: f32 = 0.12;
/// The rows of a ruled label whose text runs down it: the text is on the middle one.
const ROWS_DOWN: usize = 3;
/// How thick a rule is.
const RULE: u32 = 2;
/// What is left of a picture without its white margin is at least this much of it.
const TRIMMED: f32 = 0.75;

impl Label {
    /// `lines` in `font`, each as wide as fits: the first one larger on a blank label, one to a
    /// rule on the others, whose bar and rules are in `color` (sRGB).
    fn new(kind: Kind, style: LabelType, color: [u8; 3], font: &[u8], lines: &[String]) -> Result<Self> {
        let size = kind.label_pixels();
        Ok(Self::finish(kind, Self::draw(size, kind.written(), style, color, font, lines, false)?))
    }

    /// `line` from top to bottom, over the whole length of the label.
    fn down(kind: Kind, style: LabelType, color: [u8; 3], font: &[u8], line: String) -> Result<Self> {
        let (width, height) = kind.label_pixels();
        let lying = Self::draw((height, width), 1.0, style, color, font, &[line], true)?;
        let lying = image::RgbaImage::from_raw(height, width, lying).context("the label's size")?;
        Ok(Self::finish(kind, image::imageops::rotate90(&lying).into_raw()))
    }

    /// The picture of a label, to be turned clockwise if it `is_down`, when it has a single line.
    fn draw(
        (width, height): (u32, u32),
        written: f32,
        style: LabelType,
        color: [u8; 3],
        font: &[u8],
        lines: &[String],
        is_down: bool,
    ) -> Result<Vec<u8>> {
        let font = FontRef::try_from_slice(font)?;
        let mut pixels = PAPER
            .iter()
            .chain(&[255])
            .copied()
            .cycle()
            .take((width * height * 4) as usize)
            .collect::<Vec<_>>();
        let mut fill = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
            for at in ys.flat_map(|y| xs.clone().map(move |x| ((y * width + x) * 4) as usize)) {
                pixels[at..at + 3].copy_from_slice(&color);
            }
        };
        let (w, h) = (width as f32, height as f32 * written);
        // The left side is at the bottom until the label is turned, and the top on the left.
        let bottom = if is_down && style == LabelType::Vertical { (h * BAR.0) as u32 } else { 0 };
        fill(0..width, height - bottom..height);
        let (left, top) = match style {
            LabelType::Blank => (0, 0),
            LabelType::Vertical if is_down => (0, 0),
            LabelType::Horizontal if is_down => ((w * BAR.0) as u32, 0),
            LabelType::Vertical => ((w * BAR.0) as u32, 0),
            LabelType::Horizontal => (0, (h * BAR.1) as u32),
        };
        fill(0..left.max(width * top.min(1)), 0..top.max(height * left.min(1)));
        let margin = h * MARGIN;
        let room = (w - left as f32 - 2.0 * margin, h - top as f32 - 2.0 * margin);
        // Each line's size and where it goes: its top, or on a rule its baseline.
        let places: Vec<(f32, f32)> = if style == LabelType::Blank {
            let share = |i: usize| if i == 0 { 1.0 } else { SMALL };
            let shares: f32 = (0..lines.len()).map(share).sum();
            let first = room.1 / (shares * LEADING).max(1.0);
            let sizes = (0..lines.len()).map(|i| first * share(i));
            sizes
                .scan(margin, |at, size| {
                    *at += size * LEADING;
                    Some((size, *at - size * LEADING))
                })
                .collect()
        } else {
            let high = h - (top + bottom) as f32;
            let rows = match is_down {
                true => ROWS_DOWN,
                false => ((high / (w * ROW)).round() as usize).max(lines.len()).max(1),
            };
            let pitch = high / (rows as f32 + 0.4);
            let rule = |row: usize| top as f32 + pitch * row as f32;
            for y in (1..=rows).map(|row| rule(row) as u32) {
                fill(left..width, y..y + RULE);
            }
            let first = if is_down { ROWS_DOWN.div_ceil(2) } else { 1 };
            (first..first + lines.len()).map(|row| (pitch * 1.1, rule(row) - pitch * 0.1)).collect()
        };
        for (line, (size, at)) in lines.iter().zip(places) {
            let size = size * (room.0 / line_length(&font, line, size).max(1.0)).min(1.0);
            let scaled = font.as_scaled(PxScale::from(size));
            let base = match style {
                LabelType::Blank if is_down => (h - scaled.height()) / 2.0 + scaled.ascent(),
                LabelType::Blank => at + scaled.ascent(),
                _ => at,
            };
            draw_line(&font, line, size, (left as f32 + margin, base), (width, height), |x, y, cover| {
                let at = ((y * width + x) * 4) as usize;
                for (pixel, ink) in pixels[at..at + 3].iter_mut().zip(INK) {
                    *pixel = (*pixel as f32 + (ink as f32 - *pixel as f32) * cover) as u8;
                }
            });
        }
        Ok(pixels)
    }

    /// The picture in the file `path`, without its white margin, over all of the label.
    fn picture(kind: Kind, path: &Path) -> Result<Self> {
        let picture = image::ImageReader::open(path)?.with_guessed_format()?.decode()?;
        let mut picture = picture.into_rgba8();
        for pixel in picture.pixels_mut() {
            let alpha = pixel.0[3] as u32;
            pixel.0 = pixel.0.map(|v| ((v as u32 * alpha + 255 * (255 - alpha)) / 255) as u8);
            pixel.0[3] = 255;
        }
        let (x, y, w, h) = trimmed(&picture);
        let picture = image::imageops::crop_imm(&picture, x, y, w, h).to_image();
        let (width, height) = kind.label_pixels();
        let filter = image::imageops::FilterType::CatmullRom;
        Ok(Self::finish(kind, image::imageops::resize(&picture, width, height, filter).into_raw()))
    }

    fn finish(kind: Kind, mut pixels: Vec<u8>) -> Self {
        if kind.is_turned() {
            pixels.as_chunks_mut::<4>().0.reverse();
        }
        let (width, height) = kind.label_pixels();
        Self {
            size: (width, height),
            pixels: with_levels(pixels, width, height),
        }
    }
}

/// The part of `picture` inside its white margin, as x, y, width and height: all of it when it has
/// none, or when that would leave little.
fn trimmed(picture: &image::RgbaImage) -> (u32, u32, u32, u32) {
    let (width, height) = picture.dimensions();
    let (mut min, mut max) = ((width, height), (0, 0));
    for (x, y, pixel) in picture.enumerate_pixels() {
        if pixel.0[..3].iter().any(|v| *v < 240) {
            min = (min.0.min(x), min.1.min(y));
            max = (max.0.max(x + 1), max.1.max(y + 1));
        }
    }
    let (w, h) = (max.0.saturating_sub(min.0), max.1.saturating_sub(min.1));
    if (w as f32) < width as f32 * TRIMMED || (h as f32) < height as f32 * TRIMMED {
        return (0, 0, width, height);
    }
    (min.0, min.1, w, h)
}

/// What labels are written in. Each has all digits.
const HANDS: [&[u8]; 3] = [
    include_bytes!("../../../models/media/fonts/mads-scrawl.ttf"),
    include_bytes!("../../../models/media/fonts/mononoki.ttf"),
    include_bytes!("../../../models/media/fonts/scribeedoo.ttf"),
];

/// What the `font`th of `library::FONTS` is.
pub(super) fn font(font: usize) -> &'static [u8] {
    font.checked_sub(1).and_then(|hand| HANDS.get(hand)).map_or(crate::FONT, |font| *font)
}

/// The `pick`th of `HANDS` that has every letter of `lines`, or the UI's font when none does, by
/// its place in `library::FONTS`.
pub(super) fn hand(lines: &[&str], pick: usize) -> usize {
    let writes = |&i: &usize| {
        let Ok(font) = FontRef::try_from_slice(font(i)) else {
            return false;
        };
        lines.iter().flat_map(|line| line.chars()).all(|c| font.glyph_id(c).0 != 0)
    };
    let able: Vec<_> = (1..=HANDS.len()).filter(writes).collect();
    able.get(pick % able.len().max(1)).copied().unwrap_or(0)
}

/// What a 3.5" floppy or a cassette is made of, sRGB.
const PLASTICS: [[u8; 3]; 5] = [[40, 70, 150], [120, 120, 125], [25, 25, 28], [170, 35, 35], [205, 170, 40]];

/// What a label's bar and rules are printed in, sRGB.
const PRINTS: [[u8; 3]; 5] = [[200, 45, 40], [45, 85, 180], [50, 140, 75], [130, 70, 150], [235, 140, 30]];

/// What a holder is made of, sRGB.
pub(super) fn holder_color(holder: &Holder) -> [u8; 3] {
    let name = holder.dir.file_name().unwrap_or_default().as_encoded_bytes();
    holder.color.unwrap_or(PLASTICS[crc32fast::hash(name) as usize % PLASTICS.len()])
}

/// How the label of `holder` is printed: its type, colour (sRGB) and font.
fn print(holder: &Holder) -> (LabelType, [u8; 3], &'static [u8]) {
    (holder.label_type, holder.label_color.unwrap_or(PRINTS[0]), font(holder.font))
}

/// What `file` comes on.
fn comes_on(file: &EmuFile) -> Kind {
    match Platform::of(file).info().medium {
        Medium::Floppy525 => Kind::Floppy525,
        Medium::Floppy35 => Kind::Floppy35,
        Medium::Cassette => Kind::Cassette,
    }
}

/// What is needed to put one in the room.
pub(super) struct Made {
    pub(super) kind: Kind,
    /// Of its plastic, linear. The 5.25" floppy has none: it is always black.
    pub(super) color: Vec3,
    pub(super) label: Label,
    pub(super) medium: Option<Disk>,
}

impl Made {
    /// A `kind` in `color` (sRGB), with `lines` in `font`, a TrueType file, on a label of
    /// `label` printed in `label_color` (sRGB).
    pub(super) fn new(
        kind: Kind,
        color: [u8; 3],
        label: LabelType,
        label_color: [u8; 3],
        font: &[u8],
        lines: &[String],
    ) -> Result<Self> {
        Ok(Self::with(kind, color, Label::new(kind, label, label_color, font, lines)?))
    }

    fn with(kind: Kind, color: [u8; 3], label: Label) -> Self {
        let linear = |v: u8| (v as f32 / 255.0).powf(2.2);
        Self { kind, color: Vec3::from_array(color.map(linear)), label, medium: None }
    }

    /// A cartridge with `text` on it.
    pub(super) fn cartridge(text: &str) -> Result<Self> {
        Self::new(Kind::Cartridge, [45, 45, 48], LabelType::Blank, [0; 3], crate::FONT, &[text.to_owned()])
    }

    /// A magazine holder with its label running down it, or with a word on each line.
    pub(super) fn holder(holder: &Holder) -> Result<Self> {
        let (kind, color) = (Kind::Holder, holder_color(holder));
        let words: Vec<_> = holder.label.split_whitespace().map(String::from).collect();
        let (style, ink, font) = print(holder);
        let label = match holder.text_direction {
            TextDirection::Down => Label::down(kind, style, ink, font, words.join(" "))?,
            TextDirection::Across => Label::new(kind, style, ink, font, &words)?,
        };
        Ok(Self::with(kind, color, label))
    }

    /// A disk box with its label on one line.
    pub(super) fn disk_box(holder: &Holder, own: &super::shelf::BoxModel) -> Result<Self> {
        let (style, ink, font) = print(holder);
        Self::new(own.kind, holder.color.unwrap_or([255; 3]), style, ink, font, &[holder.label.clone()])
    }

    /// Whether what `of` makes goes in such a disk box.
    pub(super) fn fits_box(disk: &Disk, own: &super::shelf::BoxModel) -> bool {
        comes_on(&disk.file) == own.takes
    }

    /// How `disk` looks: what the user chose, and by its release for the rest. On a ruled label is the
    /// title and who made it, written by one of `HANDS`.
    pub(super) fn design(disk: &Disk) -> Design {
        let info = &disk.file.game_info;
        let look = disk.look as usize;
        let kind = comes_on(&disk.file);
        let tape = kind == Kind::Cassette;
        let print = &disk.print;
        let rgb = |color: &Option<String>| library::rgb(color.as_ref()?, &disk.image);
        let color = match kind {
            Kind::Floppy525 => [0; 3],
            _ => rgb(&print.color).unwrap_or(PLASTICS[(look >> 8) % PLASTICS.len()]),
        };
        let label_type = print.label_type.unwrap_or(match (look >> 16) % 2 {
            1 if !tape => LabelType::Horizontal,
            _ => LabelType::Vertical,
        });
        let text = print.label.clone().unwrap_or_else(|| {
            let number = disk.numbers();
            // A tape has room for two.
            let lines = if tape {
                [format!("{} {number}", info.title).trim().to_owned(), info.group.to_owned(), String::new()]
            } else {
                [info.title.to_owned(), info.group.to_owned(), number]
            };
            lines.into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
        });
        let font = print.font.as_ref().and_then(|name| library::font(name));
        Design {
            what: What::Medium(kind),
            color,
            label_type,
            label_color: rgb(&print.label_color).unwrap_or(PRINTS[(look >> 24) % PRINTS.len()]),
            font: font.unwrap_or_else(|| hand(&text.lines().collect::<Vec<_>>(), look)),
            text,
            ..Design::default()
        }
    }

    /// `disk` with its `design`. A picture for its label goes before all but a label that the user chose.
    pub(super) fn of(disk: &Disk) -> Result<Self> {
        let (kind, design) = (comes_on(&disk.file), Self::design(disk));
        let lines: Vec<_> = design.text.lines().map(String::from).collect();
        let Design { color, label_type, label_color, .. } = design;
        let mut made = Self::new(kind, color, label_type, label_color, font(design.font), &lines)?;
        if let Some(path) = disk.label.as_ref().filter(|_| !disk.print.has_label()) {
            match Label::picture(kind, path) {
                Ok(picture) => made.label = picture,
                Err(e) => tracing::warn!("{}: {e:#}", path.display()),
            }
        }
        Ok(Self { medium: Some(disk.clone()), ..made })
    }

    /// The thing itself, on top of `count` of its kind: it starts on the desk, its label to the seat.
    pub(super) fn object(&self, count: usize) -> &'static Object {
        let size = self.kind.size();
        let at = Vec3::new(self.kind.stack(), super::scene::DESK + count as f32 * size.y, -0.58);
        let turn = Quat::from_rotation_y(if self.kind.is_turned() { std::f32::consts::PI } else { 0.0 });
        let half = Vec3::new(size.x, 0.0, size.z) / 2.0;
        // The same at the next start, as its place is kept by it.
        let id = match &self.medium {
            Some(disk) => format!("{}-{}", Object::MADE, disk.name),
            None => format!("{}{count}", Object::MADE),
        };
        Box::leak(Box::new(Object::made(id, self.kind, at, turn, -half, half.with_y(size.y))))
    }
}

#[cfg(test)]
#[path = "tests/made_tests.rs"]
mod tests;
