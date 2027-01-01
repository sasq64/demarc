//! What is printed on the spine of a book.

use std::path::Path;

use ab_glyph::{Font, FontArc, ScaleFont};
use anyhow::{Context, Result, ensure};
use egui::Color32;
use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use serde::Deserialize;

use super::Picture;
use super::art::Side;
use crate::drawing::{draw_line, line_length, with_levels};

/// How much of the spine's width a line of text has, and at most of its length.
const LINE: f32 = 0.8;
const LONGEST: f32 = 0.92;

/// The `spine` of a section of `layout.toml`. Colours are as "#rrggbb".
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Spine {
    /// As the front's edge there without one.
    bg_color: Option<String>,
    text: Option<Text>,
    text_color: Option<String>,
    /// How high a line is at most, of the spine's width.
    text_size: Option<f32>,
    /// A file, seen from the Local folder.
    font: Option<String>,
    /// The left, top, width and height of parts of the front, of 1, in place of a text.
    front_rects: Vec<[f32; 4]>,
    /// Rows of such parts, from the front's side to the back's.
    front_rows: Vec<Vec<[f32; 4]>>,
}

/// One text in the middle, or several from one end to the other.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
enum Text {
    One(String),
    Parts(Vec<String>),
}

pub(super) fn color(text: &str) -> Result<Rgba<u8>> {
    let color = Color32::from_hex(text).ok().with_context(|| format!("no color: {text}"))?;
    Ok(Rgba([color.r(), color.g(), color.b(), 255]))
}

impl Spine {
    pub(super) fn check(&self) -> Result<()> {
        for text in [&self.bg_color, &self.text_color].into_iter().flatten() {
            color(text)?;
        }
        ensure!(self.text_size.is_none_or(f32::is_finite), "spine: not a number");
        let kinds = [self.text.is_some(), !self.front_rects.is_empty(), !self.front_rows.is_empty()];
        ensure!(kinds.iter().filter(|&&is| is).count() < 2, "spine: only one of text, front_rects and front_rows");
        for rect in self.rows().flatten() {
            let [x, y, w, h] = *rect;
            let is_inside = x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0 && x + w <= 1.001 && y + h <= 1.001;
            ensure!(is_inside, "spine: not on the front: {rect:?}");
        }
        Ok(())
    }

    /// The spine as it is on a shelf, with the front to the right, for a book this thick, of its height.
    pub(super) fn picture(&self, dir: &Path, front: &Picture, thick: f32) -> Option<Picture> {
        if *self == Self::default() {
            return None;
        }
        let (width, height) = front.size;
        let pixels = front.pixels[..(width * height * 4) as usize].to_vec();
        let front = RgbaImage::from_raw(width, height, pixels)?;
        // Lying, with the front up.
        let size = (height, ((height as f32 * thick).round() as u32).max(1));
        let spine = imageops::rotate90(&self.draw(dir, &front, size, edge(&front, Side::Left)));
        let size = spine.dimensions();
        let pixels = with_levels(spine.into_raw(), size.0, size.1);
        Some(Picture { size, pixels })
    }

    /// It in that size, its text from left to right, on `back` unless it has a colour.
    pub(super) fn draw(&self, dir: &Path, front: &RgbaImage, size: (u32, u32), back: Rgba<u8>) -> RgbaImage {
        let own = |text: &Option<String>| text.as_deref().and_then(|text| color(text).ok());
        let back = own(&self.bg_color).unwrap_or(back);
        let mut spine = RgbaImage::from_pixel(size.0, size.1, back);
        if let Some(text) = &self.text {
            let is_light = back.0[..3].iter().map(|&v| v as u32).sum::<u32>() > 3 * 128;
            let ink = own(&self.text_color).unwrap_or(Rgba(if is_light { [0, 0, 0, 255] } else { [255; 4] }));
            let parts = match text {
                Text::One(text) => std::slice::from_ref(text),
                Text::Parts(parts) => parts,
            };
            let line = self.text_size.map_or(LINE, |size| size.clamp(0.05, 1.0));
            write(&mut spine, parts, line, &self.font(dir), ink);
        }
        self.copy(&mut spine, front);
        spine
    }

