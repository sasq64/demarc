use super::*;

fn pick(dir: &Path) -> Result<Option<PathBuf>> {
    let release = dir.file_stem().unwrap_or_default().to_string_lossy();
    pick_target(dir, &release, Accept::MachineConfigs)
}

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    write_bytes(dir, name, body.as_bytes())
}

fn write_bytes(dir: &Path, name: &str, body: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, body).unwrap();
    path
}

/// `.cfg` is a name half the world uses, so the sniff has to lean on the
/// `machine =` key rather than the extension.
#[test]
fn tells_a_machine_config_from_any_other_cfg() {
    let dir = tempfile::tempdir().unwrap();

    let cfg = write(
        dir.path(),
        "486.cfg",
        "machine = ami486\ncpu_family = i486dx\nmem_size = 16384\ngfxcard = tgui9440\n",
    );
    assert!(can_load(&cfg, Accept::MachineConfigs));

    // Section headers and spacing vary between hand-written configs.
    let spaced = write(dir.path(), "xt.cfg", "\n[Machine]\n  machine=ibmxt86\n");
    assert!(can_load(&spaced, Accept::MachineConfigs));

    // Some other emulator's settings file that happens to end in .cfg.
    let other = write(dir.path(), "other.cfg", "fullscreen = 1\nscale = 2\n");
    assert!(!can_load(&other, Accept::MachineConfigs));

    // A `machine` key with nothing after it configures no machine.
    let empty = write(dir.path(), "empty.cfg", "machine = \n");
    assert!(!can_load(&empty, Accept::MachineConfigs));

    // A key that merely starts with "machine" is not the machine key.
    let lookalike = write(dir.path(), "look.cfg", "machine_name = foo\n");
    assert!(!can_load(&lookalike, Accept::MachineConfigs));
}

