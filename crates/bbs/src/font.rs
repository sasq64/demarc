//! Unscii, the characters of the C64 and more in 8 by 8 pixels, and drawing a [`Screen`] with it.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::screen::Screen;

const HEX: &str = include_str!("../fonts/unscii-8.hex");
pub const CELL: usize = 8;
/// Around the text, in pixels: together what VICE shows of a PAL C64.
pub const BORDER: (usize, usize) = (32, 36);

static GLYPHS: LazyLock<HashMap<char, [u8; CELL]>> = LazyLock::new(|| {
    let glyph = |line: &str| {
        let (code, bits) = line.split_once(':')?;
        let c = char::from_u32(u32::from_str_radix(code, 16).ok()?)?;
        // The others are wider.
        let bits = (bits.len() == 2 * CELL).then(|| u64::from_str_radix(bits, 16).ok())??;
        Some((c, bits.to_be_bytes()))
    };
    HEX.lines().filter_map(glyph).collect()
});

pub fn has(c: char) -> bool {
    GLYPHS.contains_key(&c)
}

fn glyph(c: char) -> &'static [u8; CELL] {
    GLYPHS.get(&c).unwrap_or_else(|| &GLYPHS[&'?'])
}

/// Width and height of the picture of `screen`.
pub fn size(screen: &Screen) -> (usize, usize) {
    (screen.columns() * CELL + 2 * BORDER.0, screen.rows() * CELL + 2 * BORDER.1)
}

/// Draw `screen` as pixels of 0xRRGGBB, with its cursor if that is lit.
pub fn draw(screen: &Screen, cursor: bool) -> Vec<u32> {
    let (width, height) = size(screen);
    let mut pixels = vec![screen.border.rgb(); width * height];
    for row in 0..screen.rows() {
        for (column, cell) in screen.row(row).iter().enumerate() {
            let reversed = cursor && screen.cursor == Some((column, row));
            let (ink, paper) = if reversed { (cell.paper, cell.ink) } else { (cell.ink, cell.paper) };
            for (y, bits) in glyph(cell.c).iter().enumerate() {
                let start = (BORDER.1 + row * CELL + y) * width + BORDER.0 + column * CELL;
                for (x, pixel) in pixels[start..][..CELL].iter_mut().enumerate() {
                    *pixel = if bits & (0x80 >> x) != 0 { ink.rgb() } else { paper.rgb() };
                }
            }
        }
    }
    pixels
}

#[cfg(test)]
#[path = "tests/font_tests.rs"]
mod tests;
