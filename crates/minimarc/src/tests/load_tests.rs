use super::*;
use crate::platform::machine;
use database::emu_file::FileSource;
use std::path::Path;

fn root(rel: &str) -> PathBuf {
    Path::new(env!("DEMARC_ROOT")).join(rel)
}

#[test]
fn only_demo_categories_are_read() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("csdb.txt");
    std::fs::write(
        &db,
        "# CSDb database\n# Platform:C64\n\
         id:1\ttitle:Embryo\tauthor:Padua\tcategory:Demo\tdownload:https://x.org/a.zip\n\
         id:2\ttitle:Some Game +3\tauthor:Nobody\tcategory:Crack\tdownload:https://x.org/b.zip\n\
         id:3\ttitle:Tiny\tauthor:Padua\tcategory:4K Intro\tdownload:https://x.org/c.zip\n",
    )
    .unwrap();
    let (name, files) = read_db(&db).unwrap();
    assert_eq!(name, "CSDb");
    let titles: Vec<_> = files.iter().map(|f| f.game_info.title).collect();
    assert_eq!(titles, ["Embryo", "Tiny"]);
}

#[test]
fn entries_are_sorted_by_rating() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("csdb.txt");
    std::fs::write(
        &db,
        "# CSDb database\n# Platform:C64\n\
         id:1\ttitle:Unrated\tauthor:A\tcategory:Demo\tdownload:https://x.org/a.zip\n\
         id:2\ttitle:Good\tauthor:A\tcategory:Demo\trating:8.5\tdownload:https://x.org/b.zip\n\
         id:3\ttitle:Best\tauthor:A\tcategory:Demo\trating:9.7\tdownload:https://x.org/c.zip\n",
    )
    .unwrap();
    let (_, files) = read_db(&db).unwrap();
    let titles: Vec<_> = files.iter().map(|f| f.game_info.title).collect();
    assert_eq!(titles, ["Best", "Good", "Unrated"]);
}

#[test]
fn demos_come_first_among_equal_ratings() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("csdb.txt");
    std::fs::write(
        &db,
        "# CSDb database\n# Platform:C64\n\
         id:1\ttitle:Tune\tauthor:A\tcategory:Music\trating:9.0\tdownload:https://x.org/a.zip\n\
         id:2\ttitle:Onefiler\tauthor:A\tcategory:One-File Demo\trating:9.0\tdownload:https://x.org/b.zip\n\
         id:3\ttitle:Pic\tauthor:A\tcategory:Graphics\trating:9.7\tdownload:https://x.org/c.zip\n\
         id:4\ttitle:Big\tauthor:A\tcategory:Demo\trating:9.0\tdownload:https://x.org/d.zip\n",
    )
    .unwrap();
    let (_, files) = read_db(&db).unwrap();
    let titles: Vec<_> = files.iter().map(|f| f.game_info.title).collect();
    assert_eq!(titles, ["Pic", "Onefiler", "Big", "Tune"]);
}

#[test]
fn a_zipped_disk_set_is_prepared_for_vice() {
    let file = EmuFile {
        path: FileSource::Path(root("testdata/c64/Skaaneland.zip")),
        ..Default::default()
    };
    let demo = prepare(file).unwrap();
    assert_eq!(demo.work.path.extension().unwrap(), "m3u");
    assert_eq!(
        demo.work.get_meta_or("vice_cartridge", ""),
        "rr38ppal-auto.crt"
    );
    assert_eq!(demo.events, release_io::c64::FAST_LOAD_EVENTS);
    assert_eq!(demo.info, "");
}

#[test]
fn an_override_sets_meta_and_adds_its_keys() {
    use retro_core::libretro::RETROK_SPACE;

    let file = EmuFile {
        path: FileSource::Path(root("testdata/c64/Skaaneland.zip")),
        ..Default::default()
    };
    let over = Override {
        meta: [("vice_sid_extra", "0xd420"), ("c64_fast_load", "disabled")].into(),
        events: vec![(300, InputEvent::Key(RETROK_SPACE))],
        ..Default::default()
    };
    let demo = prepare_with(file, Some(&over)).unwrap();
    assert_eq!(demo.work.get_meta_or("vice_sid_extra", ""), "0xd420");
    assert!(!demo.work.has_meta("vice_cartridge"));
    assert_eq!(demo.events, [(300, InputEvent::Key(RETROK_SPACE))]);
}

