//! The pictures that the VR room makes.

use ab_glyph::{Font, PxScale, ScaleFont};

/// `pixels` and each half of it down to the last, as a texture has them.
pub fn with_levels(mut pixels: Vec<u8>, width: u32, height: u32) -> Vec<u8> {
    let (mut w, mut h) = (width as usize, height as usize);
    let mut last = pixels.clone();
    for _ in 0..width.min(height).ilog2() {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| last[((y * 2 + dy) * w + x * 2 + dx) * 4 + c] as u32;
                    next.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                }
            }
        }
        pixels.extend_from_slice(&next);
        (w, h, last) = (nw, nh, next);
    }
    pixels
}

/// How long `text` is in `font` at `scale`.
pub fn line_length(font: &impl Font, text: &str, scale: f32) -> f32 {
    let font = font.as_scaled(PxScale::from(scale));
    text.chars().map(|c| font.h_advance(font.glyph_id(c))).sum()
}

/// `text` with its baseline from (`x`, `base`) on, in a picture of `width` and `height`: `ink` gets the
/// place of each pixel that is on it and how much of that is covered.
pub fn draw_line(
    font: &impl Font,
    text: &str,
    scale: f32,
    (mut x, base): (f32, f32),
    (width, height): (u32, u32),
    mut ink: impl FnMut(u32, u32, f32),
) {
    let scale = PxScale::from(scale);
    let scaled = font.as_scaled(scale);
    for c in text.chars() {
        let id = scaled.glyph_id(c);
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(x, base));
        x += scaled.h_advance(id);
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let from = outline.px_bounds().min;
        outline.draw(|gx, gy, cover| {
            let (x, y) = (from.x as i32 + gx as i32, from.y as i32 + gy as i32);
            if (0..width as i32).contains(&x) && (0..height as i32).contains(&y) {
                ink(x as u32, y as u32, cover.min(1.0));
            }
        });
    }
}
