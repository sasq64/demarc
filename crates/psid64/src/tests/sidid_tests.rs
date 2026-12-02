use super::*;

#[test]
fn identifies_first_matching_player() {
    let id =
        SidId::parse("First\n01 ?? 03 AND 09 END\nSecond\n01 02 END\n  \nThird\n02 END\n").unwrap();
    assert_eq!(id.identify(&[0, 1, 7, 3, 5, 9]), Some("First"));
    assert_eq!(id.identify(&[0, 1, 7, 3, 5]), None);
    assert_eq!(id.identify(&[1, 1, 2]), Some("Second"));
    assert_eq!(id.identify(&[5, 2]), Some("Third"));
    assert_eq!(id.identify(&[]), None);
}

#[test]
fn retries_after_partial_match() {
    let id = SidId::parse("P\n01 01 02 END\n").unwrap();
    assert_eq!(id.identify(&[1, 1, 1, 2]), Some("P"));
}

#[test]
fn unterminated_patterns_are_dropped() {
    let id = SidId::parse("P\n01 02\n").unwrap();
    assert_eq!(id.identify(&[1, 2]), None);
}

#[test]
fn pattern_before_name_is_an_error() {
    assert!(SidId::parse("01 02 END\nP\n").is_none());
}
