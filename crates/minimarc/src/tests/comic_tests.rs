use std::io::Write;

use super::*;

/// A page of one colour as a PNG.
fn png(size: (u32, u32), color: [u8; 4]) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    RgbaImage::from_pixel(size.0, size.1, Rgba(color)).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn zip(path: &Path, files: &[(&str, Vec<u8>)]) {
    let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
    for (name, bytes) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn the_pages_are_the_pictures_by_number() {
    let dir = tempfile::tempdir().unwrap();
    // Named as the other kind.
    let path = dir.path().join("a.cbr");
    let grey = |v| png((20, 30), [v, v, v, 255]);
    zip(
        &path,
        &[
            ("ComicInfo.xml", b"<x/>".to_vec()),
            ("a/page10.png", grey(10)),
            ("a/page2.PNG", grey(2)),
            ("a/page1.png", png((20, 30), [0, 0, 0, 0])),
            ("__MACOSX/a/._page1.png", b"x".to_vec()),
        ],
    );
    let comic = Comic::open(&path).unwrap();
    assert_eq!(comic.pages(), 3);
    let first = |page| comic.page(page).unwrap().get_pixel(0, 0).0;
    // What can be seen through is white.
    assert_eq!([first(0), first(1), first(2)], [[255; 4], [2, 2, 2, 255], [10, 10, 10, 255]]);
    assert!(comic.page(3).is_err());
    zip(&path, &[("a.txt", b"x".to_vec())]);
    assert!(Comic::open(&path).is_err());
    let document = |files: &[(&str, Vec<u8>)]| {
        zip(&path, files);
        crate::documents::open(&path, &Default::default(), false, |_, _, _, _| 0.02)
    };
    let document = document(&[("1.png", grey(9)), ("2.png", grey(8))]).unwrap();
    assert!(document.is_magazine && document.pages == 2);
    assert!((document.size.1 - HEIGHT).abs() < 0.001 && (document.size.0 - HEIGHT / 1.5).abs() < 0.001);
    assert_eq!((document.cover.pixels[0], document.back.pixels[0]), (9, 8));
}

/// A RAR 4 with its files as they are.
fn rar(path: &Path, files: &[(&str, Vec<u8>)]) {
    let block = |head: Vec<u8>| [&(crc32fast::hash(&head) as u16).to_le_bytes()[..], &head].concat();
    let mut out = b"Rar!\x1a\x07\0".to_vec();
    out.extend(block(vec![0x73, 0, 0, 13, 0, 0, 0, 0, 0, 0, 0]));
    for (name, bytes) in files {
        let size = (bytes.len() as u32).to_le_bytes();
        let mut head = vec![0x74, 0, 0x80];
        head.extend((32 + name.len() as u16).to_le_bytes());
        head.extend([size, size].concat());
        head.push(3);
        head.extend(crc32fast::hash(bytes).to_le_bytes());
        // The time, the version, "stored", and the length of the name.
        head.extend([0, 0, 0x21, 0, 20, 0x30]);
        head.extend((name.len() as u16).to_le_bytes());
        head.extend(0o100644u32.to_le_bytes());
        head.extend(name.as_bytes());
        out.extend(block(head));
        out.extend(bytes);
    }
    out.extend(block(vec![0x7b, 0, 0x40, 7, 0]));
    std::fs::write(path, out).unwrap();
}

#[test]
fn a_rar_is_read_too() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.cbr");
    let grey = |v| png((20, 30), [v, v, v, 255]);
    rar(&path, &[("10.png", grey(10)), ("a.txt", b"x".to_vec()), ("2.png", grey(2))]);
    let comic = Comic::open(&path).unwrap();
    let pages: Vec<_> = (0..comic.pages()).map(|page| comic.page(page).unwrap().get_pixel(0, 0).0[0]).collect();
    assert_eq!(pages, [2, 10]);
}

#[test]
fn a_file_of_a_rar_is_found_by_its_number() {
    let path = Path::new(env!("DEMARC_ROOT")).join("testdata/c64/DEMO060A.rar");
    let files: Vec<_> = unrar::Archive::new(&path).open_for_listing().unwrap().map(Result::unwrap).collect();
    assert!(!files.is_empty());
    for (i, file) in files.iter().enumerate().filter(|(_, file)| file.is_file()) {
        let bytes = unrar_file(&path, i).unwrap();
        assert_eq!((bytes.len() as u64, crc32fast::hash(&bytes)), (file.unpacked_size, file.file_crc));
    }
    assert!(unrar_file(&path, files.len()).is_err());
    assert!(Comic::open(&path).is_err());
}

#[test]
fn a_picture_fills_a_page_of_nearly_its_shape() {
    let black = RgbaImage::from_pixel(100, 150, Rgba([0, 0, 0, 255]));
    let left = |size: (u32, u32)| draw(&black, size).unwrap()[(size.1 / 2 * size.0 * 4) as usize];
    assert_eq!((left((202, 300)), left((300, 300))), (0, 255));
    assert_eq!(draw(&black, (300, 300)).unwrap().len(), 300 * 300 * 4);
}

/// Every page of the comics in the directory `$MINIMARC_COMICS`.
#[test]
#[ignore]
fn all_pages_can_be_read() {
    let dir = PathBuf::from(std::env::var_os("MINIMARC_COMICS").unwrap());
    let files = crate::documents::files(&dir);
    assert!(!files.is_empty());
    std::thread::scope(|scope| {
        for path in files {
            scope.spawn(move || {
                let comic = Comic::open(&path).unwrap();
                for page in 0..comic.pages() {
                    draw(&comic.page(page).unwrap(), (930, 1448)).unwrap();
                }
                println!("{}: {} pages", path.display(), comic.pages());
            });
        }
    });
}
