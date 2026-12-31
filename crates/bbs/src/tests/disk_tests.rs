use database::emu_file::FileSource;
use database::files::{DbFilter, collect_db_text};

use super::*;

fn release(path: &Path) -> EmuFile {
    let mut files = Vec::new();
    let text = "id:1\ttitle:Turrican 2: Test\tauthor:Padua\tcategory:Demo\tdb:csdb\tdownload:http://a.b/1.zip\n";
    collect_db_text(text, &DbFilter::default(), &mut files);
    EmuFile { path: FileSource::Path(path.to_owned()), platforms: Box::new(["C64"]), ..files.remove(0) }
}

fn image(fill: u8) -> Vec<u8> {
    vec![fill; 174848]
}

/// A release with these files, and a Local folder.
fn setup(files: &[(&str, Vec<u8>)]) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let (from, local) = (dir.path().join("release"), dir.path().join("local"));
    std::fs::create_dir(&from).unwrap();
    for (name, data) in files {
        std::fs::write(from.join(name), data).unwrap();
    }
    (dir, from, local)
}

fn on_desk(local: &Path) -> Vec<String> {
    let files = std::fs::read_dir(local.join("Desk")).unwrap().flatten();
    let mut names: Vec<_> = files.map(|file| file.file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn one_side_and_only_once() {
    let (_dir, from, local) = setup(&[("game.d64", image(1))]);
    let said = download(&local, release(&from)).unwrap();
    assert_eq!(said, "On the desk:\nTurrican 2- Test");
    assert_eq!(on_desk(&local), ["Turrican 2- Test.d64", "Turrican 2- Test.toml"]);
    assert_eq!(std::fs::read(local.join("Desk/Turrican 2- Test.d64")).unwrap(), image(1));
    let about: Info = toml::from_str(&std::fs::read_to_string(local.join("Desk/Turrican 2- Test.toml")).unwrap()).unwrap();
    let about = about.release;
    assert_eq!((about.title.as_str(), about.group.as_str()), ("Turrican 2: Test", "Padua"));
    assert_eq!((about.disk, about.disks), (1, 1));
    assert_eq!(about.platforms, ["C64"]);
    // Also when it was moved.
    std::fs::create_dir_all(local.join("Shelf/Box")).unwrap();
    for name in on_desk(&local) {
        std::fs::rename(local.join("Desk").join(&name), local.join("Shelf/Box").join(&name)).unwrap();
    }
    assert_eq!(download(&local, release(&from)).unwrap(), "This was downloaded before");
    assert!(on_desk(&local).is_empty());
}

#[test]
fn two_sides_are_one_floppy_and_a_third_is_another() {
    let (_dir, from, local) = setup(&[("a1.d64", image(1)), ("a2.d64", image(2)), ("a3.d64", image(3))]);
    download(&local, release(&from)).unwrap();
    let names = ["Turrican 2- Test1.dd64", "Turrican 2- Test1.toml", "Turrican 2- Test2.d64", "Turrican 2- Test2.toml"];
    assert_eq!(on_desk(&local), names);
    assert_eq!(std::fs::read(local.join("Desk").join(names[0])).unwrap(), [image(1), image(2)].concat());
    assert_eq!(std::fs::read(local.join("Desk").join(names[2])).unwrap(), image(3));
}

#[test]
fn a_program_is_kept_as_it_was_downloaded() {
    let (_dir, from, local) = setup(&[("intro.prg", vec![1, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])]);
    download(&local, release(&from.join("intro.prg"))).unwrap();
    assert_eq!(on_desk(&local), ["Turrican 2- Test.prg", "Turrican 2- Test.toml"]);
}

#[test]
fn leaves_what_has_the_name_alone() {
    let (_dir, from, local) = setup(&[("game.d64", image(1))]);
    std::fs::create_dir_all(local.join("Desk")).unwrap();
    std::fs::write(local.join("Desk/turrican 2- test.pdf"), "mine").unwrap();
    download(&local, release(&from)).unwrap();
    assert!(on_desk(&local).contains(&"Turrican 2- Test (2).d64".to_owned()));
    assert_eq!(std::fs::read(local.join("Desk/turrican 2- test.pdf")).unwrap(), b"mine");
}

#[test]
fn nothing_for_a_c64() {
    let (_dir, from, local) = setup(&[("readme.txt", b"hello".to_vec())]);
    assert!(download(&local, release(&from)).is_err());
    assert!(!local.exists());
}
