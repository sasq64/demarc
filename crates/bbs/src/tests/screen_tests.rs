use super::*;

#[test]
fn text_outside_the_screen_is_left_out() {
    let mut screen = Screen::new(4, 2);
    screen.print(2, 1, Color::White, "abcdef");
    screen.print(0, 7, Color::White, "x");
    screen.reverse(0, 7, 4);
    assert_eq!(screen.text(), "\n  ab\n");
}

#[test]
fn cuts_by_characters() {
    assert_eq!(cut("Tåget", 5), "Tåget");
    assert_eq!(cut("Tåget går", 5), "Tåge…");
}

#[test]
fn wraps_between_words_and_breaks_long_ones() {
    assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    assert_eq!(wrap("a http://long.url", 8), ["a", "http://l", "ong.url"]);
    assert_eq!(wrap("a\nb", 8), ["a", "b"]);
}
