use super::*;

const NONE: egui::Modifiers = egui::Modifiers::NONE;

fn typed(code: KeyCode, text: Option<char>, modifiers: egui::Modifiers) -> Vec<u8> {
    bytes(Some(code), text, modifiers, false).unwrap_or_default()
}

#[test]
fn keys_send_what_xterm_does() {
    let (ctrl, shift, alt) = (egui::Modifiers::CTRL, egui::Modifiers::SHIFT, egui::Modifiers::ALT);
    assert_eq!(typed(KeyCode::KeyA, Some('a'), NONE), b"a");
    assert_eq!(typed(KeyCode::BracketLeft, Some('å'), NONE), "å".as_bytes());
    // With or without the text.
    assert_eq!(typed(KeyCode::KeyC, Some('c'), ctrl), b"\x03");
    assert_eq!(typed(KeyCode::KeyC, None, ctrl), b"\x03");
    assert_eq!(typed(KeyCode::Space, Some(' '), ctrl), b"\0");
    assert_eq!(typed(KeyCode::KeyF, Some('f'), alt), b"\x1bf");
    // AltGr.
    assert_eq!(typed(KeyCode::Digit2, Some('@'), alt), b"@");
    assert_eq!(typed(KeyCode::Enter, None, NONE), b"\r");
    assert_eq!(typed(KeyCode::Backspace, None, NONE), b"\x7f");
    assert_eq!(typed(KeyCode::Escape, None, NONE), b"\x1b");
    assert_eq!(typed(KeyCode::Tab, None, shift), b"\x1b[Z");
    assert_eq!(typed(KeyCode::ArrowUp, None, NONE), b"\x1b[A");
    assert_eq!(bytes(Some(KeyCode::ArrowUp), None, NONE, true).unwrap(), b"\x1bOA");
    assert_eq!(typed(KeyCode::ArrowRight, None, ctrl), b"\x1b[1;5C");
    assert_eq!(typed(KeyCode::F1, None, NONE), b"\x1bOP");
    assert_eq!(typed(KeyCode::Delete, None, NONE), b"\x1b[3~");
    assert!(typed(KeyCode::ShiftLeft, None, shift).is_empty());
}

#[test]
fn the_room_keyboard_has_shifted_signs() {
    assert_eq!(shifted('a'), 'A');
    assert_eq!(shifted('2'), '@');
    assert_eq!(shifted('/'), '?');
    assert_eq!(shifted(' '), ' ');
}

fn terminal() -> Terminal {
    // Nobody listens there.
    let target = "me@127.0.0.1:1".parse().unwrap();
    let dir = tempfile::tempdir().unwrap();
    Terminal::new(Connection::open(target, String::new(), (50, 25), dir.path().into()), &MONITOR)
}

/// The colors in the cell at a column and a line.
fn cell(terminal: &Terminal, column: usize, line: usize) -> Vec<u32> {
    let (start, width) = (MONITOR.corner(column, line), MONITOR.pixels().0);
    let (across, down) = MONITOR.cell;
    (0..down).flat_map(|y| terminal.pixels[start + y * width..][..across].to_vec()).collect()
}

#[test]
fn the_font_has_a_prompts_symbols() {
    let mut glyphs = Glyphs::new(MONITOR.cell);
    let missing = glyphs.get('\u{10ffff}').to_vec();
    for c in "➜❯✗\u{e0a0}\u{e0b0}\u{f303}\u{f08c7}●".chars() {
        let cover = glyphs.get(c);
        assert!(cover != missing && cover.iter().any(|a| *a > 128), "{c}");
    }
}

#[test]
fn text_is_drawn_in_its_cell() {
    let mut terminal = terminal();
    let (_, down) = MONITOR.cell;
    assert_eq!(terminal.draw(), Some(18..18 + 25 * down));
    assert_eq!(terminal.draw(), None);
    let black = mix(BACKGROUND, BACKGROUND, 0);
    let white = mix(FOREGROUND, FOREGROUND, 0);
    // The cursor.
    assert!(cell(&terminal, 0, 0).iter().all(|p| *p == white));
    terminal.output(b"\x1b[2;3H\x1b[31mX\x1b[41m ");
    // Where the cursor was, and the line it is on.
    assert_eq!(terminal.draw(), Some(18..18 + 2 * down));
    assert!(cell(&terminal, 0, 0).iter().all(|p| *p == black));
    let red = mix(COLORS[1], COLORS[1], 0);
    let x = cell(&terminal, 2, 1);
    assert!(x.contains(&red) && x.contains(&black));
    assert!(cell(&terminal, 3, 1).iter().all(|p| *p == red));
    // A line of boxes has no gaps.
    terminal.output("\x1b[5;1H\x1b[0m───".as_bytes());
    terminal.draw();
    let line = |x: usize| (0..down).any(|y| terminal.pixels[MONITOR.corner(0, 4) + y * MONITOR.pixels().0 + x] != black);
    assert!((0..3 * MONITOR.cell.0).all(line));
}
