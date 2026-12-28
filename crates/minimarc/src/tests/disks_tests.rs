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

/// These files, with their names in them.
fn tree(files: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, name).unwrap();
    }
    dir
}

fn names(dir: &Path) -> Vec<String> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|file| file.path().is_file());
    let mut names: Vec<_> = files.map(|file| file.file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

fn of(paths: &[PathBuf]) -> Vec<&str> {
    paths.iter().map(|path| path.file_name().unwrap().to_str().unwrap()).collect()
}

fn find(dir: &Path, base: &str) -> Disk {
    all(dir).into_iter().find(|disk| disk.base == base).unwrap()
}

#[test]
fn files_with_the_same_basename_are_one_floppy() {
    let dir = tree(&[
        "Loose.ADF", "game1.adf", "game1.jpg", "game1.toml", "game2.adf", "eod.s1.d64", "eod.s2.d64", "eod.png",
        "v1.2.adf", "one.d64", "back.s2.d64", "layout.toml", "notes.txt", "alone.jpg", ".hidden.adf", "Box/in.adf",
    ]);
    std::fs::write(dir.path().join("game1.toml"), "[release]\ntitle = \"The Game\"\ngroup = \"Us\"").unwrap();
    let all = all(dir.path());
    let found: Vec<_> = all
        .iter()
        .map(|disk| (disk.file.game_info.title, disk.file.platforms[0], of(&disk.sides), of(disk.label.as_slice())))
        .collect();
    assert_eq!(found, [
        ("Loose", "Amiga", vec!["Loose.ADF"], vec![]),
        ("back", "C64", vec!["back.s2.d64"], vec![]),
        ("eod", "C64", vec!["eod.s1.d64", "eod.s2.d64"], vec!["eod.png"]),
        ("The Game", "Amiga", vec!["game1.adf"], vec!["game1.jpg"]),
        ("game2", "Amiga", vec!["game2.adf"], vec![]),
        ("one", "C64", vec!["one.d64"], vec![]),
        ("v1.2", "Amiga", vec!["v1.2.adf"], vec![]),
    ]);
    let eod = find(dir.path(), "eod");
    assert_eq!([false, true].map(|flipped| eod.side(flipped).to_owned()).to_vec(), eod.sides);
    let one = find(dir.path(), "one");
    assert_eq!(one.side(true), one.side(false));
    // The disks of a game look alike.
    assert_eq!(find(dir.path(), "game1").look, find(dir.path(), "game2").look);
}

#[test]
fn all_files_of_a_floppy_move_together_and_no_others() {
    let dir = tree(&[
        "Disks/game.s1.d64", "Disks/game.s2.d64", "Disks/game.jpg", "Disks/game.toml", "Disks/game.nfo",
        "Disks/game2.d64", "Disks/game.x.adf", "Disks/Box/layout.toml",
    ]);
    std::fs::write(dir.path().join("Disks/game.toml"), "# mine").unwrap();
    let desk = super::dir(dir.path());
    let own = desk.join("Box");
    let moved = move_to(&find(&desk, "game"), &own).unwrap();
    assert_eq!(names(&desk), ["game.x.adf", "game2.d64"]);
    assert_eq!(names(&own), ["game.jpg", "game.nfo", "game.s1.d64", "game.s2.d64", "game.toml", "layout.toml"]);
    let there = find(&own, "game");
    assert_eq!((&moved.dir, &moved.sides, &moved.label, &moved.name), (&own, &there.sides, &there.label, &there.name));
    assert!(matches!(&moved.file.path, FileSource::Path(path) if *path == moved.sides[0]));
    assert_eq!(std::fs::read_to_string(own.join("game.toml")).unwrap(), "# mine");
    // Not over another, whatever that has.
    std::fs::write(desk.join("GAME.jpg"), "other").unwrap();
    assert!(move_to(&moved, &desk).is_err());
    assert_eq!(names(&own).len(), 6);
    std::fs::remove_file(desk.join("GAME.jpg")).unwrap();
    move_to(&moved, &desk).unwrap();
    assert_eq!(names(&own), ["layout.toml"]);
}

#[test]
fn an_emulator_gets_all_disks_of_a_game() {
    let dir = tree(&[
        "game2.adf", "game1.adf", "Box/Game 3.adf", "Box/game3.adf", "Box/game1.adf", "other1.adf", "game.adf", "game4.d64",
        "Cadaver (1990)(Disk 1 of 2).adf", "Cadaver (1990)(Disk 2 of 2).adf", "Dune 1992.adf", "Dune 1993.adf",
        "eod1.s1.d64", "eod1.s2.d64", "eod2.d64",
    ]);
    let mut there = all(dir.path());
    there.extend(all(&dir.path().join("Box")));
    let images = |base: &str| game_images(there.iter().find(|disk| disk.base == base).unwrap(), there.iter());
    // Its own one goes before another of that number.
    let all = [dir.path().join("game1.adf"), dir.path().join("game2.adf"), dir.path().join("Box/game3.adf")];
    assert_eq!(images("game1"), all);
    assert_eq!(images("game2").len(), 3);
    assert_eq!(images("Cadaver (1990)(Disk 2 of 2)").len(), 2);
    assert_eq!(of(&images("eod2")), ["eod1.s1.d64", "eod1.s2.d64", "eod2.d64"]);
    for alone in ["game", "other1", "Dune 1992", "Game 3"] {
        assert_eq!(images(alone).len(), 1, "{alone}");
    }
    let game = find(dir.path(), "game1");
    assert_eq!(super::images(&with_images(&game.file, &all)), all);
    assert_eq!(super::images(&with_images(&game.file, &all[..1])), all[..1]);
}

#[test]
fn a_created_release_is_a_file_for_each_floppy() {
    let dir = tree(&["from/a.d64", "from/b.d64", "from/c.d64", "from/d.d64", "from/e.d64", "from/eod.zip"]);
    let from = |name: &str| dir.path().join("from").join(name);
    let images = ["a.d64", "b.d64", "c.d64", "d.d64", "e.d64"].map(from);
    let desk = super::dir(dir.path());
    let made = save_in(&desk, &release(), &from("eod.zip"), &images).unwrap();
    assert_eq!(names(&desk), [
        "Edge of Disgrace1.s1.d64", "Edge of Disgrace1.s2.d64", "Edge of Disgrace1.toml", "Edge of Disgrace2.s1.d64",
        "Edge of Disgrace2.s2.d64", "Edge of Disgrace2.toml", "Edge of Disgrace3.d64", "Edge of Disgrace3.toml",
    ]);
    let read = all(&desk);
    for (i, (made, read)) in made.iter().zip(&read).enumerate() {
        assert_eq!((&made.name, made.number, made.count), (&read.name, Some(i as u32 + 1), 3));
        assert_eq!((read.id.clone(), read.look), (id(&release()), made.look));
        let file = &read.file;
        assert_eq!((file.demo_id(), file.game_info.year()), (release().demo_id(), 2008));
        assert_eq!((file.game_info.title, file.game_info.group), ("Edge of Disgrace", "Booze Design"));
        assert_eq!((&*file.platforms, file.game_info.category), (&["C64"][..], "Demo"));
    }
    assert_eq!(game_images(&read[2], read.iter()).len(), 5);
    assert_eq!(std::fs::read(&read[1].sides[1]).unwrap(), b"from/d.d64");

    // Once more makes only those that are gone, and one in a box is not.
    std::fs::create_dir(desk.join("Box")).unwrap();
    move_to(&read[0], &desk.join("Box")).unwrap();
    remove(&read[1]);
    assert_eq!(names(&desk).len(), 2);
    let again = save_in(&desk, &release(), &from("eod.zip"), &images).unwrap();
    assert_eq!(again.iter().map(|disk| (disk.number, &disk.name)).collect::<Vec<_>>(), [(Some(2), &read[1].name)]);
}

#[test]
fn a_release_without_disk_images_is_one_floppy() {
    let dir = tree(&["from/x.zip", "Disks/What- Is 2.adf", "Disks/Turrican 2.adf"]);
    let desk = super::dir(dir.path());
    let zip = dir.path().join("from/x.zip");
    let titled = |title| EmuFile { game_info: GameInfo { title, ..Default::default() }, meta: Meta::default(), ..release() };
    let made = save_in(&desk, &titled("What? Is 2"), &zip, &[]).unwrap();
    assert_eq!((made.len(), of(&made[0].sides)), (1, vec!["What- Is 2 (2).zip"]));
    assert_eq!(all(&desk).len(), 3);
    assert_eq!(free_bases(&desk, "Turrican 2", 2, &[]), ["Turrican 2 disk1", "Turrican 2 disk2"]);
    assert_eq!(free_bases(&desk, "../layout", 1, &[]), ["-layout"]);
    assert_eq!(free_bases(&desk, "layout", 1, &[]), ["disk"]);
    // A whole directory does not fit.
    assert!(save_in(&desk, &release(), &dir.path().join("from"), &[]).is_err());
}

#[test]
fn only_what_create_made_is_deleted() {
    let dir = tree(&["from/x.adf", "Disks/mine.adf", "Disks/mine.jpg"]);
    let desk = super::dir(dir.path());
    let image = dir.path().join("from/x.adf");
    let made = save_in(&desk, &release(), &image, std::slice::from_ref(&image)).unwrap();
    std::fs::write(desk.join("Edge of Disgrace.jpg"), "my label").unwrap();
    remove(&made[0]);
    remove(&find(&desk, "mine"));
    assert_eq!(names(&desk), ["Edge of Disgrace.jpg", "mine.adf", "mine.jpg"]);
}

#[test]
fn each_side_of_a_floppy_is_a_disk_on_its_label() {
    let numbers = |files: &[&str], number: u32, count: u32| {
        let dir = tempfile::tempdir().unwrap();
        for file in files {
            std::fs::write(dir.path().join(file), "data").unwrap();
        }
        if number > 0 {
            let about = format!("[release]\nid = \"demo\"\ndisk = {number}\ndisks = {count}");
            std::fs::write(dir.path().join("demo.toml"), about).unwrap();
        }
        all(dir.path())[0].numbers()
    };
    let both = ["demo.s1.d64", "demo.s2.d64"];
    assert_eq!([1, 2].map(|n| numbers(&both, n, 3)), ["#1+2", "#3+4"]);
    assert_eq!(numbers(&["demo.d64"], 3, 3), "#5");
    assert_eq!((numbers(&both, 1, 1), numbers(&both, 0, 0)), ("#1+2".into(), "#1+2".into()));
    assert_eq!(numbers(&["demo.d64"], 1, 1), "");
    assert_eq!([1, 2].map(|n| numbers(&["demo.adf"], n, 2)), ["#1", "#2"]);
    // The number is the game's.
    assert_eq!(numbers(&["Turrican 2.s1.d64", "Turrican 2.s2.d64"], 0, 0), "");
}