#[test]
fn a_sid_tag_from_the_db_or_an_override_is_honored() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("csdb.txt");
    let zip = root("testdata/c64/Skaaneland.zip");
    std::fs::write(
        &db,
        "# CSDb database\n# Platform:C64\n\
         id:1\ttitle:A\tcategory:Demo\ttags:2sid\tdownload:https://x.org/a.zip\n",
    )
    .unwrap();
    let (_, files) = read_db(&db).unwrap();
    let mut file = files[0].clone();
    file.path = FileSource::Path(zip.clone());
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.work.get_meta_or("vice_sid_extra", ""), "0xd420");

    let file = EmuFile {
        path: FileSource::Path(zip),
        ..Default::default()
    };
    let over = Override {
        meta: [("tags", "3sid")].into(),
        ..Default::default()
    };
    let demo = prepare_with(file, Some(&over)).unwrap();
    let saves = PathBuf::from(demo.work.get_meta_or("save_dir", ""));
    assert!(saves.join("vicerc").exists());
}

#[test]
fn a_db_entry_is_keyed_for_overrides_and_described() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("csdb.txt");
    std::fs::write(
        &db,
        "# CSDb database\n# Platform:C64\n\
         id:197970\ttitle:Embryo\tauthor:Padua\tcategory:Demo\tdate:2020-10-31\t\
         download:https://x.org/a.zip\n",
    )
    .unwrap();
    let (_, files) = read_db(&db).unwrap();
    assert_eq!(files[0].demo_id(), DemoId::new("csdb", 197970));
    assert_eq!(info_text(&files[0]), "\"Embryo\"\nPadua (2020)\nC64 Demo");
}

#[test]
fn a_release_with_nothing_for_a_c64_is_an_error() {
    let file = EmuFile {
        path: FileSource::Path(root("testdata/demos.txt")),
        ..Default::default()
    };
    assert!(prepare(file).is_err());
}

#[test]
fn a_sid_tune_is_turned_into_a_prg() {
    let file = EmuFile {
        path: FileSource::Path(root("crates/psid64/testdata/hvsc/MUSICIANS/T/Test/Simple.sid")),
        ..Default::default()
    };
    let demo = prepare(file).unwrap();
    assert_eq!(demo.platform, Platform::C64);
    assert_eq!(demo.work.path.file_name().unwrap(), "Simple.prg");
    assert!(demo.work.path.starts_with(demo.work.temp_dir.as_ref().unwrap().path()));
}

#[test]
fn the_repo_overrides_parse_for_both_dbs() {
    let text = std::fs::read_to_string(root("system/overrides.toml")).unwrap();
    for db in ["csdb", "zoo"] {
        overrides::parse_for(&text, Some(db), crate::key_table::key_by_name).unwrap();
    }
}

#[test]
fn a_demozoo_amiga_disk_is_prepared_for_amiberry() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("demozoo-amiga.txt");
    std::fs::write(
        &db,
        "# Demozoo release database (https://demozoo.org/)\n# amiga_model:date\n\
         id:7\ttitle:Rebels\tauthor:Rebels\tdate:1989\tplatform:Amiga\tcategory:Demo\t\
         download:https://x.org/a.zip\n",
    )
    .unwrap();
    let (_, files) = read_db(&db).unwrap();
    let mut file = files[0].clone();
    file.path = FileSource::Path(root("testdata/amiga/rebels.adf"));
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.platform, Platform::Amiga);
    assert_eq!(demo.platform.info().core, "amiberry");
    assert_eq!(
        demo.work.get_meta_or("amiberry_kickstart", ""),
        "kick33180.A500"
    );
    assert_eq!(demo.work.get_meta_or("amiberry_jit", ""), "disabled");
    assert!(demo.info.ends_with("Amiga Demo"), "{}", demo.info);
}

