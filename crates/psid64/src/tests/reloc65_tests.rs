use super::*;

const DRIVER: &[u8] = include_bytes!("../../data/psiddrv.o65");

#[test]
fn relocates_text_segment() {
    // The driver starts with a jump table assembled at $1000.
    let at_1000 = reloc65(DRIVER, 0x1000, &Globals::new()).unwrap();
    let at_2000 = reloc65(DRIVER, 0x2000, &Globals::new()).unwrap();
    assert_eq!(at_1000[..3], [0x4c, 0x53, 0x10]);
    assert_eq!(at_2000[..3], [0x4c, 0x53, 0x20]);
    assert_eq!(at_1000.len(), at_2000.len());
}

#[test]
fn rejects_other_data() {
    assert!(reloc65(b"not an o65 object at all", 0x1000, &Globals::new()).is_none());
}
