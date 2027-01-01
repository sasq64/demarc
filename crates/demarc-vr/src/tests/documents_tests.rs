use super::*;

/// A PDF of `pages` with a `size` in points: the top half of each is red, and the rest the grey of its number.
pub(crate) fn pdf(pages: usize, size: (u32, u32), info: &str) -> Vec<u8> {
    let (w, h) = size;
    let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_owned()];
    let kids: String = (0..pages).map(|i| format!("{} 0 R ", 4 + 2 * i)).collect();
    objects.push(format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"));
    objects.push(format!("<< {info} >>"));
    for i in 0..pages {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents {} 0 R >>",
            5 + 2 * i
        ));
        let grey = (i % 10) as f32 / 10.0;
        let half = h / 2;
        let draw = format!("{grey} g 0 0 {w} {half} re f 1 0 0 rg 0 {half} {w} {half} re f");
        objects.push(format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()));
    }
    let mut out = "%PDF-1.4\n".to_owned();
    let mut places = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        places.push(out.len());
        out += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
    }
    let start = out.len();
    let count = places.len() + 1;
    out += &format!("xref\n0 {count}\n0000000000 65535 f \n");
    out.extend(places.iter().map(|at| format!("{at:010} 00000 n \n")));
    out += &format!("trailer\n<< /Size {count} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{start}\n%%EOF\n");
    out.into_bytes()
}

fn at(picture: &Picture, x: f32, y: f32) -> [u8; 4] {
    let (w, h) = picture.size;
    let (x, y) = ((x * w as f32) as usize, (y * h as f32) as usize);
    let at = (y * w as usize + x) * 4;
    picture.pixels[at..at + 4].try_into().unwrap()
}

#[test]
fn the_pdfs_of_a_directory_come_and_bad_ones_do_not() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.pdf"), "nothing").unwrap();
    std::fs::write(dir.path().join("b.PDF"), pdf(3, (595, 842), "")).unwrap();
    std::fs::write(dir.path().join("c.txt"), "text").unwrap();
    std::fs::write(dir.path().join(".d.pdf"), pdf(1, (595, 842), "")).unwrap();
    let all: Vec<_> = load(dir.path(), files(dir.path()), false, |_, _, _, _| 0.02).into_iter().collect();
    assert_eq!(all.len(), 1);
    let document = &all[0];
    assert_eq!(document.pages, 3);
    assert!(document.is_magazine);
    assert!((document.size.0 - 0.21).abs() < 0.001 && (document.size.1 - 0.297).abs() < 0.001);
    assert_eq!(at(&document.cover, 0.5, 0.2), [255, 0, 0, 255]);
    assert_eq!(at(&document.cover, 0.5, 0.8), [0, 0, 0, 255]);
    assert_eq!(at(&document.back, 0.5, 0.8), [51, 51, 51, 255]);
    let (w, h) = document.cover.size;
    assert!(document.cover.pixels.len() > (w * h * 5) as usize);
}

#[test]
fn a_page_of_another_shape_is_in_the_middle() {
    let pdf = Pdf::new(pdf(1, (400, 200), "")).unwrap();
    let picture = render(&Sheet::Pdf(&pdf.pages()[0]), &RenderCache::new(), (0.2, 0.3), None).unwrap();
    assert_eq!(at(&picture, 0.5, 0.1), [255; 4]);
    assert_eq!(at(&picture, 0.5, 0.45), [255, 0, 0, 255]);
    assert_eq!(at(&picture, 0.02, 0.55), [0, 0, 0, 255]);
    assert_eq!(at(&picture, 0.5, 0.9), [255; 4]);
}

#[test]
fn what_a_magazine_is() {
    let is = |keywords: &str, title: &str, pages| is_magazine([keywords.into(), String::new(), title.into()], pages);
    assert!(is("", "Manual", 99));
    assert!(!is("", "Manual", 100));
    assert!(is("", "Zzap! Magazine", 200));
    assert!(is("games, MAGAZINE", "", 200));
    assert!(!is("book", "", 10));
    assert!(is("bookmark", "", 10));
}

#[test]
fn the_metadata_is_read() {
    assert_eq!(text(b"Caf\xe9"), "Café");
    assert_eq!(text(b"\xfe\xff\0C\x01\x7d"), "CŽ");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.pdf");
    std::fs::write(&path, pdf(2, (595, 842), "/Keywords (a book)")).unwrap();
    assert!(!open(&path, &Looks::read(dir.path()), false, |_, _, _, _| 0.02).unwrap().is_magazine);
}

#[test]
fn a_reader_gives_the_pages_that_are_wanted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.pdf");
    std::fs::write(&path, pdf(9, (595, 842), "")).unwrap();
    let reader = Reader::new(path, (0.21, 0.297), None, Insert::default());
    reader.want(vec![4, 99, 2]);
    let wait = std::time::Duration::from_secs(30);
    for (page, grey) in [(4, 102), (2, 51)] {
        let (index, picture) = reader.pages.recv_timeout(wait).unwrap();
        assert_eq!(index, page);
        assert_eq!(at(&picture, 0.5, 0.8), [grey, grey, grey, 255]);
    }
}

