use super::*;

#[test]
fn the_cartridge_is_found() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("readme.txt"), "hello there").unwrap();
    assert!(!prepare(&mut WorkFile::new(dir.path())).unwrap());

    std::fs::write(dir.path().join("demo.tic"), "cart").unwrap();
    let mut work = WorkFile::new(dir.path());
    assert!(prepare(&mut work).unwrap());
    assert!(work.path.ends_with("demo.tic"), "{:?}", work.path);
}