fn demozoo_file(line: &str) -> EmuFile {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("demozoo-amiga.txt");
    std::fs::write(&db, format!("# Demozoo release database\n{line}\n")).unwrap();
    read_db(&db).unwrap().1[0].clone()
}

#[test]
fn modules_go_to_the_tracker_that_loads_them() {
    assert_eq!(tracker_core(Path::new("a/Song.MOD")), Some(PROTRACKER_CORE));
    assert_eq!(tracker_core(Path::new("mod.intro")), Some(PROTRACKER_CORE));
    assert_eq!(tracker_core(Path::new("tune.xm")), Some(FASTTRACKER_CORE));
    assert_eq!(tracker_core(Path::new("x.s3m")), Some(FASTTRACKER_CORE));
    assert_eq!(tracker_core(Path::new("tune.it")), None);
    assert_eq!(tracker_core(Path::new("model.txt")), None);
}

#[test]
fn a_tracked_tune_is_prepared_for_its_tracker() {
    let dir = tempfile::tempdir().unwrap();
    let song = dir.path().join("tune.xm");
    std::fs::write(&song, b"Extended Module: ").unwrap();
    let mut file = demozoo_file(
        "id:1\ttitle:Tune\tauthor:A\tcategory:Tracked Music\tdownload:https://x.org/tune.xm",
    );
    file.path = FileSource::Path(song);
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.platform, Platform::Tracker(FASTTRACKER_CORE));
    assert_eq!(demo.work.path.file_name().unwrap(), "tune.xm");
    assert!(demo.picture.is_none());
    assert!(demo.info.ends_with("\nTracked Music"), "{}", demo.info);
}

#[test]
fn amiga_graphics_are_decoded_into_a_picture() {
    let mut file = demozoo_file(
        "id:2\ttitle:Pic\tauthor:A\tplatform:Amiga\tcategory:Graphics\tdownload:https://x.org/a.iff",
    );
    file.path = FileSource::Path(root("testdata/iffILBM/24.iff"));
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.platform, Platform::Picture);
    let pic = demo.picture.unwrap();
    assert_eq!(pic.pixels.len(), (pic.width * pic.height) as usize);
    assert!(pic.width > 0);
}

#[test]
fn a_picture_cycles_its_colors() {
    let mut pic = decode_picture(&root("testdata/test.iff")).unwrap();
    let before = pic.pixels.clone();
    assert!((0..60).any(|_| pic.advance()));
    assert_ne!(pic.pixels, before);

    let mut still = decode_picture(&root("testdata/iffILBM/24.iff")).unwrap();
    assert!(!(0..60).any(|_| still.advance()));
}

#[test]
fn c64_graphics_and_music_stay_with_vice() {
    for category in ["Graphics", "Music"] {
        let file = EmuFile {
            platforms: vec!["C64"].into(),
            categories: vec![category].into(),
            ..Default::default()
        };
        assert_eq!(Platform::of(&file), Platform::C64);
    }
}

#[test]
fn a_dos_program_is_prepared_for_dosbox() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("trip");
    std::fs::create_dir(&release).unwrap();
    let mut exe = vec![0u8; 0x80];
    exe[..2].copy_from_slice(b"MZ");
    std::fs::write(release.join("TRIP.EXE"), &exe).unwrap();
    let mut file = demozoo_file(
        "id:3\ttitle:Trip\tauthor:A\tplatform:MS-Dos\tcategory:Demo\tdownload:https://x.org/a.zip",
    );
    file.path = FileSource::Path(release);
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.platform, Platform::Dos);
    assert_eq!(demo.platform.info().core, "dosbox_pure");
    assert!(demo.work.path.ends_with("TRIP.EXE"), "{:?}", demo.work.path);
    assert_eq!(demo.work.get_meta_or("dosbox_pure_gus", ""), "true");
    assert_eq!(demo.work.get_meta_or("dosbox_pure_cycles", ""), "max");
    assert_eq!(
        demo.work.get_meta_or("dosbox_pure_cycles_max", ""),
        "200000"
    );
    assert!(demo.info.ends_with("MS-DOS Demo"), "{}", demo.info);
}

