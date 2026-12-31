use std::io::Write;

use super::*;
use crate::disks::Disk;
use crate::places::Place;

/// Title, group and number of each of these, picked together.
fn read(files: &[&str]) -> Vec<(String, String, u32)> {
    let images: Vec<_> = files.iter().map(|file| Image { path: file.into(), archive: None }).collect();
    let names = names(&images).into_iter();
    names.map(|name| (name.title, name.group, name.number.map_or(0, |number| number.disk))).collect()
}

fn label(file: &str) -> (String, String, u32) {
    read(&[file]).remove(0)
}

fn zip(path: &Path, files: &[(&str, Vec<u8>)]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, data) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
}

/// What is on the label, and the file.
fn labels(disks: &[Disk]) -> Vec<(&str, &str, String, &str)> {
    let file = |disk: &Disk| disk.image.file_name().unwrap().to_str().unwrap().to_owned();
    let info = |disk: &Disk| (disk.file.game_info.title, disk.file.game_info.group, disk.numbers(), &*file(disk).leak());
    disks.iter().map(info).collect()
}

#[test]
fn labels_come_from_file_names() {
    for (file, title, group, number) in [
        ("Project-X (Team 17) D.adf", "Project-X", "Team 17", 4),
        ("Eye of Beholder 1 (TSR + Westwood) A.adf", "Eye of Beholder 1", "TSR + Westwood", 1),
        ("R-Type 1 (Irem + Factor 5).adf", "R-Type 1", "Irem + Factor 5", 0),
        ("Cadaver (1990)(Image Works)(Disk 2 of 2)[cr PDX].adf", "Cadaver", "Image Works", 2),
        ("Shades (1994-08-05)(-)(PD).adf", "Shades", "", 0),
        ("Maniac Mansion (Disk 2 Side B).d64", "Maniac Mansion", "", 4),
        ("Last Ninja 2 (Europe) (Side B).d64", "Last Ninja 2", "", 2),
        ("edge_of_disgrace_disk3.d64", "edge of disgrace", "", 3),
        ("Desert Dream - DiskB.dms", "Desert Dream", "", 2),
        ("Turrican 2.adf", "Turrican 2", "", 0),
        ("Vitamin C.adf", "Vitamin C", "", 0),
        ("1942.adf", "1942", "", 0),
        ("Utility disks.adf", "Utility disks", "", 0),
        ("(1990).adf", "(1990)", "", 0),
    ] {
        assert_eq!(label(file), (title.into(), group.into(), number), "{file}");
    }
}

#[test]
fn a_last_letter_or_digit_is_a_disk_if_there_are_others() {
    let numbers = |files: &[&str]| read(files).into_iter().map(|(title, _, number)| (title, number)).collect::<Vec<_>>();
    let is = |title: &str, number| (title.to_owned(), number);
    assert_eq!(numbers(&["Game A.adf", "Game B.adf", "Vitamin C.adf"]), [is("Game", 1), is("Game", 2), is("Vitamin C", 0)]);
    assert_eq!(numbers(&["game1.adf", "game2.adf"]), [is("game", 1), is("game", 2)]);
    assert_eq!(numbers(&["eod_1a.d64", "eod_1b.d64", "eod_2a.d64"]), [is("eod", 1), is("eod", 2), is("eod", 3)]);
    // Those of a series, each in its own archive.
    let own = |name: &str| Image { path: format!("{name}.adf").into(), archive: Some(format!("{name}.zip").into()) };
    let series = names(&[own("Super Cars 1"), own("Super Cars 2")]);
    assert!(series.iter().all(|name| name.number.is_none()));
    let bare = Image { path: "disk2.adf".into(), archive: Some("Hunter (Activision).zip".into()) };
    let bare = names(&[bare]).remove(0);
    assert_eq!((&*bare.title, &*bare.group, bare.number.unwrap().disk), ("Hunter", "Activision", 2));
}

#[test]
fn picked_files_are_floppies_on_the_desk() {
    let dir = tempfile::tempdir().unwrap();
    let (local, from) = (dir.path(), dir.path().join(".import"));
    std::fs::create_dir(&from).unwrap();
    let pick = || {
        let x = |disk: &str| (format!("Project-X (Team 17) {disk}.adf"), disk.as_bytes().to_vec());
        let [a, b] = ["A", "B"].map(x);
        zip(&from.join("Project-X (Team 17).zip"), &[(&a.0, a.1), (&b.0, b.1), ("__MACOSX/._x.adf", vec![]), ("readme.txt", vec![])]);
        std::fs::write(from.join("Supremacy (Virgin).adf"), "s").unwrap();
        for side in ["a", "b", "c"] {
            std::fs::write(from.join(format!("Demo (Group) {side}.d64")), side.repeat(174848)).unwrap();
        }
    };
    pick();
    zip(&from.join("text.zip"), &[("readme.txt", vec![1])]);
    zip(&from.join("comic.cbz"), &[("1.adf", vec![1])]);
    let made = import(&from, local).unwrap();
    assert_eq!(labels(&made.disks), [
        ("Demo", "Group", "#1+2".into(), "Demo1.dd64"),
        ("Demo", "Group", "#3".into(), "Demo2.d64"),
        ("Project-X", "Team 17", "#1".into(), "Project-X1.adf"),
        ("Project-X", "Team 17", "#2".into(), "Project-X2.adf"),
        ("Supremacy", "Virgin", "".into(), "Supremacy.adf"),
    ]);
    let desk = disks::all(&Place::Desk.dir(local));
    assert_eq!(desk.len(), 5);
    assert_eq!(disks::game_images(&made.disks[3], desk.iter()).len(), 2);
    assert!(local.join("text.zip").is_file() && local.join("comic.cbz").is_file());
    assert_eq!(std::fs::read_dir(&from).unwrap().count(), 0);

    pick();
    let again = import(&from, local).unwrap();
    assert_eq!((again.disks.len(), again.there.len()), (0, 3));
}

#[test]
fn a_disk_that_comes_later_is_of_the_same_game() {
    let dir = tempfile::tempdir().unwrap();
    let (local, from) = (dir.path(), dir.path().join(".import"));
    std::fs::create_dir(&from).unwrap();
    let add = |name: &str, data: &str| {
        std::fs::write(from.join(name), data).unwrap();
        import(&from, local).unwrap()
    };
    let second = add("Game (Us) (Disk 2).adf", "2");
    let first = add("Game (Us) (Disk 1).adf", "1");
    assert_eq!((second.disks[0].numbers(), first.disks[0].numbers()), ("#2".into(), "#1".into()));
    assert_eq!(first.disks[0].id, second.disks[0].id);
    // Another one of that number is kept too.
    let other = add("Game (Us) (Disk 1).adf", "other");
    assert_eq!((other.disks.len(), other.there.len()), (1, 0));
    assert_eq!(disks::all(&Place::Desk.dir(local)).len(), 3);
}
