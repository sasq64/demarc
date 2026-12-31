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

fn image(disk: &Disk) -> &str {
    disk.image.file_name().unwrap().to_str().unwrap()
}

fn find(dir: &Path, base: &str) -> Disk {
    all(dir).into_iter().find(|disk| disk.base == base).unwrap()
}

#[test]
fn files_with_the_same_basename_are_one_floppy() {
    let dir = tree(&[
        "Loose.ADF", "game1.adf", "game1.jpg", "game1.toml", "game1.pdf", "game2.adf", "eod.dd64", "eod.png", "v1.2.adf",
        "one.d64", "both.adf", "both.d64", "container.toml", "notes.txt", "alone.jpg", ".hidden.adf", "Box/in.adf",
    ]);
    std::fs::write(dir.path().join("game1.toml"), "[release]\ntitle = \"The Game\"\ngroup = \"Us\"").unwrap();
    let all = all(dir.path());
    let found: Vec<_> = all
        .iter()
        .map(|disk| (disk.file.game_info.title, disk.file.platforms[0], image(disk), of(disk.label.as_slice())))
        .collect();
    assert_eq!(found, [
        ("Loose", "Amiga", "Loose.ADF", vec![]),
        ("both", "Amiga", "both.adf", vec![]),
        ("both", "C64", "both.d64", vec![]),
        ("eod", "C64", "eod.dd64", vec!["eod.png"]),
        ("The Game", "Amiga", "game1.adf", vec!["game1.jpg"]),
        ("game2", "Amiga", "game2.adf", vec![]),
        ("one", "C64", "one.d64", vec![]),
        ("v1.2", "Amiga", "v1.2.adf", vec![]),
    ]);
    // The disks of a game look alike.
    assert_eq!(find(dir.path(), "game1").look, find(dir.path(), "game2").look);
}

#[test]
fn a_floppy_that_moved_is_the_same_one() {
    let dir = tree(&["Desk/game1.dd64", "Desk/game1.jpg", "Desk/game1.toml", "Box/game1.d64", "Box/container.toml"]);
    std::fs::write(dir.path().join("Desk/game1.toml"), "[release]\ntitle = \"The Game\"").unwrap();
    let (desk, own) = (dir.path().join("Desk"), dir.path().join("Box"));
    let disk = find(&desk, "game1");
    let moved = move_to(&disk, &own).unwrap();
    assert_eq!(names(&own), ["container.toml", "game1 (2).dd64", "game1 (2).jpg", "game1 (2).toml", "game1.d64"]);
    assert_eq!((moved.name, moved.file.game_info.title), (disk.name, "The Game"));
    assert_eq!((moved.base.as_str(), &moved.image), ("game1 (2)", &own.join("game1 (2).dd64")));
    assert_eq!(moved.label, Some(own.join("game1 (2).jpg")));
    assert!(matches!(&moved.file.path, FileSource::Path(path) if *path == moved.image));
}

#[test]
fn an_emulator_gets_all_disks_of_a_game() {
    let dir = tree(&[
        "game2.adf", "game1.adf", "Box/Game 3.adf", "Box/game3.adf", "Box/game1.adf", "other1.adf", "game.adf", "game4.d64",
        "Cadaver (1990)(Disk 1 of 2).adf", "Cadaver (1990)(Disk 2 of 2).adf", "Dune 1992.adf", "Dune 1993.adf",
        "eod1.dd64", "eod2.d64",
    ]);
    let mut there = all(dir.path());
    there.extend(all(&dir.path().join("Box")));
    let images = |base: &str| game_images(there.iter().find(|disk| disk.base == base).unwrap(), there.iter());
    // Its own one goes before another of that number.
    let all = [dir.path().join("game1.adf"), dir.path().join("game2.adf"), dir.path().join("Box/game3.adf")];
    assert_eq!(images("game1"), all);
    assert_eq!(images("game2").len(), 3);
    assert_eq!(images("Cadaver (1990)(Disk 2 of 2)").len(), 2);
    assert_eq!(of(&images("eod2")), ["eod1.dd64", "eod2.d64"]);
    for alone in ["game", "other1", "Dune 1992", "Game 3"] {
        assert_eq!(images(alone).len(), 1, "{alone}");
    }
    let eod = with_images(&find(dir.path(), "eod2").file, &images("eod2"));
    let sides = [("eod1.dd64", false), ("eod1.dd64", true), ("eod2.d64", false), ("eod2.d64", true), ("game1.adf", false)];
    let sides = sides.map(|(name, flipped)| index(&eod, &dir.path().join(name), flipped));
    assert_eq!(sides, [Some(0), Some(1), Some(2), Some(2), None]);
    let game = find(dir.path(), "game1");
    assert_eq!(super::images(&with_images(&game.file, &all)), all);
    assert_eq!(super::images(&with_images(&game.file, &all[..1])), all[..1]);
}

