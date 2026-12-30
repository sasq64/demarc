use crate::{Navigator, setup_navigator, setup_phone};
use database::{
    emu_file::EmuFile,
    files::{DbFilter, collect_db},
};
use indexmap::IndexMap;
use retro_ui::fuzzy_list::SortOrder;
use std::path::PathBuf;

#[test]
fn test_navigator() {
    let filter = DbFilter::default();
    let mut files = vec![];
    let path = PathBuf::from(env!("DEMARC_ROOT")).join("testdata/demos.txt");
    let name = collect_db(&path, &filter, &mut files).unwrap();
    assert_eq!(name, "Demozoo");
    let files: &'static [EmuFile] = files.leak();
    let dbs: IndexMap<String, &'static [EmuFile]> = [(name, files)].into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();

    navigator.goto("");
    println!(">>Root");
    for line in navigator.get_showing() {
        println!("{line}");
    }
    println!(">>Demozoo");
    navigator.goto("Demozoo");
    for line in navigator.get_showing() {
        println!("{line}");
    }
    println!(">>Demozoo/Parties");
    navigator.goto("Demozoo/Parties");
    for line in navigator.get_showing() {
        println!("{line}");
    }
    println!(">>Compos");
    navigator.goto("Demozoo/Parties/Evoke 2005");
    for line in navigator.get_showing() {
        println!("{line}");
    }
    println!(">>Demo");
    navigator.goto("Demozoo/Parties/Evoke 2005/Demo");
    for line in navigator.get_showing() {
        println!("{line}");
    }
}

fn db(text: &'static str) -> &'static [EmuFile] {
    let mut files = vec![];
    database::files::collect_db_text(text, &DbFilter::default(), &mut files);
    files.leak()
}

/// Every db registers under its own name and the root lists them in the
/// order they were given, each one navigable on its own.
#[test]
fn every_db_gets_its_own_root_entry() {
    let dbs: IndexMap<String, &'static [EmuFile]> = [
        (
            "Demozoo".to_string(),
            db("id:1\ttitle:A\tplatform:Amiga\tdownload:http://x/a.zip\n"),
        ),
        (
            "CSDb".to_string(),
            db("id:2\ttitle:B\tplatform:C64\tdownload:http://x/b.zip\n\
                id:3\ttitle:C\tplatform:C64\tdownload:http://x/c.zip\n"),
        ),
    ]
    .into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();

    navigator.goto("");
    assert_eq!(navigator.get_showing(), vec!["Demozoo", "CSDb"]);

    navigator.goto("CSDb/Platforms");
    assert_eq!(navigator.get_showing(), vec!["C64"]);

    navigator.goto("Demozoo/Platforms");
    assert_eq!(navigator.get_showing(), vec!["Amiga"]);
}

#[test]
fn csdb_root_lists_its_views() {
    let dbs: IndexMap<String, &'static [EmuFile]> = [
        (
            "CSDb".to_string(),
            db("id:1\ttitle:A\tcategory:Intro\tdownload:http://x/a.zip\n\
                id:2\ttitle:B\tcategory:Invitation\tdownload:http://x/b.zip\n\
                id:3\ttitle:C\tcategory:Demo\tdownload:http://x/c.zip\n"),
        ),
        (
            "Demozoo".to_string(),
            db("id:1\ttitle:A\tcategory:Demo\tdownload:http://x/a.zip\n"),
        ),
    ]
    .into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();

    navigator.goto("CSDb");
    assert_eq!(
        navigator.get_showing(),
        vec![
            "All",
            "Parties",
            "Categories",
            "Authors",
            "New Releases",
            "System"
        ]
    );

    navigator.goto("Demozoo");
    assert!(navigator.get_showing().contains(&"Awards".to_string()));
}

#[test]
fn phone_demozoo_root_has_no_awards() {
    let dbs: IndexMap<String, &'static [EmuFile]> = [(
        "Demozoo".to_string(),
        db("id:1\ttitle:A\tcategory:Demo\tdownload:http://x/a.zip\n"),
    )]
    .into();
    let mut navigator = Navigator::new();
    setup_phone(&mut navigator).unwrap();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();
    navigator.goto("Demozoo");
    assert_eq!(
        navigator.get_showing(),
        vec!["All", "Parties", "Platforms", "Categories", "Authors"]
    );
}

