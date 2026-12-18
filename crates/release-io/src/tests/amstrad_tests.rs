use super::*;

#[test]
fn disks_are_found_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("readme.txt"), "hello there").unwrap();
    assert!(!prepare(&mut WorkFile::new(dir.path())).unwrap());

    std::fs::write(dir.path().join("DEMO.DSK"), "MV - CPCEMU Disk-File").unwrap();
    let mut work = WorkFile::new(dir.path());
    assert!(prepare(&mut work).unwrap());
    assert!(work.path.ends_with("DEMO.DSK"), "{:?}", work.path);
}