#[test]
fn a_created_release_is_a_file_for_each_floppy() {
    let dir = tree(&["from/a.d64", "from/b.d64", "from/c.d64", "from/d.d64", "from/e.d64", "from/eod.zip"]);
    let from = |name: &str| dir.path().join("from").join(name);
    for name in ["a", "b", "c", "d", "e"] {
        std::fs::write(dir.path().join(format!("from/{name}.d64")), name.repeat(174848)).unwrap();
    }
    let images = ["a.d64", "b.d64", "c.d64", "d.d64", "e.d64"].map(from);
    let desk = Place::Desk.dir(dir.path());
    let made = save_in(dir.path(), &release(), &from("eod.zip"), &images).unwrap();
    assert_eq!(names(&desk), [
        "Edge of Disgrace1.dd64", "Edge of Disgrace1.toml", "Edge of Disgrace2.dd64", "Edge of Disgrace2.toml",
        "Edge of Disgrace3.d64", "Edge of Disgrace3.toml",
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
    assert_eq!(game_images(&read[2], read.iter()).len(), 3);
    assert!(std::fs::read(&read[1].image).unwrap() == ["c", "d"].map(|own| own.repeat(174848)).concat().as_bytes());

    // Once more makes only those that are gone, and one in a box is not.
    move_to(&read[0], &places::shelf(dir.path()).join("Box")).unwrap();
    remove(&read[1]);
    assert_eq!(names(&desk).len(), 2);
    let again = save_in(dir.path(), &release(), &from("eod.zip"), &images).unwrap();
    assert_eq!(again.iter().map(|disk| (disk.number, &disk.name)).collect::<Vec<_>>(), [(Some(2), &read[1].name)]);
}

#[test]
fn a_release_without_disk_images_is_one_floppy() {
    let dir = tree(&["from/x.zip", "Desk/What- Is 2.adf", "Desk/Turrican 2.adf"]);
    let desk = Place::Desk.dir(dir.path());
    let zip = dir.path().join("from/x.zip");
    let titled = |title| EmuFile { game_info: GameInfo { title, ..Default::default() }, meta: Meta::default(), ..release() };
    let made = save_in(dir.path(), &titled("What? Is 2"), &zip, &[]).unwrap();
    assert_eq!((made.len(), image(&made[0])), (1, "What- Is 2 (2).zip"));
    assert_eq!(all(&desk).len(), 3);
    assert_eq!(free_bases(&desk, "Turrican 2", 2, &[]), ["Turrican 2 disk1", "Turrican 2 disk2"]);
    assert_eq!(free_bases(&desk, "../container", 1, &[]), ["-container"]);
    assert_eq!(free_bases(&desk, "container", 1, &[]), ["disk"]);
    // A whole directory does not fit.
    assert!(save_in(dir.path(), &release(), &dir.path().join("from"), &[]).is_err());
}

#[test]
fn a_floppy_keeps_how_it_was_changed() {
    let dir = tree(&["game.adf", "game.jpg", "plain.adf"]);
    std::fs::write(dir.path().join("game.toml"), "[release]\ntitle = \"The Game\"").unwrap();
    let disk = find(dir.path(), "game");
    let was = crate::made::Made::design(&disk);
    let blue = Design { color: [1, 2, 3], ..was.clone() };
    let changed = restyle(&disk, &was, &blue).unwrap();
    // Its picture stays until the label is changed.
    assert!(!changed.print.has_label());
    let new = Design { text: "One\nTwo".into(), label_type: LabelType::Blank, font: 2, label_color: [4, 5, 6], ..blue.clone() };
    assert!(restyle(&changed, &blue, &new).unwrap().print.has_label());
    let read = find(dir.path(), "game");
    assert_eq!((crate::made::Made::design(&read), read.file.game_info.title), (new, "The Game"));
    // One without a file about it gets that, and one that cannot be read is left alone.
    let plain = find(dir.path(), "plain");
    let was = crate::made::Made::design(&plain);
    restyle(&plain, &was, &Design { text: "Mine".into(), ..was.clone() }).unwrap();
    assert_eq!(crate::made::Made::design(&find(dir.path(), "plain")).text, "Mine");
    std::fs::write(dir.path().join("plain.toml"), "no toml").unwrap();
    assert!(restyle(&plain, &was, &blue).is_err());
    assert_eq!(std::fs::read_to_string(dir.path().join("plain.toml")).unwrap(), "no toml");
}

#[test]
fn only_what_create_made_is_deleted() {
    let dir = tree(&["from/x.adf", "Desk/mine.adf", "Desk/mine.jpg"]);
    let desk = Place::Desk.dir(dir.path());
    let image = dir.path().join("from/x.adf");
    let made = save_in(dir.path(), &release(), &image, std::slice::from_ref(&image)).unwrap();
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
    let both = ["demo.dd64"];
    assert_eq!([1, 2].map(|n| numbers(&both, n, 3)), ["#1+2", "#3+4"]);
    assert_eq!(numbers(&["demo.d64"], 3, 3), "#5");
    assert_eq!((numbers(&both, 1, 1), numbers(&both, 0, 0)), ("#1+2".into(), "#1+2".into()));
    assert_eq!(numbers(&["demo.d64"], 1, 1), "");
    for extension in ["adf", "g64", "atr"] {
        assert_eq!([1, 2].map(|n| numbers(&[&format!("demo.{extension}")], n, 2)), ["#1", "#2"]);
    }
    // The number is the game's.
    assert_eq!(numbers(&["Turrican 2.dd64"], 0, 0), "");
}
