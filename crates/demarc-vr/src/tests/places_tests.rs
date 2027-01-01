use super::*;

/// These files, with their names in them.
fn tree(files: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, name.rsplit('/').next().unwrap()).unwrap();
    }
    dir
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> =
        files::visible(dir).iter().map(|file| file.file_name().unwrap().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn each_place_has_its_directory() {
    let dir = tempfile::tempdir().unwrap();
    create(dir.path());
    let drawer = |i| Place::Drawer(i).dir(dir.path());
    assert_eq!(drawer(0), dir.path().join("Desk/Drawer1"));
    assert_eq!(drawer(5), dir.path().join("NightStand/Drawer3"));
    for place in Place::all() {
        assert!(place.dir(dir.path()).is_dir());
        assert_eq!(Place::of(dir.path(), &place.dir(dir.path())), Some(place));
    }
    assert_eq!(Place::of(dir.path(), &shelf(dir.path())), None);
}

#[test]
fn what_is_about_a_file_goes_with_it() {
    let dir = tree(&["a/x.adf", "a/x.toml", "a/x.jpg", "a/x.nfo", "a/x2.adf", "a/x.y.adf"]);
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    assert_eq!(move_to(&a.join("x.adf"), &b).unwrap(), b.join("x.adf"));
    assert_eq!(names(&a), ["x.y.adf", "x2.adf"]);
    assert_eq!(names(&b), ["x.adf", "x.jpg", "x.nfo", "x.toml"]);
    assert_eq!(move_to(&b.join("x.adf"), &b).unwrap(), b.join("x.adf"));
}

#[test]
fn what_is_about_two_files_is_copied() {
    let dir = tree(&["a/x.adf", "a/x.pdf", "a/x.toml"]);
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    move_to(&a.join("x.pdf"), &b).unwrap();
    assert_eq!((names(&a), names(&b)), (vec!["x.adf".into(), "x.toml".into()], vec!["x.pdf".into(), "x.toml".into()]));
    // Together again.
    move_to(&a.join("x.adf"), &b).unwrap();
    assert_eq!((names(&a).len(), names(&b)), (0, vec!["x.adf".into(), "x.pdf".into(), "x.toml".into()]));
}

#[test]
fn nothing_is_written_over_or_lost() {
    let dir = tree(&["a/x.adf", "a/x.toml", "b/X.adf", "c/y.adf", "d/y.toml"]);
    let at = |name: &str| dir.path().join(name);
    assert_eq!(move_to(&at("a/x.adf"), &at("b")).unwrap(), at("b/x (2).adf"));
    assert_eq!(names(&at("b")), ["X.adf", "x (2).adf", "x (2).toml"]);
    // It would get what is about another.
    assert_eq!(move_to(&at("c/y.adf"), &at("d")).unwrap(), at("d/y (2).adf"));
    // Another would get what is about it.
    std::fs::write(at("d/z.d64"), "z").unwrap();
    std::fs::write(at("c/z.adf"), "z").unwrap();
    std::fs::write(at("c/z.toml"), "z").unwrap();
    assert_eq!(move_to(&at("c/z.adf"), &at("d")).unwrap(), at("d/z (2).adf"));
    assert!(move_to(&at("a/gone.adf"), &at("b")).is_err());
}

#[cfg(unix)]
#[test]
fn a_move_that_fails_leaves_all_where_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tree(&["a/x.adf", "a/x.toml"]);
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    let allow = |mode| std::fs::set_permissions(&a, std::fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    let moved = move_to(&a.join("x.adf"), &b);
    allow(0o700);
    assert!(moved.is_err());
    assert_eq!((names(&a).len(), names(&b).len()), (2, 0));
}

#[test]
fn the_trash_takes_files_and_directories_until_it_is_emptied() {
    let dir = tree(&["Desk/a.adf", "Desk/a.toml", "BookCase/Zzap/container.toml", "BookCase/Zzap/1.pdf", "Shelf/Zzap/b.adf"]);
    let local = dir.path();
    let trash = trash(local);
    assert_eq!(move_to(&local.join("Desk/a.adf"), &trash).unwrap(), trash.join("a.adf"));
    assert_eq!(names(&trash), ["a.adf", "a.toml"]);
    assert_eq!(move_dir(&local.join("BookCase/Zzap"), &trash).unwrap(), trash.join("Zzap"));
    // Another of that name.
    assert_eq!(move_dir(&local.join("Shelf/Zzap"), &trash).unwrap(), trash.join("Zzap (2)"));
    assert_eq!(names(&trash.join("Zzap")), ["1.pdf", "container.toml"]);
    assert_eq!(names(&trash.join("Zzap (2)")), ["b.adf"]);
    assert!(!local.join("BookCase/Zzap").exists() && names(&local.join("Desk")).is_empty());
    empty_trash(local).unwrap();
    assert!(!trash.exists() && local.join("Desk").is_dir());
    // There is none to empty.
    empty_trash(local).unwrap();
}

#[test]
fn a_group_goes_with_the_last_that_was_in_it() {
    let dir = tree(&["BookCase/A/80s/1.pdf", "BookCase/A/90s/1.pdf"]);
    let case = book_case(dir.path());
    let group = case.join("A");
    assert_ne!(hash(&case, &group.join("80s")), hash(&case, &case.join("B/80s")));
    for (name, stays) in [("80s", true), ("90s", false)] {
        move_dir(&group.join(name), &trash(dir.path())).unwrap();
        prune(&shelf(dir.path()), &group);
        prune(&case, &group);
        assert_eq!(group.exists(), stays);
    }
    prune(&case, &case);
    assert!(case.exists());
}