#[test]
fn playlist_shows_its_entries_directly() {
    let mut navigator = Navigator::new();
    navigator.add_playlist(
        "Favorites",
        db("id:1\ttitle:A\tauthor:G\tdownload:http://x/a.zip\n"),
    );
    setup_navigator(&IndexMap::new(), &mut navigator, &system_dir()).unwrap();

    navigator.goto("");
    assert_eq!(navigator.get_showing(), vec!["Favorites"]);
    navigator.goto("Favorites");
    assert_eq!(navigator.get_showing(), vec!["A / G"]);
}

#[test]
fn local_lists_files_only_when_there_are_some() {
    let dir = tempfile::tempdir().unwrap();
    let mut navigator = Navigator::new();
    navigator.add_local(dir.path());
    navigator.goto("");
    assert!(navigator.get_showing().is_empty());

    std::fs::write(dir.path().join("b.prg"), b"").unwrap();
    std::fs::write(dir.path().join("a.d64"), b"").unwrap();
    std::fs::write(dir.path().join(".hidden"), b"").unwrap();
    std::fs::write(dir.path().join("layout.toml"), b"").unwrap();
    navigator.add_local(dir.path());
    setup_navigator(&IndexMap::new(), &mut navigator, &system_dir()).unwrap();
    navigator.goto("");
    assert_eq!(navigator.get_showing(), vec!["Local"]);
    navigator.goto("Local");
    assert_eq!(navigator.get_showing(), vec!["a.d64", "b.prg"]);
}

#[test]
fn import_is_last_and_local_updates_while_open() {
    let dir = tempfile::tempdir().unwrap();
    let mut navigator = Navigator::new();
    navigator.show_import = true;
    navigator.add_playlist(crate::FAVORITES, &[]);
    navigator.go_root();
    assert!(navigator.at_root());
    assert_eq!(
        navigator.get_showing(),
        vec![crate::FAVORITES, crate::IMPORT]
    );

    std::fs::write(dir.path().join("a.d64"), b"").unwrap();
    navigator.add_local(dir.path());
    assert_eq!(
        navigator.get_showing(),
        vec![crate::LOCAL, crate::FAVORITES, crate::IMPORT]
    );

    navigator.goto(crate::LOCAL);
    assert!(!navigator.at_root());
    std::fs::write(dir.path().join("b.prg"), b"").unwrap();
    navigator.add_local(dir.path());
    assert_eq!(navigator.get_showing(), vec!["a.d64", "b.prg"]);

    for name in ["a.d64", "b.prg"] {
        std::fs::remove_file(dir.path().join(name)).unwrap();
    }
    navigator.add_local(dir.path());
    assert!(navigator.get_showing().is_empty());
    navigator.go_root();
    assert_eq!(
        navigator.get_showing(),
        vec![crate::FAVORITES, crate::IMPORT]
    );
}

#[test]
fn a_single_db_hides_the_root() {
    let dbs: IndexMap<String, &'static [EmuFile]> = [(
        "CSDb".to_string(),
        db("id:1\ttitle:A\tcategory:Demo\tdownload:http://x/a.zip\n"),
    )]
    .into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();
    navigator.go_root().enter(&["CSDb"]).enter(&["Categories"]);
    navigator.back().back();
    assert_eq!(navigator.current_path(), ["CSDb"]);
    navigator.forward().to_depth(0);
    assert_eq!(navigator.current_path(), ["CSDb"]);
}

#[test]
fn playlist_menu_and_refresh() {
    let mut navigator = Navigator::new();
    navigator.add_playlist(
        "Broken",
        db("id:1\ttitle:A\tauthor:G\tdownload:http://x/a.zip\n"),
    );
    setup_navigator(&IndexMap::new(), &mut navigator, &system_dir()).unwrap();
    navigator.go_root();
    navigator.goto("Broken");
    navigator.open_playlist_menu(0);
    assert_eq!(navigator.current_path(), ["Broken", "0"]);
    assert_eq!(navigator.get_showing()[1], "Open...");
    navigator.enter(&["dls"]);
    assert_eq!(navigator.get_showing(), vec!["a.zip"]);

    navigator.back().back();
    navigator.add_playlist("Broken", &[]);
    assert!(navigator.get_showing().is_empty());
    navigator.add_playlist("New", &[]);
    navigator.back();
    assert_eq!(navigator.get_showing(), vec!["Broken", "New"]);
}

