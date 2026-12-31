use super::*;

fn is_bootable(path: &Path) -> bool {
    let mut file = File::open(path).unwrap();
    for at in [0, BLOCK as u64] {
        let block = read(&mut file, at).unwrap();
        assert_eq!(block[..64].iter().fold(0u32, |sum, long| sum.wrapping_add(*long)), 0);
    }
    read(&mut file, BLOCK as u64).unwrap()[FLAGS_AT] & BOOTABLE != 0
}

fn put(path: &Path, at: u64, bytes: &[u8]) {
    let mut file = OpenOptions::new().write(true).open(path).unwrap();
    file.seek(SeekFrom::Start(at)).unwrap();
    file.write_all(bytes).unwrap();
}

fn a_name(name: &[u8], next: u32) -> Vec<u8> {
    let mut block = [0; BLOCK / 4];
    put_bytes(&mut block[108..], &[&[name.len() as u8], name, &[0; 3]].concat());
    block[124] = next;
    block.iter().flat_map(|long: &u32| long.to_be_bytes()).collect()
}

#[test]
fn a_drive_is_bootable_with_a_floppy_or_an_s_directory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("HardDrives/Amiga.hdf");
    let prepared = |has_floppy| {
        let bootable = prepare(&path, has_floppy).unwrap();
        assert_eq!(bootable, is_bootable(&path));
        bootable
    };
    assert!(!prepared(false) && prepared(true) && !prepared(false));
    assert_eq!(path.metadata().unwrap().len(), 100 << 20);
    put(&path, PARTITION, b"DOS\x03");
    assert!(!prepared(false));
    // As Format puts it there, with two names that have the same hash.
    let block = |no: u64| PARTITION + no * BLOCK as u64;
    let slot = (13 + b'S' as u64) % 72;
    put(&path, block(102_144) + (6 + slot) * 4, &7u32.to_be_bytes());
    put(&path, block(7), &a_name(b"Other", 8));
    assert!(!prepared(false));
    put(&path, block(8), &a_name(b"s", 0));
    assert!(prepared(false));
}

#[test]
fn a_drive_of_the_users_own_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("own.hdf");
    prepare(&path, false).unwrap();
    put(&path, VENDOR_AT as u64 * 4, b"COMMODOR");
    let before = std::fs::read(&path).unwrap();
    assert!(prepare(&path, false).unwrap());
    assert!(std::fs::read(&path).unwrap() == before);
    std::fs::write(&path, b"short").unwrap();
    assert!(prepare(&path, true).unwrap());
    assert_eq!(std::fs::read(&path).unwrap(), b"short");
}
