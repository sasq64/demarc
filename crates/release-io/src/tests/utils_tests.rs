use super::*;

fn slot(name: &str) -> Option<u32> {
    disk_slot(Path::new(name).file_stem()?.to_str()?).map(DiskSlot::number)
}

fn sorted(names: &[&str]) -> Vec<String> {
    let mut paths: Vec<PathBuf> = names.iter().map(PathBuf::from).collect();
    sort_disks(&mut paths);
    paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn strips_lha_filename_comments() {
    assert_eq!(
        strip_lha_comment("dcs-nons.exe%00from _Shape (@b112b.mtalo.ton.tut.fi)"),
        "dcs-nons.exe"
    );
    assert_eq!(
        strip_lha_comment("eld-sotd/eld-sotd.exe\0mail@host"),
        "eld-sotd/eld-sotd.exe"
    );
    assert_eq!(strip_lha_comment("plain.exe"), "plain.exe");
    assert_eq!(strip_lha_comment("%00only a comment"), "");
}

#[test]
fn numbers_disks() {
    assert_eq!(slot("disk3.adf"), Some(3));
    assert_eq!(slot("45degreesA.adf"), Some(1));
    assert_eq!(slot("3witches.dsk"), None);
    assert_eq!(slot("game_B.DMS"), Some(2));
    assert_eq!(slot("GOA.dsk"), None);
    assert_eq!(slot("disk2_[cr].adf"), Some(2));
    assert_eq!(slot("shadow1992.adf"), None);
}

#[test]
fn fills_first_slot_from_unnumbered_disks() {
    assert_eq!(
        sorted(&["extra.adf", "Space_disk2.adf", "space.adf"]),
        ["space.adf", "Space_disk2.adf", "extra.adf"]
    );
}

#[test]
fn prefers_digits_over_letters() {
    assert_eq!(
        sorted(&["disk_A.adf", "disk_1.adf", "disk_B.adf", "disk_2.adf"]),
        ["disk_1.adf", "disk_2.adf", "disk_A.adf", "disk_B.adf"]
    );
}

#[test]
fn sorts_plainly_when_every_disk_claims_the_same_slot() {
    // Nothing here numbers a disk, so the slot rules would only shuffle the
    // names: a digit outranking a letter, or a hole being filled.
    assert_eq!(
        sorted(&["red_A.adf", "blue_1.adf"]),
        ["blue_1.adf", "red_A.adf"]
    );
    assert_eq!(
        sorted(&["intro3.adf", "credits3.adf", "main3.adf"]),
        ["credits3.adf", "intro3.adf", "main3.adf"]
    );
}

#[test]
fn keeps_every_disk() {
    assert_eq!(
        sorted(&["b.adf", "a.adf"]),
        ["a.adf", "b.adf"],
        "nothing to sort by, but no disk may be dropped"
    );
}

#[test]
fn splits_entry_names_on_backslashes() {
    assert_eq!(
        entry_path(Path::new("/t"), "4k_in_5k\\intro.exe"),
        Some(PathBuf::from("/t/4k_in_5k/intro.exe"))
    );
}

#[test]
fn copy_dir_all_merges_ignoring_case() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::create_dir_all(src.path().join("C")).unwrap();
    fs::write(src.path().join("C/Echo"), "system").unwrap();
    fs::write(src.path().join("C/Dir"), "system").unwrap();
    fs::create_dir_all(dst.path().join("c")).unwrap();
    fs::write(dst.path().join("c/echo"), "disk").unwrap();

    copy_dir_all(src.path(), dst.path()).unwrap();

    let names: Vec<_> = fs::read_dir(dst.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(names, ["c"]);
    assert_eq!(
        fs::read_to_string(dst.path().join("c/echo")).unwrap(),
        "disk"
    );
    assert_eq!(fs::read_dir(dst.path().join("c")).unwrap().count(), 2);
    assert_eq!(
        fs::read_to_string(dst.path().join("c/Dir")).unwrap(),
        "system"
    );
}

#[test]
fn unpacks_a_tgz() {
    use std::io::Write;

    let mut header = [0u8; 512];
    header[..8].copy_from_slice(b"demo.prg");
    header[100..108].copy_from_slice(b"0000644\0");
    header[124..136].copy_from_slice(b"00000000004\0");
    header[148..156].fill(b' ');
    header[156] = b'0';
    header[257..265].copy_from_slice(b"ustar\x0000");
    let sum: u32 = header.iter().map(|b| u32::from(*b)).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    let mut tar = header.to_vec();
    tar.extend(b"\x60\x1aAB");
    tar.resize(2048, 0);

    let dir = tempfile::tempdir().unwrap();
    for name in ["DEMO.TGZ", "demo.tgz", "demo.tar.gz"] {
        let path = dir.path().join(name);
        let mut gz = flate2::write::GzEncoder::new(
            fs::File::create(&path).unwrap(),
            flate2::Compression::default(),
        );
        gz.write_all(&tar).unwrap();
        gz.finish().unwrap();
        let work = crate::unpack_release(&path, &Default::default()).unwrap();
        assert_eq!(
            fs::read(work.join("demo.prg")).unwrap(),
            b"\x60\x1aAB",
            "{name}"
        );
    }
}

#[test]
fn a_disk_comes_with_its_other_side() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name);
    for name in ["a.s1.d64", "a.s2.d64", "b.s1.d64", "c.d64"] {
        std::fs::write(path(name), "").unwrap();
    }
    assert_eq!(disk_sides(&path("a.s1.d64")), [path("a.s1.d64"), path("a.s2.d64")]);
    for alone in ["a.s2.d64", "b.s1.d64", "c.d64", "s1.d64", "\u{e5}s1.d64"] {
        assert_eq!(disk_sides(&path(alone)), [path(alone)]);
    }
}