fn atari_file(platform: &str) -> EmuFile {
    demozoo_file(
        format!("id:5\ttitle:St\tauthor:A\tdate:1990\tplatform:{platform}\tcategory:Demo\tdownload:https://x.org/a.zip")
            .leak(),
    )
}

#[test]
fn an_st_floppy_is_prepared_for_hatari() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("DEMO.MSA"), "floppy").unwrap();
    let mut file = atari_file("Atari ST");
    file.path = FileSource::Path(dir.path().to_owned());
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.platform, Platform::AtariSt);
    assert_eq!(demo.platform.info().core, "hatari");
    assert!(demo.work.path.ends_with("DEMO.MSA"), "{:?}", demo.work.path);
    assert_eq!(demo.work.get_meta_or("hatari_borders", ""), "enabled");
    assert!(demo.info.ends_with("Atari ST Demo"), "{}", demo.info);
}

#[test]
fn an_st_program_is_prepared_as_an_ste_hard_drive() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("DEMO.PRG"), [0x60, 0x1a, 0, 0]).unwrap();
    let mut file = atari_file("Atari ST");
    file.path = FileSource::Path(dir.path().to_owned());
    let demo = prepare_with(file, None).unwrap();
    assert!(demo.work.path.ends_with("harddrive.gem"));
    assert_eq!(machine(&demo.work), "ste");
}

#[test]
fn only_a_falcon_release_expects_a_falcon() {
    let falcon = atari_file("Atari Falcon");
    assert_eq!(Platform::of(&falcon), Platform::AtariSt);
    assert_eq!(expected_machine(&falcon, None), "falcon");
    let both = atari_file("Atari ST;Atari Falcon");
    assert_eq!(expected_machine(&both, None), "st");
    let over = Override {
        meta: [("hatari_machinetype", "falcon")].into(),
        ..Default::default()
    };
    assert_eq!(expected_machine(&both, Some(&over)), "falcon");
}

#[test]
fn a_spectrum_tape_is_prepared_for_fuse() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("DEMO.TAP"), "x").unwrap();
    let mut file = demozoo_file(
        "id:4\ttitle:Zx\tauthor:A\tplatform:ZX Spectrum\tcategory:Demo\tdownload:https://x.org/a.zip",
    );
    file.path = FileSource::Path(dir.path().to_owned());
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.platform, Platform::Spectrum);
    assert_eq!(demo.platform.info().core, "fuse");
    assert!(demo.work.path.ends_with("DEMO.TAP"), "{:?}", demo.work.path);
    assert_eq!(demo.work.get_meta_or("fuse_machine", ""), "Spectrum 128K");
    assert!(demo.info.ends_with("ZX Spectrum Demo"), "{}", demo.info);
}

#[test]
fn an_atari_8_bit_program_is_prepared_for_atari800() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("DEMO.XEX"),
        [0xff, 0xff, 0, 0x20, 1, 0x20, 0],
    )
    .unwrap();
    let mut file = demozoo_file(
        "id:5\ttitle:Xl\tauthor:A\tplatform:Atari XL\tcategory:Demo\tdownload:https://x.org/a.zip",
    );
    file.path = FileSource::Path(dir.path().to_owned());
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.platform, Platform::AtariXl);
    assert_eq!(demo.platform.info().core, "atari800");
    assert!(demo.work.path.ends_with("DEMO.XEX"), "{:?}", demo.work.path);
    assert_eq!(demo.work.get_meta_or("atari800_ntscpal", ""), "PAL");
    assert!(demo.info.ends_with("Atari XL Demo"), "{}", demo.info);
}

