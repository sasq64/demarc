use super::*;
use std::io::Write;

fn zip_with(path: &Path, entries: &[(&str, &[u8])]) {
    let mut zw = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in entries {
        zw.start_file(*name, opts).unwrap();
        zw.write_all(data).unwrap();
    }
    zw.finish().unwrap();
}

const PRG: &[u8] = &[0x01, 0x08, 0x60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

#[test]
fn release_files_lists_what_a_c64_can_start() {
    let dir = tempfile::tempdir().unwrap();
    let zip = dir.path().join("demo.zip");
    zip_with(
        &zip,
        &[("a.prg", PRG), ("info.txt", b"hello there"), ("sub/b.prg", PRG)],
    );
    assert_eq!(release_files(&zip, true).unwrap(), ["a.prg", "sub/b.prg"]);
    assert_eq!(
        release_files(&zip, false).unwrap(),
        ["a.prg", "info.txt", "sub/b.prg"]
    );
}

#[test]
fn release_files_of_a_bare_program_is_the_program() {
    let dir = tempfile::tempdir().unwrap();
    let prg = dir.path().join("demo.prg");
    std::fs::write(&prg, PRG).unwrap();
    assert_eq!(release_files(&prg, true).unwrap(), ["demo.prg"]);
}

#[test]
fn archive_file_narrows_the_release_to_one_file() {
    let dir = tempfile::tempdir().unwrap();
    let zip = dir.path().join("demo.zip");
    zip_with(&zip, &[("a.prg", PRG), ("sub/b.prg", PRG)]);
    let meta = HashMap::from([(ARCHIVE_FILE.to_string(), "sub/b.prg".to_string())]);
    let wf = unpack_release(&zip, &meta).unwrap();
    assert!(wf.path.ends_with("sub/b.prg"));
    assert!(wf.has_meta(RELEASE_DIR));
}
