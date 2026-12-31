use super::*;

fn a_boot(platform: Platform, retro_replay: bool, dir: &Path) -> Result<Demo> {
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    boot(&Boot { platform, retro_replay, disk: None, hard_drive: dir.join("HardDrives/Amiga.hdf") })
}

#[test]
fn an_amiga_starts_as_an_a1200_with_its_hard_drive() {
    let dir = tempfile::tempdir().unwrap();
    let demo = a_boot(Platform::Amiga, false, dir.path()).unwrap();
    assert!(demo.booted.unwrap().waits);
    let config = std::fs::read_to_string(&demo.work.path).unwrap();
    let drive = dir.path().join("HardDrives/Amiga.hdf");
    assert!(config.contains(&format!("hardfile2=rw,DH0:{},", drive.display())) && drive.is_file(), "{config}");
    assert_eq!(demo.work.get_meta_or("amiberry_model", ""), "A1200OG");
}

#[test]
fn a_c64_has_only_the_cartridge_that_is_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let cartridge = |is_in| {
        let demo = a_boot(Platform::C64, is_in, dir.path()).unwrap();
        assert!(demo.events.is_empty() && demo.work.path.as_os_str().is_empty());
        demo.work.get_meta_or("vice_cartridge", "")
    };
    assert_eq!(cartridge(false), "");
    assert_eq!(cartridge(true), RETRO_REPLAY);
    assert!(retro_core::system_dir().join("vice/C64").join(RETRO_REPLAY).is_file());
}

#[test]
fn a_running_c64_gets_disks_only() {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let sides = ["s1", "s2"].map(|side| {
        let name = format!("testdata/c64/cd/The_Violators-CD_{side}.d64");
        std::fs::read(Path::new(env!("DEMARC_ROOT")).join(name)).unwrap()
    });
    let read = |name: &str, flipped| std::fs::read(c64_disk(&at(name), flipped).unwrap().path).unwrap();
    std::fs::write(at("both.dd64"), sides.concat()).unwrap();
    std::fs::write(at("one.d64"), &sides[0]).unwrap();
    assert!(read("both.dd64", false) == sides[0] && read("both.dd64", true) == sides[1]);
    assert!(read("one.d64", true) == sides[0]);

    std::fs::write(at("intro.prg"), b"\x01\x08\x0b\x08\x0a\0\x9e2061\0\0\0\x60").unwrap();
    let disk = c64_disk(&at("intro.prg"), false).unwrap();
    assert_eq!(release_io::d64::prg_names(&disk.path).unwrap(), ["INTRO"]);
    std::fs::write(at("cartridge.crt"), b"C64 CARTRIDGE   ").unwrap();
    assert!(c64_disk(&at("cartridge.crt"), false).is_err());
}

#[test]
fn a_c64_starts_with_the_disk_that_is_in_its_drive() {
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let image = Path::new(env!("DEMARC_ROOT")).join("testdata/c64/cd/The_Violators-CD_s1.d64");
    let start = Boot { disk: Some((image, false)), ..Boot::new(Platform::C64, true) };
    let demo = boot(&start).unwrap();
    assert!(demo.booted.unwrap().has_disk && demo.work.path.is_file());
    // Not what a release has.
    assert_eq!(demo.work.get_meta_or("vice_cartridge", ""), RETRO_REPLAY);
    assert_eq!(demo.work.get_meta_or("vice_autostart", ""), "disabled");
    let demo = boot(&Boot { retro_replay: false, ..start }).unwrap();
    assert_eq!(demo.work.get_meta_or("vice_cartridge", ""), "");
}
