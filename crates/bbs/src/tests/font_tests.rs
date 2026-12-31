use super::*;
use crate::screen::{Cell, Color};

#[test]
fn all_colors_and_no_others() {
    let mut screen = Screen::new(16, 1);
    for (i, ink) in Color::ALL.into_iter().enumerate() {
        screen.put(i, 0, Cell { c: '▒', ink, paper: Color::Black });
    }
    let palette = Color::ALL.map(Color::rgb);
    let pixels = draw(&screen, true);
    assert!(pixels.iter().all(|pixel| palette.contains(pixel)));
    assert!(palette.iter().all(|color| pixels.contains(color)));
}

#[test]
fn draws_a_glyph_the_right_way_around() {
    let mut screen = Screen::new(1, 1);
    screen.print(0, 0, Color::White, "▌");
    let (width, _) = size(&screen);
    let pixels = draw(&screen, false);
    let row = &pixels[BORDER.1 * width + BORDER.0..][..CELL];
    assert_eq!(row, [[0xffffff; 4], [0; 4]].concat());
    screen.cursor = Some((0, 0));
    assert_eq!(draw(&screen, true)[BORDER.1 * width + BORDER.0], 0);
}

#[test]
fn a_missing_glyph_is_a_question_mark() {
    assert!(!has('漢'));
    assert_eq!(glyph('漢'), glyph('?'));
    assert!("─│╭╮╰╯…åÅéßø♠♥♦♣".chars().all(has));
}