/// An MZ header is not enough on its own: every Windows program has one
/// too, and DOSBox can run none of them.
#[test]
fn tells_a_dos_program_from_a_windows_one() {
    let dir = tempfile::tempdir().unwrap();

    // A DOS executable: `MZ`, and e_lfanew left as it comes.
    let mut dos = vec![0u8; 0x80];
    dos[..2].copy_from_slice(b"MZ");
    let dos = write_bytes(dir.path(), "demo.exe", &dos);
    assert!(can_load(&dos, Accept::MachineConfigs));

    // The same header in front of a PE image is a Windows program: never a
    // DOS one, and never this system's to start - see `super::windows`.
    let mut win = vec![0u8; 0x100];
    win[..2].copy_from_slice(b"MZ");
    win[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    win[0x80..0x84].copy_from_slice(b"PE\0\0");
    let win = write_bytes(dir.path(), "setup32.exe", &win);
    assert_eq!(exe_kind(&win), ExeKind::Windows);
    assert!(!is_dos_program(&win));
    assert!(!can_load(&win, Accept::MachineConfigs));

    // A DOS extender (LE/LX behind the stub) is how the demos were built.
    let mut dos4gw = vec![0u8; 0x100];
    dos4gw[..2].copy_from_slice(b"MZ");
    dos4gw[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    dos4gw[0x80..0x82].copy_from_slice(b"LE");
    let dos4gw = write_bytes(dir.path(), "dos4gw.exe", &dos4gw);
    assert!(can_load(&dos4gw, Accept::MachineConfigs));

    // An offset pointing past the end of the file is a DOS program with a
    // field it never set, not a Windows one whose image we failed to find.
    let mut stub = vec![0u8; 0x80];
    stub[..2].copy_from_slice(b"MZ");
    stub[0x3c..0x40].copy_from_slice(&0x1000u32.to_le_bytes());
    let stub = write_bytes(dir.path(), "stub.exe", &stub);
    assert!(is_dos_program(&stub));

    // A 64K intro packs the two headers into one: `e_lfanew` points at
    // 0x0c, so the PE header's own fields make up the rest of the DOS
    // header. Well inside it, and still a Windows program.
    let mut tiny = vec![0u8; 0x1000];
    tiny[..2].copy_from_slice(b"MZ");
    tiny[0x0c..0x10].copy_from_slice(b"PE\0\0");
    tiny[0x3c..0x40].copy_from_slice(&0x0cu32.to_le_bytes());
    let tiny = write_bytes(dir.path(), "intro64k.exe", &tiny);
    assert_eq!(exe_kind(&tiny), ExeKind::Windows);
    assert!(!is_dos_program(&tiny));

    // Not an executable at all.
    let text = write(dir.path(), "notes.exe", "just a text file\n");
    assert!(!can_load(&text, Accept::MachineConfigs));

    // `.com` has no header, only a size DOS could load into one segment.
    let com = write_bytes(dir.path(), "tiny.com", &[0xcd, 0x20]);
    assert!(can_load(&com, Accept::MachineConfigs));
    let huge = write_bytes(dir.path(), "big.com", &vec![0u8; 0x1_0000]);
    assert!(!can_load(&huge, Accept::MachineConfigs));
    let empty = write_bytes(dir.path(), "nothing.com", &[]);
    assert!(!can_load(&empty, Accept::MachineConfigs));
}

/// What a release directory holds is rarely one program, and the walk
/// order says nothing about which of them the release is.
#[test]
fn picks_what_the_release_means_to_start() {
    let dir = tempfile::tempdir().unwrap();

    let release = dir.path().join("crystal");
    fs::create_dir_all(&release).unwrap();
    let mut exe = vec![0u8; 0x80];
    exe[..2].copy_from_slice(b"MZ");
    // Reached first by the walk, and the last thing anyone wants to run.
    write_bytes(&release, "install.exe", &exe);
    write_bytes(&release, "crystal.exe", &exe);
    write_bytes(&release, "zzsetup.exe", &exe);

    let found = pick(&release).unwrap().unwrap();
    assert!(
        found.ends_with("crystal.exe"),
        "picked {found:?} out of the release"
    );

    // A machine config beside the programs describes the whole machine, so
    // it wins - and takes the release to 86Box rather than DOSBox.
    write(&release, "crystal.cfg", "machine = ami486\n");
    let found = pick(&release).unwrap().unwrap();
    assert!(found.ends_with("crystal.cfg"), "picked {found:?}");

    // Without a core for it, the program is what is left.
    let found = pick_target(&release, "crystal", Accept::Programs).unwrap();
    assert!(found.unwrap().ends_with("crystal.exe"));
}

/// A `.bat` beside the program is as often a wrapper printing the .NFO as
/// it is the way in, and the program starts the same without it.
#[test]
fn starts_the_program_rather_than_the_batch_file_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut exe = vec![0u8; 0x80];
    exe[..2].copy_from_slice(b"MZ");

    // Named so that neither of them wins on the release name.
    let release = dir.path().join("release");
    fs::create_dir_all(&release).unwrap();
    write(&release, "go.bat", "@echo off\r\ndemo.exe\r\n");
    write_bytes(&release, "trip.exe", &exe);
    let found = pick(&release).unwrap().unwrap();
    assert!(found.ends_with("trip.exe"), "picked {found:?}");
}

/// A DOS program was linked under a name DOS could type. Anything longer
/// than 8.3, or with a character DOS never had, was named by whatever
/// handled the release afterwards.
#[test]
fn prefers_a_program_with_a_name_dos_could_have_held() {
    let dir = tempfile::tempdir().unwrap();
    let mut exe = vec![0u8; 0x80];
    exe[..2].copy_from_slice(b"MZ");

    // Named so that neither wins on the release name, and the long one
    // written first so the walk reaches it before the program.
    let release = dir.path().join("release");
    fs::create_dir_all(&release).unwrap();
    write_bytes(&release, "read me first.exe", &exe);
    write_bytes(&release, "trip.exe", &exe);
    let found = pick(&release).unwrap().unwrap();
    assert!(found.ends_with("trip.exe"), "picked {found:?}");

    // It only breaks a tie: a program named after the release is still
    // what the release is, however that name looks.
    let named = dir.path().join("crystal demo");
    fs::create_dir_all(&named).unwrap();
    write_bytes(&named, "crystal demo.exe", &exe);
    write_bytes(&named, "trip.exe", &exe);
    let found = pick(&named).unwrap().unwrap();
    assert!(found.ends_with("crystal demo.exe"), "picked {found:?}");

    // And an installer stays an installer whatever its name looks like.
    let installer = dir.path().join("installer");
    fs::create_dir_all(&installer).unwrap();
    write_bytes(&installer, "install.exe", &exe);
    write_bytes(&installer, "the whole demo.exe", &exe);
    let found = pick(&installer).unwrap().unwrap();
    assert!(found.ends_with("the whole demo.exe"), "picked {found:?}");
}

/// A release prefixed with its group still names its program, and the
/// variant beside it is named something else.
#[test]
fn prefers_the_program_the_release_name_holds() {
    let dir = tempfile::tempdir().unwrap();

    let release = dir.path().join("yup-overhead");
    fs::create_dir_all(&release).unwrap();
    write_bytes(&release, "OVRHEADO.COM", &[0xc3]);
    write_bytes(&release, "OVERHEAD.COM", &[0xc3]);
    let found = pick(&release).unwrap().unwrap();
    assert!(found.ends_with("OVERHEAD.COM"), "picked {found:?}");
}

#[test]
fn knows_an_8_3_name_from_a_longer_one() {
    for name in ["demo.exe", "GO.BAT", "a.c", "trip_95.exe", "cw$dpmi.exe"] {
        assert!(is_simple_name(Path::new(name)), "{name} is an 8.3 name");
    }
    for name in [
        // Nine characters in the stem, four in the extension.
        "crystals1.exe",
        "seconddemo.exe",
        "demo.html",
        // Characters DOS never had in a name.
        "read me.exe",
        "démo.exe",
        "demo\u{2b50}.exe",
        // One dot, and on the right side of the name.
        "demo",
        ".exe",
        "readme.txt.exe",
    ] {
        assert!(!is_simple_name(Path::new(name)), "{name} is not 8.3");
    }
    assert!(is_simple_name(Path::new("crystal.exe")));
}

/// The extender is shipped beside the program that loads it, so it is the
/// one `.exe` in a release that never starts anything.
#[test]
fn passes_over_an_extender_shipped_beside_the_program() {
    let dir = tempfile::tempdir().unwrap();
    let mut exe = vec![0u8; 0x80];
    exe[..2].copy_from_slice(b"MZ");

    let release = dir.path().join("release");
    fs::create_dir_all(&release).unwrap();
    // Named so that neither wins on the release name, and written first so
    // that the walk reaches the extender before the demo.
    write_bytes(&release, "DOS4GW.EXE", &exe);
    write_bytes(&release, "trip.exe", &exe);
    let found = pick(&release).unwrap().unwrap();
    assert!(found.ends_with("trip.exe"), "picked {found:?}");

    // On its own it is still all there is to start.
    let bare = dir.path().join("bare");
    fs::create_dir_all(&bare).unwrap();
    write_bytes(&bare, "dos4gw.exe", &exe);
    let found = pick(&bare).unwrap().unwrap();
    assert!(found.ends_with("dos4gw.exe"), "picked {found:?}");
}

/// `dos4gw=true` says the release was packed without the extender it was
/// linked against, which means writing into the release — so it has to be
/// a copy of one.
#[test]
fn puts_the_extender_beside_a_release_asking_for_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut exe = vec![0u8; 0x80];
    exe[..2].copy_from_slice(b"MZ");

    let release = dir.path().join("crystal");
    fs::create_dir_all(release.join("data")).unwrap();
    write_bytes(&release, "crystal.exe", &exe);
    write(&release.join("data"), "tune.mod", "not really a module");

    // Without the option the release is started where it lies.
    let mut plain = WorkFile::new(release.clone());
    assert!(prepare(&mut plain, Accept::MachineConfigs).unwrap());
    assert_eq!(plain.path, release.join("crystal.exe"));
    assert!(!plain.is_temporary());

    let meta = HashMap::from([(META_DOS4GW.to_string(), "true".to_string())]);
    let mut wf = WorkFile::new_with_meta(release.clone(), meta);
    assert!(prepare(&mut wf, Accept::MachineConfigs).unwrap());

    // The whole release came along, data files and all, since that
    // directory is what DOSBox mounts as C:.
    assert!(wf.is_temporary(), "{:?} is not a copy", wf.path);
    assert!(wf.path.ends_with("crystal.exe"), "{:?}", wf.path);
    let copied = wf.path.parent().unwrap();
    assert!(copied.join("data").join("tune.mod").is_file());

    // Whatever happened, it did not happen in the user's own files.
    assert!(!release.join(DOS4GW_EXE).exists());

    // The extender itself is not ours to ship, so only check it landed
    // when there is one in the system dir to land.
    if dos4gw_source().is_file() {
        assert!(
            copied.join(DOS4GW_EXE).is_file(),
            "no extender in {copied:?}"
        );
    }
}

