//! Pictures of characters: their rows, a line with `%`, and as many rows with a hex digit for the colour of each.

use crate::screen::{Color, Screen};

fn halves(art: &str) -> (Vec<&str>, Vec<&str>) {
    let lines: Vec<_> = art.lines().collect();
    match lines.iter().position(|line| *line == "%") {
        Some(at) => (lines[..at].to_vec(), lines[at + 1..].to_vec()),
        None => (lines, Vec::new()),
    }
}

/// Columns and rows.
pub fn size(art: &str) -> (usize, usize) {
    let (text, _) = halves(art);
    (text.iter().map(|line| line.chars().count()).max().unwrap_or(0), text.len())
}

pub fn draw(screen: &mut Screen, column: usize, row: usize, art: &str) {
    let (text, colors) = halves(art);
    for (y, line) in text.iter().enumerate() {
        let mut colors = colors.get(y).unwrap_or(&"").chars();
        for (x, c) in line.chars().enumerate() {
            let color = colors.next().and_then(|c| c.to_digit(16)).unwrap_or(1);
            if c != ' ' {
                screen.print(column + x, row + y, Color::ALL[color as usize], c.encode_utf8(&mut [0; 4]));
            }
        }
    }
}
