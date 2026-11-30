use super::*;

fn fake_tos(version: u16) -> Vec<u8> {
    let (base, size) = match version {
        0x100..=0x104 => (0xfc0000u32, 0x30000),
        0x300.. => (0xe00000, 0x80000),
        _ => (0xe00000, 0x40000),
    };
    let mut data = vec![0u8; size];
    data[..2].copy_from_slice(&[0x60, 0x2e]);
    data[2..4].copy_from_slice(&version.to_be_bytes());
    data[8..12].copy_from_slice(&base.to_be_bytes());
    data[0x14..0x18].copy_from_slice(&(base + 0x1000).to_be_bytes());
    data[0x1000..0x1004].copy_from_slice(&GEM_MAGIC.to_be_bytes());
    data
}

fn picked(have: &[u16], machine: &str) -> Option<String> {
    let dir = tempfile::tempdir().unwrap();
    for v in have {
        std::fs::write(dir.path().join(format!("{v:03x}")), fake_tos(*v)).unwrap();
    }
    let path = pick_image(&images_in(dir.path()), machine).ok()?;
    Some(path.file_name()?.to_str()?.to_owned())
}

#[test]
fn a_tos_is_known_by_its_contents() {
    for v in [0x100, 0x102, 0x104, 0x106, 0x162, 0x206, 0x306, 0x404] {
        assert_eq!(tos_version(&fake_tos(v)), Some(v));
    }
    let good = fake_tos(0x206);
    assert_eq!(tos_version(&good[..0x3ffff]), None, "cut short");
    let mut bad = good.clone();
    bad[0x1000] = 0;
    assert_eq!(tos_version(&bad), None, "no GEM magic");
    let mut bad = good.clone();
    bad[0x14] = 0xff;
    assert_eq!(tos_version(&bad), None, "pointer out of the ROM");
    let mut bad = good;
    bad[2] = 4;
    assert_eq!(tos_version(&bad), None, "4.x is twice the size");
    assert_eq!(tos_version(b""), None);
    assert_eq!(tos_version(&vec![0x60; 0x30000]), None);
}

#[test]
fn the_rom_is_chosen_for_the_machine() {
    let all = [0x100, 0x102, 0x104, 0x162, 0x206, 0x306, 0x404];
    assert_eq!(picked(&all, "st").unwrap(), "104");
    assert_eq!(picked(&all, "").unwrap(), "104");
    assert_eq!(picked(&all, "ste").unwrap(), "206");
    assert_eq!(picked(&all, "tt").unwrap(), "306");
    assert_eq!(picked(&all, "falcon").unwrap(), "404");
    assert_eq!(picked(&[0x100, 0x206], "st").unwrap(), "206");
}

#[test]
fn a_rom_for_another_machine_does_not_do() {
    assert_eq!(picked(&[0x404], "st"), None);
    assert_eq!(picked(&[0x404], "ste"), None);
    assert_eq!(picked(&[0x104], "ste"), None);
    assert_eq!(picked(&[0x104, 0x206], "falcon"), None);
    assert_eq!(picked(&[], "st"), None);
}

#[test]
fn missing_falcon_rom_is_named() {
    let missing = pick_image(&[], "falcon").unwrap_err();
    assert_eq!(missing.kind, RomKind::Tos);
    assert_eq!(missing.to_string(), "Missing TOS ROM: 4.04 (Falcon)");
}

#[test]
fn images_are_imported_once_whatever_their_name() {
    let from = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let dest = dest.path().join("tos");
    std::fs::write(from.path().join("My ROM.bin"), fake_tos(0x206)).unwrap();
    std::fs::write(from.path().join("falcon"), fake_tos(0x404)).unwrap();
    std::fs::write(from.path().join("tos104.img"), b"junk").unwrap();
    assert_eq!(import_tos(from.path(), &dest).unwrap(), 2);
    assert!(dest.join("tos206.img").is_file());
    assert!(dest.join("tos404.img").is_file());
    assert_eq!(import_tos(from.path(), &dest).unwrap(), 0);
}