#[test]
fn an_amstrad_disk_is_prepared_for_cap32() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("DEMO.DSK"), "MV - CPCEMU Disk-File").unwrap();
    let mut file = demozoo_file(
        "id:6\ttitle:Cpc\tauthor:A\tplatform:Amstrad CPC\tcategory:Demo\tdownload:https://x.org/a.zip",
    );
    file.path = FileSource::Path(dir.path().to_owned());
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.platform, Platform::Cpc);
    assert_eq!(demo.platform.info().core, "cap32");
    assert!(demo.work.path.ends_with("DEMO.DSK"), "{:?}", demo.work.path);
    assert!(demo.info.ends_with("Amstrad CPC Demo"), "{}", demo.info);
}

#[test]
fn a_tic80_cartridge_is_prepared_for_tic80() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("demo.tic"), "cart").unwrap();
    let mut file = demozoo_file(
        "id:7\ttitle:Tic\tauthor:A\tplatform:Tic-80\tcategory:Demo\tdownload:https://x.org/a.zip",
    );
    file.path = FileSource::Path(dir.path().to_owned());
    let demo = prepare_with(file, None).unwrap();
    assert_eq!(demo.platform, Platform::Tic80);
    assert_eq!(demo.platform.info().core, "tic80");
    assert!(demo.work.path.ends_with("demo.tic"), "{:?}", demo.work.path);
    assert!(demo.info.ends_with("TIC-80 Demo"), "{}", demo.info);
}

#[test]
fn a_zx_next_release_is_not_a_spectrum_one() {
    let file = EmuFile {
        platforms: vec!["ZX Next"].into(),
        ..Default::default()
    };
    assert_ne!(Platform::of(&file), Platform::Spectrum);
}

#[test]
fn a_slow_fixed_dos_speed_is_kept() {
    let mut work = WorkFile::new("demo.exe");
    work.set_meta("dosbox_pure_cycles", "14000");
    cap_cycles(&mut work);
    assert_eq!(work.get_meta_or("dosbox_pure_cycles", ""), "14000");
    assert!(!work.has_meta("dosbox_pure_cycles_max"));
}

#[cfg(feature = "quest")]
#[test]
fn a_release_has_as_many_disk_images_as_its_emulator_gets() {
    let dir = tempfile::tempdir().unwrap();
    for (count, name) in ["side1.d64", "side2.d64", "side3.d64"].into_iter().enumerate() {
        std::fs::write(dir.path().join(name), vec![0; 174848]).unwrap();
        let source = FileSource::Path(dir.path().to_owned());
        let (work, _, path) = download(source, Platform::C64, &HashMap::new(), None).unwrap();
        assert_eq!(disk_images(&work).unwrap().len(), count + 1);
        assert_eq!(path, dir.path());
    }
}

#[cfg(feature = "quest")]
#[test]
fn a_floppy_loads_with_the_other_disks_of_its_game() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["game1.adf", "game2.adf", "game2.jpg", "eod.dd64"] {
        let mut data = name.as_bytes().to_vec();
        data.resize(174848, b' ');
        if name == "eod.dd64" {
            data = [data.clone(), vec![b' '; 174848]].concat();
        }
        std::fs::write(dir.path().join(name), data).unwrap();
    }
    let all = crate::disks::all(dir.path());
    for (base, core, images) in [
        ("game2", amiga::CORE_NAME_AMIBERRY, ["game1.adf", "game2.adf"]),
        ("eod", "vice_x64sc", ["eod.dd64", ""]),
    ] {
        let disk = all.iter().find(|disk| disk.base == base).unwrap();
        let file = crate::disks::with_images(&disk.file, &crate::disks::game_images(disk, all.iter()));
        let platform = Platform::of(&file);
        let (work, platform, _) = download(file.path.clone(), platform, &release_meta(&file, None), None).unwrap();
        assert_eq!(platform.info().core, core);
        let texts = disk_images(&work).unwrap().into_iter().map(|path| std::fs::read_to_string(path).unwrap());
        assert_eq!(texts.map(|text| text.trim().to_owned()).collect::<Vec<_>>(), images);
    }
}
