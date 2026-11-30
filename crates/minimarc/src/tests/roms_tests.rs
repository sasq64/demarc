use super::*;
use std::io::Write;

#[test]
fn roms_are_found_in_files_and_zips() {
    let from = tempfile::tempdir().unwrap();
    std::fs::write(from.path().join("a.rom"), b"rom a").unwrap();
    std::fs::write(
        from.path().join("huge"),
        vec![0u8; MAX_ROM_SIZE as usize + 1],
    )
    .unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(from.path().join("b.zip")).unwrap());
    zip.start_file("dir/b.rom", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"rom b").unwrap();
    zip.finish().unwrap();

    let mut found = vec![];
    for_each_rom(from.path(), |data, _| {
        found.push(data.to_vec());
        Ok(())
    })
    .unwrap();
    found.sort();
    assert_eq!(found, [b"rom a", b"rom b"]);
}