#[test]
fn playlist_root_menu_deletes() {
    let mut navigator = Navigator::new();
    navigator.add_playlist("Old", &[]);
    navigator.add_playlist("Keep", &[]);
    setup_navigator(&IndexMap::new(), &mut navigator, &system_dir()).unwrap();
    navigator.go_root();
    navigator.open_playlist_root_menu("Old");
    assert_eq!(navigator.current_path(), ["Old"]);
    navigator.remove_playlist("Old");
    navigator.pop();
    assert_eq!(navigator.get_showing(), vec!["Keep"]);
}

#[test]
fn files_at_lists_entries_without_navigating() {
    let dbs: IndexMap<String, &'static [EmuFile]> = [(
        "Demozoo".to_string(),
        db("id:1\ttitle:A\tplatform:Amiga\tdownload:http://x/a.zip\n\
            id:2\ttitle:B\tplatform:C64\tdownload:http://x/b.zip\n"),
    )]
    .into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();
    navigator.go_root();

    let files = navigator.files_at("Demozoo/Platforms/C64").unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].get_meta("id"), "2");
    assert!(navigator.files_at("Demozoo/Platforms").unwrap().is_empty());
    assert!(navigator.files_at("Nope/Platforms").is_none());
    assert!(navigator.current_path().is_empty());
}

#[test]
fn awards_by_event_and_category() {
    let dbs: IndexMap<String, &'static [EmuFile]> = [(
        "Demozoo".to_string(),
        db("id:1\ttitle:A\tauthor:G\tdate:2007-05\tpouet:0,0,0,8,9\tdownload:http://x/a.zip\n\
            id:2\ttitle:B\tauthor:H\tdate:2024-01\tpouet:0,0,0,,19\tdownload:http://x/b.zip\n\
            id:3\ttitle:C\tauthor:I\tdate:2024-02\tpouet:0,0,0,19,\tdownload:http://x/c.zip\n\
            id:4\ttitle:D\tauthor:J\tparty:Revision 2024;Demo;1\tpouet:0,0,0,19,\tdownload:http://x/d.zip\n"),
    )]
    .into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();

    navigator.goto("Demozoo/Awards");
    assert_eq!(
        navigator.get_showing(),
        vec!["Scene.org 2008", "The Meteoriks 2025"]
    );
    navigator.goto("Demozoo/Awards/Scene.org 2008");
    assert_eq!(
        navigator.get_showing(),
        vec!["Best direction", "Most original concept"]
    );
    navigator.goto("Demozoo/Awards/The Meteoriks 2025/Best High-end demo");
    assert_eq!(navigator.get_showing(), vec!["C / I", "D / J", "B / H"]);

    let ids = |pattern| -> Vec<&str> {
        let files = navigator.files_under(pattern);
        files.iter().map(|f| f.get_meta("id")).collect()
    };
    assert_eq!(ids("Demozoo/Awards/Scene.org *"), vec!["1", "1"]);
    assert_eq!(ids("Demozoo/Awards/*2025"), vec!["3", "4", "2"]);
    assert_eq!(
        ids("Demozoo/Awards/Scene.org 2008/Best direction"),
        vec!["1"]
    );
    assert!(ids("Demozoo/Awards/Nope *").is_empty());
}

#[test]
fn compo_with_slash_in_name() {
    let dbs: IndexMap<String, &'static [EmuFile]> = [(
        "Demozoo".to_string(),
        db("id:1\ttitle:A\tauthor:G\tparty:Evoke 2005;Oldskool 4k/Intro;1\tdownload:http://x/a.zip\n"),
    )]
    .into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();

    navigator.goto("Demozoo/Parties/Evoke 2005");
    assert_eq!(navigator.get_showing(), vec!["Oldskool 4k/Intro"]);
    navigator.enter(&["Oldskool 4k/Intro"]);
    assert_eq!(navigator.current_path().len(), 4);
    assert_eq!(navigator.get_showing(), vec!["A / G"]);
    let files = navigator.files_under("Demozoo/Parties/Evoke 2005/*");
    assert_eq!(files.len(), 1);
}

