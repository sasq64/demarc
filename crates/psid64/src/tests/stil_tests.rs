use super::*;

const STIL: &[u8] = b"#  STIL v84\r\n\r\n### /A/ ###\r\n/A/\r\nCOMMENT: Dir.\r\n\r\n/A/One.sid\r\n  TITLE: One\r\nCOMMENT: x\r\n\r\n/A/Empty.sid\r\n\r\n/A/Last.sid\r\n  TITLE: Last";
const BUGS: &[u8] = b"/A/One.sid\nBUG: Broken.\n\n";

#[test]
fn entries() {
    let stil = Stil::parse(STIL, Some(BUGS));
    assert_eq!(
        stil.entry("/A/One.sid"),
        Some(&b"  TITLE: One\nCOMMENT: x\n"[..])
    );
    assert_eq!(
        stil.entry("/a/one.SID"),
        Some(&b"  TITLE: One\nCOMMENT: x\n"[..])
    );
    assert_eq!(stil.entry("/A/Last.sid"), Some(&b"  TITLE: Last\n"[..]));
    assert_eq!(stil.entry("/A/Empty.sid"), None);
    assert_eq!(stil.entry("/A/Two.sid"), None);
    assert_eq!(stil.bug("/A/One.sid"), Some(&b"BUG: Broken.\n"[..]));
    assert_eq!(stil.bug("/A/Last.sid"), None);
}

#[test]
fn global_comment_is_the_directory_entry() {
    let stil = Stil::parse(STIL, None);
    assert_eq!(
        stil.global_comment("/A/Two.sid"),
        Some(&b"COMMENT: Dir.\n"[..])
    );
    assert_eq!(stil.global_comment("/B/Two.sid"), None);
    assert_eq!(stil.global_comment("nopath"), None);
}