/// A release that packed its own extender keeps it: it is the version the
/// program was built against, and ours would overwrite it.
#[test]
fn keeps_an_extender_the_release_brought_itself() {
    let dir = tempfile::tempdir().unwrap();
    let source = write(dir.path(), "dos4gw.exe", "ours");

    let release = dir.path().join("release");
    fs::create_dir_all(&release).unwrap();
    // Lowercase here, uppercase in the copy we would make: the same file
    // to DOS, two files on this filesystem.
    write(&release, "dos4gw.exe", "theirs");
    let program = write(&release, "demo.exe", "MZ");

    place_extender(&WorkFile::new(program), &source).unwrap();
    assert_eq!(
        fs::read_to_string(release.join("dos4gw.exe")).unwrap(),
        "theirs"
    );
    assert_eq!(fs::read_dir(&release).unwrap().count(), 2);

    // With none there, the copy is made under the name DOS uses.
    let empty = dir.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    let program = write(&empty, "demo.exe", "MZ");
    place_extender(&WorkFile::new(program), &source).unwrap();
    assert_eq!(fs::read_to_string(empty.join(DOS4GW_EXE)).unwrap(), "ours");
}

#[test]
fn renames_a_long_named_program_in_a_copy() {
    let dir = tempfile::tempdir().unwrap();

    let release = dir.path().join("release");
    fs::create_dir_all(&release).unwrap();
    let mut exe = vec![0u8; 0x40];
    exe[..2].copy_from_slice(b"MZ");
    write_bytes(&release, "The Whole Demo (final).exe", &exe);
    write_bytes(&release, "thewhole.dat", &[0]);

    let mut wf = WorkFile::new(release.clone());
    assert!(prepare(&mut wf, Accept::MachineConfigs).unwrap());
    assert!(wf.is_temporary());
    assert!(wf.path.ends_with("THEWHOLE.EXE"), "{:?}", wf.path);
    assert!(wf.path.is_file());
    assert!(wf.path.with_file_name("thewhole.dat").is_file());
    assert!(release.join("The Whole Demo (final).exe").is_file());

    // A `boot_file` narrowed to the program still brings the release along.
    let meta = HashMap::from([(
        RELEASE_DIR.to_string(),
        release.to_string_lossy().into_owned(),
    )]);
    let mut wf = WorkFile::new_with_meta(release.join("The Whole Demo (final).exe"), meta);
    assert!(prepare(&mut wf, Accept::MachineConfigs).unwrap());
    assert!(wf.path.ends_with("THEWHOLE.EXE"), "{:?}", wf.path);
    assert!(wf.path.with_file_name("thewhole.dat").is_file());

    let taken = dir.path().join("taken");
    fs::create_dir_all(&taken).unwrap();
    let long = write_bytes(&taken, "longername.com", &[0xc3]);
    write_bytes(&taken, "LONGERNA.COM", &[0]);
    let renamed = give_dos_name(&long).unwrap();
    assert!(renamed.ends_with("LONGERN1.COM"), "{renamed:?}");
}