#[test]
fn goto_replaces_the_stack_with_the_path() {
    let dbs: IndexMap<String, &'static [EmuFile]> = [(
        "Demozoo".to_string(),
        db("id:1\ttitle:A\tauthor:G\tparty:Evoke 2005;Demo;1\tdownload:http://x/a.zip\n"),
    )]
    .into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();
    navigator.go_root().enter(&["Demozoo"]).enter(&["Authors"]);

    navigator.goto("Demozoo/Parties/Evoke 2005");
    let paths: Vec<_> = navigator.stack.iter().map(|l| l.path.join("/")).collect();
    assert_eq!(
        paths,
        [
            "",
            "Demozoo",
            "Demozoo/Parties",
            "Demozoo/Parties/Evoke 2005"
        ]
    );
    assert_eq!(navigator.current().unwrap().title_select, 3);
    navigator.take_show();
    navigator.goto("Demozoo/Parties/Evoke 2005");
    assert!(navigator.take_show().is_some());
    navigator.back();
    assert_eq!(navigator.get_showing(), vec!["Evoke 2005"]);
    navigator.remember_state("x", None);
    navigator.back().enter(&["Parties"]);
    assert_eq!(navigator.stack.len(), 4);
    assert_eq!(navigator.current().unwrap().prompt, "x");
}

#[test]
fn shuffle_launches_and_is_undone_on_return() {
    let lines: String = (1..=20)
        .map(|i| format!("id:{i}\ttitle:T{i:02}\tauthor:G\tparty:Evoke 2005;Demo;{i}\tdownload:http://x/{i}.zip\n"))
        .collect();
    let dbs: IndexMap<String, &'static [EmuFile]> =
        [("Demozoo".to_string(), db(lines.leak()))].into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();
    navigator.goto("Demozoo/Parties/Evoke 2005/Demo");
    navigator.take_show();
    let normal = navigator.get_showing();

    let (file, _) = navigator.shuffle().unwrap();
    let shuffled = navigator.get_showing();
    assert_ne!(shuffled, normal);
    assert_eq!(navigator.current_launch.as_ref().unwrap().index, 0);
    assert!(shuffled[0].contains(file.game_info.title));

    let launch = navigator.current_launch.as_mut().unwrap();
    assert!(launch.has(1) && !launch.has(-1));
    assert_eq!(launch.index, 0);
    while launch.has(1) {
        launch.step(1, false).unwrap();
    }
    assert_eq!(launch.index, 19);
    assert!(launch.step(1, false).is_none());

    navigator.back();
    navigator.take_show();
    navigator.goto("Demozoo/Parties/Evoke 2005/Demo");
    assert_eq!(navigator.stack.len(), 5);
    navigator.take_show();
    assert_eq!(navigator.get_showing(), normal);
}

#[test]
fn glob() {
    use super::glob_match;
    assert!(glob_match("Scene.org *", "Scene.org 2010"));
    assert!(!glob_match("Scene.org *", "The Meteoriks 2025"));
    assert!(glob_match("*20*0", "Scene.org 2010"));
    assert!(glob_match("*", ""));
    assert!(!glob_match("a*b", "ab b c"));
    assert!(glob_match("exact", "exact"));
}

fn system_dir() -> PathBuf {
    PathBuf::from(env!("DEMARC_ROOT")).join("system")
}

#[test]
fn sorting_orders_the_list_until_changed() {
    let lines = "id:1\ttitle:b\tdate:2001-01-01\tpouet:0,9,2,,\tparty:P;Demo;1\tdownload:http://x/1.zip\n\
                 id:2\ttitle:C\tparty:P;Demo;2\tdownload:http://x/2.zip\n\
                 id:3\ttitle:A\tdate:2003-01-01\tpouet:0,9,1,,\tparty:P;Demo;3\tdownload:http://x/3.zip\n";
    let dbs: IndexMap<String, &'static [EmuFile]> = [("Demozoo".to_string(), db(lines))].into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();
    let titles = |n: &Navigator| -> String {
        let source = n.current().unwrap().source;
        let ids = source.search("", usize::MAX);
        ids.iter().map(|&id| source.get_lines(id).0).collect()
    };
    navigator.goto("Demozoo/Parties/P/Demo");
    navigator.take_show();
    assert_eq!(titles(&navigator), "bCA");
    for (order, want) in [
        (SortOrder::Title, "AbC"),
        (SortOrder::Date, "AbC"),
        (SortOrder::DateReversed, "bAC"),
        (SortOrder::Rank, "bCA"),
        (SortOrder::RankReversed, "ACb"),
    ] {
        navigator.sort(order);
        assert_eq!(titles(&navigator), want, "{order:?}");
        assert_eq!(navigator.current().unwrap().source.order(), order);
    }
    navigator.back();
    navigator.take_show();
    navigator.forward();
    navigator.take_show();
    assert_eq!(titles(&navigator), "ACb");
    assert!(navigator.shuffle().is_some());
    assert!(navigator.shuffle().is_some());

    navigator.goto("Demozoo/All");
    navigator.sort(SortOrder::Rank);
    assert_eq!(titles(&navigator), "AbC");
    navigator.sort(SortOrder::RankReversed);
    assert_eq!(titles(&navigator), "bAC");
}