#[test]
fn a_file_says_how_it_looks() {
    let parse = |text: &str| Look::parse(text.parse()?);
    let look = parse(
        "layout = \"Datormagazin\"\n[cover]\nthickness = 0.5\nglossy = 7\n[pages]\nthickness = 0.2\nglossy = 0.1",
    );
    let look = look.unwrap();
    assert_eq!(look.layout, Some(Layout::Datormagazin));
    assert!((look.cover.thickness().unwrap() - 0.0005).abs() < 1e-7);
    assert!((look.pages.thickness().unwrap() - 0.0002).abs() < 1e-7);
    assert_eq!((look.cover.gloss(), look.pages.gloss()), (Some(1.0), Some(0.1)));
    assert_eq!(parse("[cover]\nglossy = 0.5").unwrap().pages.gloss(), None);
    for bad in [
        "thick = 1",
        "layout = \"x\"",
        "[pages]\nglossy = \"x\"",
        "[pages]\nglossy = nan",
        "insert_page = -1",
        "insert_page = \"1,x\"",
        "insert_page = \"1,2,3\"",
        "[container]\ncolor = \"x\"",
        "[spine]\nbg_color = \"x\"",
        "[spine]\nfront_rects = [[0.5, 0, 0.6, 1]]",
        "[spine]\ntext = \"x\"\nfront_rects = [[0, 0, 1, 1]]",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn white_pages_are_inserted() {
    let parse = |text: &str| Look::parse(text.parse().unwrap()).unwrap().insert;
    assert_eq!(parse(""), Insert { start: 0, count: 0 });
    assert_eq!(parse("insert_page = 1"), Insert { start: 1, count: 1 });
    assert_eq!(parse("insert_page = \"3, 2\""), Insert { start: 3, count: 2 });
    // After the last one.
    assert_eq!([2, 3, 4].map(|index| parse("insert_page = \"9,2\"").source(index, 3)), [Some(2), None, None]);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.pdf");
    std::fs::write(&path, pdf(4, (595, 842), "")).unwrap();
    std::fs::write(dir.path().join("a.toml"), "insert_page = \"1,2\"").unwrap();
    let document = open(&path, &Looks::read(dir.path()), false, |_, _, _, _| 0.02).unwrap();
    assert_eq!(document.pages, 6);
    assert_eq!(at(&document.cover, 0.5, 0.8), [0, 0, 0, 255]);
    assert_eq!(at(&document.back, 0.5, 0.8), [77, 77, 77, 255]);
    let reader = Reader::new(path, document.size, None, document.look.insert);
    reader.want(vec![0, 1, 2, 3, 5, 6]);
    for (page, grey) in [(0, 0), (1, 255), (2, 255), (3, 25), (5, 76)] {
        let (index, picture) = reader.pages.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        assert_eq!(index, page);
        let shade = at(&picture, 0.5, 0.8)[0];
        assert!(shade.abs_diff(grey) <= 1, "{page}: {shade}");
    }
}

#[test]
fn only_a_book_has_a_spine() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.pdf");
    std::fs::write(dir.path().join("layout.toml"), "[a]\npattern = \"a.pdf\"\n[a.spine]\ntext = \"A\"").unwrap();
    for (info, has_spine) in [("/Keywords (book)", true), ("", false)] {
        std::fs::write(&path, pdf(4, (595, 842), info)).unwrap();
        assert_eq!(open(&path, &Looks::read(dir.path()), false, |_, _, _, _| 0.02).unwrap().spine.is_some(), has_spine);
    }
}

#[test]
fn a_folded_one_has_its_wide_pages_turned_to_the_left() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.pdf");
    std::fs::write(&path, pdf(8, (1176, 797), "")).unwrap();
    std::fs::write(dir.path().join("layout.toml"), "[a]\npattern = \"a.pdf\"\nlayout = \"Datormagazin\"").unwrap();
    let document = open(&path, &Looks::read(dir.path()), false, |_, _, _, _| 0.02).unwrap();
    assert!(document.is_magazine);
    assert!((document.size.0 - 0.281).abs() < 0.001 && (document.size.1 - 0.415).abs() < 0.001);
    // What was at the top is to the left.
    assert_eq!(at(&document.cover, 0.2, 0.5), [255, 0, 0, 255]);
    assert_eq!(at(&document.cover, 0.8, 0.5), [0, 0, 0, 255]);
    // And what was to the right is at the top.
    let turned = turned(&[1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 6, 6], 3);
    let turned: Vec<_> = turned.iter().step_by(4).copied().collect();
    assert_eq!(turned, [3, 6, 2, 5, 1, 4]);
}

#[test]
fn what_is_in_a_holder_is_a_magazine_with_small_covers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.pdf");
    std::fs::write(&path, pdf(120, (595, 842), "")).unwrap();
    assert!(!open(&path, &Looks::read(dir.path()), false, |_, _, _, _| 0.02).unwrap().is_magazine);
    let document = open(&path, &Looks::read(dir.path()), true, |_, _, _, _| 0.02).unwrap();
    assert!(document.is_magazine && document.has_small_covers);
    assert_eq!(document.cover.size.1, SMALL_PIXELS as u32);
    std::fs::write(dir.path().join("layout.toml"), "[a]\npattern = \"a.pdf\"\nmagazine = true").unwrap();
    assert!(open(&path, &Looks::read(dir.path()), false, |_, _, _, _| 0.02).unwrap().is_magazine);
    std::fs::write(dir.path().join("a.toml"), "height = 178").unwrap();
    let size = open(&path, &Looks::read(dir.path()), false, |_, _, _, _| 0.02).unwrap().size;
    assert!((size.1 - 0.178).abs() < 1e-6 && (size.0 - 0.178 * 595.0 / 842.0).abs() < 1e-6);
}

#[test]
fn numbers_in_names_go_by_their_value() {
    let mut names = ["#10 (of 12)", "#1 (of 12)", "#2 (of 12)", "a", "#02", "B2b10", "b2b9"];
    names.sort_by_cached_key(|name| by_number(name));
    assert_eq!(names, ["#1 (of 12)", "#02", "#2 (of 12)", "#10 (of 12)", "a", "b2b9", "B2b10"]);
}
