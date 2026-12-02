use super::*;
use crate::theme::Theme;

const DRIVER: &[u8] = include_bytes!("../../data/psiddrv.o65");

/// Every label the driver uses, set to 0.
fn driver_globals() -> Globals {
    let mut globals = Theme::Default.globals();
    for name in [
        "screen",
        "screen_songnum",
        "sid2base",
        "sid3base",
        "stil",
        "songlengths_min",
        "songlengths_sec",
        "songtpi_lo",
        "songtpi_hi",
    ] {
        globals.insert(name.to_owned(), 0);
    }
    globals
}

#[test]
fn relocates_text_segment() {
    // The driver starts with a jump table assembled at $1000.
    let at_1000 = reloc65(DRIVER, 0x1000, &driver_globals()).unwrap();
    let at_2000 = reloc65(DRIVER, 0x2000, &driver_globals()).unwrap();
    assert_eq!(at_1000[..3], [0x4c, 0x53, 0x10]);
    assert_eq!(at_2000[..3], [0x4c, 0x53, 0x20]);
    assert_eq!(at_1000.len(), at_2000.len());
}

#[test]
fn missing_label_is_an_error() {
    assert!(reloc65(DRIVER, 0x1000, &Globals::new()).is_none());
}

#[test]
fn rejects_other_data() {
    assert!(reloc65(b"not an o65 object at all", 0x1000, &Globals::new()).is_none());
}