    fn font(&self, dir: &Path) -> FontArc {
        let load = |name: &String| {
            let font = std::fs::read(dir.join(name)).map_err(anyhow::Error::from);
            let font = font.and_then(|font| Ok(FontArc::try_from_vec(font)?));
            font.inspect_err(|e| tracing::warn!("{name}: {e:#}")).ok()
        };
        let own = self.font.as_ref().and_then(load);
        own.unwrap_or_else(|| FontArc::try_from_slice(crate::FONT).expect("our own font"))
    }

    fn rows(&self) -> impl Iterator<Item = &[[f32; 4]]> {
        let one = std::iter::once(&self.front_rects);
        one.chain(&self.front_rows).map(Vec::as_slice).filter(|row| !row.is_empty())
    }

    /// The rows under each other, as high as the spine is thick or as they fit in its length.
    fn copy(&self, spine: &mut RgbaImage, front: &RgbaImage) {
        let (width, height) = (front.width() as f32, front.height() as f32);
        let shape = |[_, _, w, h]: &[f32; 4]| w * width / (h * height);
        let long = |row: &[[f32; 4]]| row.iter().map(shape).sum::<f32>();
        // On the front. The parts of a row get the same height.
        let high = |row: &[[f32; 4]]| row.iter().map(|rect| rect[3]).fold(0.0, f32::max);
        let all: f32 = self.rows().map(high).sum();
        let longest = self.rows().map(|row| high(row) * long(row)).fold(0.0, f32::max);
        let scale = (spine.height() as f32 / all).min(spine.width() as f32 / longest);
        let mut top = (spine.height() as f32 - scale * all) / 2.0;
        for row in self.rows() {
            let high = scale * high(row);
            let mut left = (spine.width() as f32 - high * long(row)) / 2.0;
            for rect in row {
                let [x, y, w, h] = *rect;
                let pixels = |v: f32| (v.round() as u32).max(1);
                let (x, y) = ((x * width).round() as u32, (y * height).round() as u32);
                let part = imageops::crop_imm(front, x, y, pixels(w * width), pixels(h * height)).to_image();
                let right = left + high * shape(rect);
                let wide = pixels(right.round() - left.round());
                let part = imageops::resize(&part, wide, pixels(high), FilterType::CatmullRom);
                imageops::replace(spine, &part, left.round() as i64, top.round() as i64);
                left = right;
            }
            top += high;
        }
    }
}

/// The colour of the front at that side of it, the left one for the back.
pub(super) fn edge(front: &RgbaImage, side: Side) -> Rgba<u8> {
    let (width, height) = front.dimensions();
    let (x, y) = (width / 100, height / 100);
    let is_across = matches!(side, Side::Top | Side::Bottom);
    let count = if is_across { width } else { height };
    let sum = (0..count).fold([0; 3], |sum: [u32; 3], i| {
        let (x, y) = match side {
            Side::Top => (i, y),
            Side::Bottom => (i, height - 1 - y),
            Side::Right => (width - 1 - x, i),
            _ => (x, i),
        };
        let own = front.get_pixel(x, y).0;
        [0, 1, 2].map(|i| sum[i] + own[i] as u32)
    });
    let [r, g, b] = sum.map(|v| (v / count) as u8);
    Rgba([r, g, b, 255])
}

/// `parts` as large as they fit: one in the middle, more from one end to the other.
fn write(spine: &mut RgbaImage, parts: &[String], line: f32, font: &FontArc, ink: Rgba<u8>) {
    let (width, height) = (spine.width() as f32, spine.height() as f32);
    let scale = line * height;
    let scale = scale * (LONGEST * width / line_length(font, &parts.join("  "), scale).max(1.0)).min(1.0);
    let scaled = font.as_scaled(scale);
    let base = (height + scaled.ascent() + scaled.descent()) / 2.0;
    let long: f32 = parts.iter().map(|part| line_length(font, part, scale)).sum();
    let (mut left, gap) = match parts.len() {
        0 | 1 => ((width - long) / 2.0, 0.0),
        count => ((1.0 - LONGEST) / 2.0 * width, (LONGEST * width - long) / (count - 1) as f32),
    };
    for part in parts {
        draw_line(font, part, scale, (left, base), spine.dimensions(), |x, y, cover| {
            for (own, ink) in spine.get_pixel_mut(x, y).0.iter_mut().zip(ink.0) {
                *own = (*own as f32 + (ink as f32 - *own as f32) * cover).round() as u8;
            }
        });
        left += line_length(font, part, scale) + gap;
    }
}

#[cfg(test)]
#[path = "../tests/spine_tests.rs"]
mod tests;