/// A `boot` with arguments is run from a batch file beside the program.
#[test]
fn starts_a_boot_command_from_a_batch_file() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("krom");
    fs::create_dir_all(&release).unwrap();
    let mut exe = vec![0u8; 0x40];
    exe[..2].copy_from_slice(b"MZ");
    write_bytes(&release, "DEMO.EXE", &exe);

    let meta = HashMap::from([(BOOT_COMMAND.to_string(), "dos4gw.exe demo.exe".to_string())]);
    let mut wf = WorkFile::new_with_meta(release.clone(), meta);
    assert!(prepare(&mut wf, Accept::MachineConfigs).unwrap());

    assert!(wf.is_temporary(), "{:?} is not a copy", wf.path);
    assert!(wf.path.ends_with(BOOT_BAT), "{:?}", wf.path);
    assert_eq!(
        fs::read_to_string(&wf.path).unwrap(),
        "dos4gw.exe demo.exe\r\n"
    );
    assert!(wf.path.with_file_name("DEMO.EXE").is_file());
    assert!(!release.join(BOOT_BAT).exists());
}

/// An INF `XL` archive behind a loader stub is unpacked beside it, and the
/// program its command names is what gets started.
#[test]
fn unpacks_an_xl_archive() {
    let scramble = |b: &[u8]| -> Vec<u8> {
        b.iter()
            .enumerate()
            .map(|(i, x)| x.wrapping_add(i as u8))
            .collect()
    };
    let entry = |name: &str, size: u32, offset: u32| {
        let mut e = [0u8; 32];
        e[..name.len()].copy_from_slice(name.as_bytes());
        e[16..20].copy_from_slice(&size.to_le_bytes());
        e[20..24].copy_from_slice(&offset.to_le_bytes());
        e
    };
    // A one-page stub: 0x40 bytes in its last (only) page
    let mut exe = vec![0u8; 0x40];
    exe[..6].copy_from_slice(&[b'M', b'Z', 0x40, 0, 1, 0]);
    let mut archive = b"XL\x02\x82\0\0\0\0".to_vec();
    archive.extend(2u16.to_le_bytes());
    archive.extend(1u16.to_le_bytes());
    archive.extend(16u32.to_le_bytes());
    let data = 16 + 2 * 32 + 0x8d;
    let dir = [
        entry("DEMO.EXE", 2, data),
        entry("../TUNE.MP3", 3, data + 2),
    ]
    .concat();
    archive.extend(scramble(&dir));
    let mut command = vec![0u8; 0x8d];
    command[..8].copy_from_slice(b"DEMO.EXE");
    archive.extend(scramble(&command));
    archive.extend(b"MZabc");
    exe.extend(archive);

    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    fs::create_dir_all(&release).unwrap();
    let path = write_bytes(&release, "INFYUME2.EXE", &exe);

    let start = xl_archive_start(&path).unwrap();
    assert_eq!(start, 0x40);
    assert_eq!(unpack_xl(&path, start).unwrap(), release.join("DEMO.EXE"));
    assert_eq!(fs::read(release.join("DEMO.EXE")).unwrap(), b"MZ");
    assert_eq!(fs::read(release.join("TUNE.MP3")).unwrap(), b"abc");
    assert!(!dir.path().join("TUNE.MP3").exists());

    let plain = write_bytes(&release, "PLAIN.EXE", &exe[..0x40]);
    assert_eq!(xl_archive_start(&plain), None);
}

#[test]
fn types_characters_on_a_us_keyboard() {
    assert_eq!(char_key('a'), Some(('a' as retro_key, false)));
    assert_eq!(char_key('A'), Some(('a' as retro_key, true)));
    assert_eq!(char_key('@'), Some(('2' as retro_key, true)));
    assert_eq!(char_key('\\'), Some(('\\' as retro_key, false)));
    assert_eq!(char_key('|'), Some(('\\' as retro_key, true)));
    assert_eq!(char_key('?'), Some(('/' as retro_key, true)));
    assert_eq!(char_key('å'), None);
}