#[test]
fn rows_show_the_year_or_in_a_compo_the_place() {
    let lines = "id:1\ttitle:A\tdate:2001-01-01\tparty:P;Demo;=1\tdownload:http://x/1.zip\n\
                 id:2\ttitle:B\tparty:P;Demo;\tdownload:http://x/2.zip\n";
    let dbs: IndexMap<String, &'static [EmuFile]> = [("Demozoo".to_string(), db(lines))].into();
    let mut navigator = Navigator::new();
    setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();
    for (path, want) in [
        ("Demozoo/All", ["2001", ""]),
        ("Demozoo/Parties/P/Demo", ["#1", ""]),
    ] {
        navigator.goto(path);
        for order in [SortOrder::Default, SortOrder::Title] {
            navigator.sort(order);
            let source = navigator.current().unwrap().source;
            let mut rows: Vec<_> = source
                .search("", usize::MAX)
                .into_iter()
                .map(|id| (source.get_lines(id).0, source.get_extra(id)))
                .collect();
            rows.sort();
            assert_eq!([&*rows[0].1, &*rows[1].1], want, "{path} {order:?}");
        }
    }
}

#[test]
fn peek_shows_the_neighbours_without_going_there() {
    let files = db("id:1\ttitle:A\tcategory:Demo\tdate:2001\n");
    let dbs: IndexMap<String, &'static [EmuFile]> = [("Db".into(), files)].into();
    let mut nav = Navigator::new();
    setup_navigator(&dbs, &mut nav, &system_dir()).unwrap();
    nav.go_root().enter(&["Db"]);
    // The root of a single db is skipped.
    assert!(nav.peek(-1).is_none());
    assert!(nav.peek(1).is_none());
    nav.enter(&["All"]);
    let pos = nav.pos;
    assert_eq!(nav.peek(-1).unwrap().title_select, pos as i32 - 1);
    assert_eq!(nav.pos, pos);
    nav.back();
    assert_eq!(nav.peek(1).unwrap().title_select, pos as i32);
    assert_eq!(nav.pos, pos - 1);
}

#[test]
fn tracked_music_is_listed_under_music() {
    let files = db(
        "id:1\ttitle:A\tauthor:G\tcategory:Tracked Music\tdownload:http://x/a.mod\n\
         id:2\ttitle:B\tauthor:G\tcategory:Music\tdownload:http://x/b.mod\n\
         id:3\ttitle:C\tauthor:G\tcategory:Streaming Music\tdownload:http://x/c.mp3\n",
    );
    let dbs: IndexMap<String, &'static [EmuFile]> = [("Demozoo".into(), files)].into();
    let mut nav = Navigator::new();
    setup_navigator(&dbs, &mut nav, &system_dir()).unwrap();
    nav.goto("Demozoo/Categories");
    assert_eq!(nav.get_showing(), vec!["Music", "Streaming Music"]);
    nav.goto("Demozoo/Categories/Music");
    assert_eq!(nav.get_showing(), vec!["A / G", "B / G"]);
}

mod open {
    use super::*;
    use crate::OpenStep;
    use std::io::Write;

    const PRG: &[u8] = &[0x01, 0x08, 0x60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

    fn d64(names: &[&str]) -> Vec<u8> {
        let mut data = vec![0u8; 683 * 256];
        let dir = 358 * 256;
        for (i, name) in names.iter().enumerate() {
            let entry = &mut data[dir + i * 32..][..32];
            entry[2] = 0x82;
            entry[30] = 1;
            entry[5..21].fill(0xa0);
            entry[5..5 + name.len()].copy_from_slice(name.as_bytes());
        }
        data
    }

    fn zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
        let mut zw = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            zw.start_file(*name, opts).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }

    fn path(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    fn local(entries: &[(&str, &[u8])]) -> (Navigator, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        zip(&dir.path().join("demo.zip"), entries);
        let mut navigator = Navigator::new();
        navigator.add_local(dir.path());
        navigator.go_root();
        (navigator, dir)
    }

    #[test]
    fn lists_the_files_then_the_programs_on_a_disk() {
        let disk = d64(&["ONE", "TWO"]);
        let (mut navigator, _dir) = local(&[
            ("a.prg", PRG),
            ("b.prg", PRG),
            ("disk.d64", &disk),
        ]);
        // One download: straight to its files.
        assert!(matches!(navigator.open(path(&["Local", "0"])), OpenStep::Shown));
        assert_eq!(navigator.current_path(), ["Local", "0", "demo.zip"]);
        assert_eq!(navigator.get_showing(), ["a.prg", "b.prg", "disk.d64"]);
        let file = navigator.files_at("Local/0/demo.zip").unwrap();
        assert_eq!(file.len(), 2);
        assert_eq!(file[1].get_meta(release_io::ARCHIVE_FILE), "b.prg");

        let disk = path(&["Local", "0", "demo.zip", "disk.d64"]);
        assert!(matches!(navigator.open(disk), OpenStep::Shown));
        assert_eq!(navigator.get_showing(), ["ONE", "TWO"]);
        let files = navigator.files_at("Local/0/demo.zip/disk.d64").unwrap();
        assert_eq!(files[1].get_meta("boot_name"), "TWO");
        assert_eq!(files[1].get_meta(release_io::ARCHIVE_FILE), "disk.d64");
    }

    #[test]
    fn a_lone_program_on_a_lone_disk_is_launched() {
        let disk = d64(&["ONLY"]);
        let (mut navigator, _dir) = local(&[("disk.d64", &disk)]);
        let OpenStep::Launch(file) = navigator.open(path(&["Local", "0"])) else {
            panic!("not launched");
        };
        assert_eq!(file.get_meta(release_io::ARCHIVE_FILE), "disk.d64");
        assert_eq!(file.get_meta("boot_name"), "");
        assert!(navigator.current_path().is_empty());
    }

    #[test]
    fn a_download_not_yet_fetched_is_asked_for() {
        let text = "id:1\ttitle:A\tplatform:C64\tdownload:http://example.invalid/a.zip;http://example.invalid/b.zip;http://example.invalid/a.sid\n";
        let dbs: IndexMap<String, &'static [EmuFile]> = [("Test".to_string(), db(text))].into();
        let mut navigator = Navigator::new();
        setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();
        navigator.go_root();
        assert!(matches!(navigator.open(path(&["Test", "All", "0"])), OpenStep::Shown));
        assert_eq!(navigator.get_showing(), ["a.zip", "b.zip"]);
        assert!(matches!(
            navigator.open(path(&["Test", "All", "0", "b.zip"])),
            OpenStep::Fetch("http://example.invalid/b.zip")
        ));
        assert!(matches!(navigator.open(path(&["Test", "Parties"])), OpenStep::Shown));
        assert_eq!(navigator.current_path(), ["Test", "Parties"]);
    }

    #[test]
    fn a_download_is_fetched_under_the_url_the_load_caches_it_by() {
        let text = "id:1\ttitle:A\tplatform:C64\tdownload:http://Example.invalid/a b.zip\n";
        let dbs: IndexMap<String, &'static [EmuFile]> = [("Test".to_string(), db(text))].into();
        let mut navigator = Navigator::new();
        setup_navigator(&dbs, &mut navigator, &system_dir()).unwrap();
        navigator.go_root();
        assert!(matches!(
            navigator.open(path(&["Test", "All", "0"])),
            OpenStep::Fetch("http://example.invalid/a%20b.zip")
        ));
    }
}

#[test]
fn a_reloaded_list_is_built_again_and_its_sublists_closed() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static BUILT: AtomicUsize = AtomicUsize::new(0);
    let mut navigator = Navigator::new();
    navigator.add_db(
        "CSDb",
        db("id:1\ttitle:A\tdownload:http://x/a.zip\tdownload:http://x/b.zip\n"),
    );
    navigator
        .register_db("CSDb", "Latest", |_, files| {
            BUILT.fetch_add(1, Ordering::Relaxed);
            Some(crate::PickerSource::new(files, None, crate::IconMode::All))
        })
        .unwrap();
    navigator.goto("CSDb/Latest");
    assert_eq!(navigator.get_showing(), vec!["A"]);
    navigator.goto("CSDb/Latest/0");
    assert_eq!(navigator.current_path(), ["CSDb", "Latest", "0"]);
    let built = BUILT.load(Ordering::Relaxed);

    navigator.reload(&["CSDb", "Latest"]);
    assert_eq!(navigator.current_path(), ["CSDb", "Latest"]);
    assert_eq!(navigator.stack.len(), 3);
    assert_eq!(navigator.get_showing(), vec!["A"]);
    assert_eq!(BUILT.load(Ordering::Relaxed), built + 1);
}
