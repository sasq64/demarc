use super::*;
use std::fs;

#[test]
fn needs_the_category_and_prefers_ans() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("readme.nfo"), "x").unwrap();
    fs::write(dir.path().join("art.txt"), "x").unwrap();
    fs::write(dir.path().join("art.ans"), "x").unwrap();
    let sys = AsciiSystem {};
    let mut wf = WorkFile::new(dir.path());
    assert!(!sys.load(&mut wf).unwrap());
    wf.set_meta("category", "ASCII Collection");
    assert!(sys.load(&mut wf).unwrap());
    assert_eq!(wf.path, dir.path().join("art.ans"));
    let mut wf = WorkFile::new(dir.path());
    wf.set_meta("category", "ASCII");
    assert!(sys.load(&mut wf).unwrap());
}

#[test]
fn takes_a_text_file_without_the_category() {
    let dir = tempfile::tempdir().unwrap();
    let txt = dir.path().join("art.TXT");
    let bin = dir.path().join("demo.exe");
    fs::write(&txt, "x").unwrap();
    fs::write(&bin, "x").unwrap();
    let sys = AsciiSystem {};
    assert!(sys.load(&mut WorkFile::new(&txt)).unwrap());
    assert!(!sys.load(&mut WorkFile::new(&bin)).unwrap());
}
