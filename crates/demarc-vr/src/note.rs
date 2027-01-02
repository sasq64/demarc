//! The post-it notes on the notice board.

use ab_glyph::{Font, FontRef, ScaleFont};
use anyhow::{Context, Result};
use glam::{Quat, Vec2, Vec3};

use super::book::Shape;
use super::objects::Bounds;
use super::panel::Pose;
use crate::documents::Picture;
use crate::drawing::{draw_line, line_length, with_levels};
use crate::made;

/// A note's side.
const SIZE: f32 = 0.076;
/// From one to the next, at least.
const STEP: f32 = 0.1;
/// How far off the cork its glued edge is, and its lower one.
const GLUED: f32 = 0.0008;
const LIFTED: f32 = 0.006;
const ROWS: usize = 6;
/// How far one is out of its row, and turned, at most.
const ASKEW: f32 = 0.005;
const TILT: f32 = 0.05;

const PIXELS: u32 = 256;
const PAPER: [f32; 3] = [252.0, 232.0, 108.0];
const INK: [f32; 3] = [34.0, 36.0, 60.0];
const MARGIN: f32 = 14.0;
/// The size of its text, and how small that gets for more of it.
const TEXT: (f32, f32) = (96.0, 16.0);

/// What a click on a note does.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(super) enum Click {
    Settings,
    Import,
}

/// What a ray hits one by.
pub(super) fn bounds() -> Bounds {
    let half = Vec3::new(SIZE, SIZE, 0.0) / 2.0;
    Bounds { min: -half, max: half.with_z(LIFTED) }
}

/// Where the `n`th note is on the `cork`, from the upper left one on. None when that is full.
pub(super) fn place(cork: &Bounds, n: usize) -> Option<Pose> {
    let size = (cork.max - cork.min).truncate();
    let count = (size / STEP).floor().as_usizevec2();
    if n >= count.x * count.y {
        return None;
    }
    let step = size / count.as_vec2();
    let at = (glam::USizeVec2::new(n % count.x, n / count.x).as_vec2() + 0.5) * step;
    let hash = crc32fast::hash(&(n as u32).to_le_bytes());
    let askew = |shift: u32| (hash >> shift & 0xff) as f32 / 127.5 - 1.0;
    let position = Vec3::new(cork.min.x + at.x, cork.max.y - at.y, cork.max.z);
    Some(Pose {
        position: position + Vec3::new(askew(0), askew(8), 0.0) * ASKEW,
        rotation: Quat::from_rotation_z(askew(16) * TILT),
        scale: 1.0,
    })
}

/// It faces +Z, its middle over 0, and bends away from the cork further down.
pub(super) fn shape() -> Shape {
    let mut shape = Shape::with_gloss(0.0);
    for row in 0..=ROWS {
        let v = row as f32 / ROWS as f32;
        let z = GLUED + (LIFTED - GLUED) * v * v;
        let normal = Vec3::new(0.0, 2.0 * (LIFTED - GLUED) * v / SIZE, 1.0).normalize();
        for u in [0.0, 1.0] {
            shape.add(Vec3::new((u - 0.5) * SIZE, (0.5 - v) * SIZE, z), normal, Vec3::X, Vec2::new(u, v));
        }
    }
    for first in (0..ROWS as u16).map(|row| row * 2) {
        shape.indices.extend([0, 2, 1, 1, 2, 3].map(|corner| first + corner));
    }
    shape
}

/// The lines of `text` where no more than `width` goes on one, if each word does.
fn wrapped(font: &impl Font, text: &str, size: f32, width: f32) -> Option<Vec<String>> {
    let mut lines: Vec<String> = Vec::new();
    for own in text.lines() {
        let mut line = String::new();
        for word in own.split_whitespace() {
            let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if line_length(font, &longer, size) <= width {
                line = longer;
            } else if line_length(font, word, size) <= width {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                return None;
            }
        }
        lines.push(line);
    }
    Some(lines)
}

/// `text` by hand in the middle of it, as large as fits.
pub(super) fn picture(text: &str) -> Result<Picture> {
    let font = FontRef::try_from_slice(made::font(made::hand(&[text], 0)))?;
    let room = PIXELS as f32 - 2.0 * MARGIN;
    let high = |size: f32| font.as_scaled(size).height();
    let sizes = (TEXT.1 as u32..=TEXT.0 as u32).rev().map(|size| size as f32);
    let mut fitting = sizes.filter_map(|size| {
        let lines = wrapped(&font, text, size, room)?;
        (lines.len() as f32 * high(size) <= room).then_some((size, lines))
    });
    let (size, lines) = fitting.next().context("too much for a note")?;
    let mut pixels: Vec<u8> = (0..PIXELS * PIXELS)
        .flat_map(|i| {
            // It is darker where it is glued.
            let shade = 0.93 + 0.07 * ((i / PIXELS) as f32 / (PIXELS as f32 * 0.3)).min(1.0);
            let [r, g, b] = PAPER.map(|v| (v * shade) as u8);
            [r, g, b, 255]
        })
        .collect();
    let top = (PIXELS as f32 - lines.len() as f32 * high(size)) / 2.0 + font.as_scaled(size).ascent();
    for (i, line) in lines.iter().enumerate() {
        let left = (PIXELS as f32 - line_length(&font, line, size)) / 2.0;
        draw_line(&font, line, size, (left, top + i as f32 * high(size)), (PIXELS, PIXELS), |x, y, cover| {
            let at = ((y * PIXELS + x) * 4) as usize;
            for (pixel, ink) in pixels[at..at + 3].iter_mut().zip(INK) {
                *pixel = (*pixel as f32 + (ink - *pixel as f32) * cover) as u8;
            }
        });
    }
    Ok(Picture { size: (PIXELS, PIXELS), pixels: with_levels(pixels, PIXELS, PIXELS) })
}

#[cfg(test)]
#[path = "tests/note_tests.rs"]
mod tests;
