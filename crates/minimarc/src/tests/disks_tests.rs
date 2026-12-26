use super::*;

fn release() -> EmuFile {
    EmuFile {
        platforms: Box::new(["C64"]),
        categories: Box::new(["Demo"]),
        meta: [("db", "CSDb"), ("id", "72550"), ("date", "2008-03-23")].into(),
        game_info: GameInfo { title: "Edge of Disgrace", group: "Booze Design", ..Default::default() },
        ..Default::default()
    }
}

#[test]
fn a_set_is_there_again_with_its_files_and_look() {
    let dir = tempfile::tempdir().unwrap();
    let (root, from) = (dir.path().join("disks"), dir.path().join("eod.zip"));
    std::fs::write(&from, "data").unwrap();
    let made = save_in(&root, &release(), &from, 3).unwrap();
    std::fs::remove_file(&from).unwrap();
    let all = all_in(&root);
    let [set] = all.as_slice() else { panic!("{}", all.len()) };
    assert_eq!((&set.name, set.images, set.look), (&made.name, 3, made.look));
    let file = &set.file;
    assert_eq!((file.demo_id(), file.game_info.year()), (release().demo_id(), 2008));
    assert_eq!((file.game_info.title, file.game_info.group), ("Edge of Disgrace", "Booze Design"));
    assert_eq!((&*file.platforms, file.game_info.category), (&["C64"][..], "Demo"));
    let FileSource::Path(path) = &file.path else { panic!() };
    assert!(path.ends_with("eod.zip") && std::fs::read(path).unwrap() == b"data");
    // Once more is the same one.
    assert_eq!(save_in(&root, &release(), &from, 3).unwrap().look, made.look);
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
}

#[test]
fn a_directory_of_disks_is_kept_whole() {
    let dir = tempfile::tempdir().unwrap();
    let (root, from) = (dir.path().join("disks"), dir.path().join("set"));
    std::fs::create_dir(&from).unwrap();
    for name in ["a.adf", "b.adf"] {
        std::fs::write(from.join(name), name).unwrap();
    }
    let set = save_in(&root, &release(), &from, 2).unwrap();
    let FileSource::Path(path) = &set.file.path else { panic!() };
    assert_eq!(std::fs::read(path.join("b.adf")).unwrap(), b"b.adf");
}

#[test]
fn a_destroyed_floppy_stays_gone_until_the_set_is_restored() {
    let dir = tempfile::tempdir().unwrap();
    let (root, from) = (dir.path().join("disks"), dir.path().join("eod.zip"));
    std::fs::write(&from, "data").unwrap();
    let set = save_in(&root, &release(), &from, 6).unwrap();
    // As those were written before.
    let info = root.join(&set.name).join(INFO);
    let mut old: serde_json::Value = serde_json::from_slice(&std::fs::read(&info).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("gone");
    std::fs::write(&info, old.to_string()).unwrap();
    let gone = || read(&root, &set.name).unwrap().gone;
    assert!(gone().is_empty());
    for first in [2, 0] {
        change_gone(&root, &set.name, |gone| gone.push(first)).unwrap();
    }
    assert_eq!(gone(), [2, 0]);
    change_gone(&root, &set.name, Vec::clear).unwrap();
    assert!(gone().is_empty() && read(&root, &set.name).unwrap().look == set.look);
}
