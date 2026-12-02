use super::*;

#[test]
fn time_stamps() {
    assert_eq!(parse_time_stamp("3:25"), 205);
    assert_eq!(parse_time_stamp("3:25.123"), 205);
    assert_eq!(parse_time_stamp("120:5.500"), 7205);
    assert_eq!(parse_time_stamp("0:00"), 1);
    assert_eq!(parse_time_stamp("-:--"), 0);
}

#[test]
fn looks_up_by_md5() {
    let db = SongLengths::parse(
        "; comment\r\n[Database]\r\n; /A.sid\r\nABCDEF=1:02 0:00 bad 0:30\r\n[Other]\r\n123=9:99\r\n",
    );
    assert_eq!(db.length("abcdef", 1), Some(62));
    assert_eq!(db.length("abcdef", 2), Some(1));
    assert_eq!(db.length("abcdef", 3), None);
    assert_eq!(
        db.length("abcdef", 4),
        None,
        "a malformed earlier entry spoils the rest"
    );
    assert_eq!(db.length("abcdef", 5), None);
    assert_eq!(db.length("123", 1), None);
    assert_eq!(db.length("ffff", 1), None);
}

#[test]
fn huge_minutes_saturate() {
    assert_eq!(parse_time_stamp("99999999:"), u32::MAX);
}
