use super::*;

/// A blank 35 track image with `files` (name, type) in its directory.
pub(crate) fn image(files: &[(&str, u8)]) -> Vec<u8> {
    let mut data = vec![0u8; 683 * SECTOR];
    let mut at = offset(18, 1).unwrap();
    for (i, (name, kind)) in files.iter().enumerate() {
        if i > 0 && i % 8 == 0 {
            let next = (18, 1 + (i / 8) as u8);
            data[at] = next.0;
            data[at + 1] = next.1;
            at = offset(next.0, next.1).unwrap();
        }
        let entry = &mut data[at + (i % 8) * 32..][..32];
        entry[2] = *kind;
        entry[30] = (!name.starts_with("ART")) as u8;
        entry[5..21].fill(0xa0);
        entry[5..5 + name.len()].copy_from_slice(name.as_bytes());
    }
    data
}

#[test]
fn lists_the_programs_on_every_directory_sector() {
    let mut files: Vec<(String, u8)> = (0..10).map(|i| (format!("PART {i}"), 0x82)).collect();
    files.insert(1, ("NOTES".into(), 0x81));
    files.insert(2, ("DELETED".into(), 0x02));
    files.insert(3, ("ART".into(), 0x82));
    let files: Vec<(&str, u8)> = files.iter().map(|(n, k)| (n.as_str(), *k)).collect();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("disk.d64");
    std::fs::write(&path, image(&files)).unwrap();
    let names = prg_names(&path).unwrap();
    let want: Vec<String> = (0..10).map(|i| format!("PART {i}")).collect();
    assert_eq!(names, want);
}

#[test]
fn untypeable_characters_become_wildcards() {
    assert_eq!(name(b"A\x12B\xa0\xa0"), "A?B");
}
