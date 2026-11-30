use super::*;

#[test]
fn the_tape_or_disk_of_a_release_is_found() {
    for name in ["demo.tap", "DEMO.TRD", "demo.scl"] {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(dir.path().join("readme.txt"), "hi").unwrap();
        std::fs::write(sub.join(name), "x").unwrap();
        let mut work = WorkFile::new(dir.path());
        assert!(prepare(&mut work).unwrap());
        assert!(work.path.ends_with(name), "{:?}", work.path);
        // Already pointed at one file.
        assert!(prepare(&mut work).unwrap());
    }
}

#[test]
fn a_release_for_another_machine_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("demo.atr"), "x").unwrap();
    assert!(!prepare(&mut WorkFile::new(dir.path())).unwrap());
    assert!(!prepare(&mut WorkFile::new(dir.path().join("demo.atr"))).unwrap());
}

#[test]
fn letters_and_digits_are_typed() {
    assert_eq!(char_key('1'), Some((b'1'.into(), false)));
    assert_eq!(char_key('Q'), Some((b'q'.into(), true)));
    assert_eq!(char_key('!'), None);
}
