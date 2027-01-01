use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn made(toml: &str, files: &[(&str, Vec<u8>)]) -> (tempfile::TempDir, Result<Package>) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(CONTAINER), toml).unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    let package = Package::read(dir.path().to_owned());
    (dir, package)
}

/// Red, with a blue right half.
fn png() -> Vec<u8> {
    let image = RgbaImage::from_fn(180, 230, |x, _| Rgba(if x < 90 { RED } else { BLUE }));
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn at(art: &Art, side: Option<Side>, u: f32, v: f32) -> [u8; 4] {
    let (w, h) = art.picture.size;
    let uv = art.regions.at(side, Vec2::new(u, v));
    let (x, y) = ((uv.x * w as f32) as u32, (uv.y * h as f32) as u32);
    let i = ((y.min(h - 1) * w + x.min(w - 1)) * 4) as usize;
    art.picture.pixels[i..i + 4].try_into().unwrap()
}

fn is_near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 8)
}

#[test]
fn sides_without_art_are_as_the_front_is_there() {
    let toml = "type = \"book\"\nsize = [180, 230, 35]\nmargins = [20, 25, 20, 25]\ncolor = \"#102030\"\n[front]\nimage = \"a.png\"";
    let (_dir, package) = made(toml, &[("a.png", png())]);
    let package = package.unwrap();
    assert!(package.kind == BoxType::Book && package.size == [0.18, 0.23, 0.035]);
    assert!(package.margins == [0.02, 0.025, 0.02, 0.025]);
    let art = package.art();
    assert!(is_near(at(&art, Some(Side::Front), 0.2, 0.5), RED) && is_near(at(&art, Some(Side::Front), 0.8, 0.5), BLUE));
    for (side, color) in [(Side::Left, RED), (Side::Back, RED), (Side::Right, BLUE), (Side::Top, [127, 0, 127, 255])] {
        assert!(is_near(at(&art, Some(side), 0.5, 0.5), color), "{side:?} {:?}", at(&art, Some(side), 0.5, 0.5));
    }
    for side in [None, Some(Side::Inside)] {
        assert_eq!(at(&art, side, 0.5, 0.5), [0x10, 0x20, 0x30, 255]);
    }
}

#[test]
fn a_side_is_cut_out_of_a_page() {
    // The top half is red, the rest grey.
    let pdf = crate::documents::tests::pdf(3, (200, 300), "");
    let toml = "type = \"lid\"\nsize = [200, 300, 40]\n\
        [front]\npdf = \"m.pdf\"\npage = 3\n\
        [back]\npdf = \"m.pdf\"\nrect = [0.0, 0.0, 1.0, 0.5]\n\
        [left]\ntext = \"A GAME\"\nbg_color = \"#0000ff\"\n\
        [right]\npdf = \"m.pdf\"\npage = 9";
    let (_dir, package) = made(toml, &[("m.pdf", pdf)]);
    let art = package.unwrap().art();
    let grey = [51, 51, 51, 255];
    assert!(is_near(at(&art, Some(Side::Front), 0.5, 0.2), RED) && is_near(at(&art, Some(Side::Front), 0.5, 0.8), grey));
    assert!(is_near(at(&art, Some(Side::Back), 0.5, 0.2), RED) && is_near(at(&art, Some(Side::Back), 0.5, 0.95), RED));
    assert_eq!(at(&art, Some(Side::Left), 0.01, 0.01), BLUE);
    let inked = (0..200).any(|i| at(&art, Some(Side::Left), 0.5, i as f32 / 200.0) != BLUE);
    assert!(inked);
    // There is no such page: the colour of the front there.
    assert!(at(&art, Some(Side::Right), 0.5, 0.5)[0] > 100);
}

#[test]
fn a_picture_on_a_colour_keeps_its_shape_and_lies_along_its_side() {
    // Twice as wide as high: red, then blue, with nothing in the lower half.
    let image = RgbaImage::from_fn(80, 40, |x, y| match (x < 40, y < 20) {
        (_, false) => Rgba([0; 4]),
        (true, _) => Rgba(RED),
        _ => Rgba(BLUE),
    });
    let mut file = std::io::Cursor::new(Vec::new());
    image.write_to(&mut file, image::ImageFormat::Png).unwrap();
    let toml = "type = \"lid\"\nsize = [200, 300, 30]\n\
        [left]\nimage = \"a.png\"\nbg_color = \"#00ff00\"\n[top]\nimage = \"a.png\"\nbg_color = \"#00ff00\"\n\
        [right]\nimage = \"a.png\"\nbg_color = \"#00ff00\"";
    let (_dir, package) = made(toml, &[("a.png", file.into_inner())]);
    let art = package.unwrap().art();
    let green = [0, 255, 0, 255];
    // With the front up. 60 of the 300 mm, from the top down, its upper half to the front.
    let left = [(0.75, 0.42, RED), (0.75, 0.58, BLUE), (0.25, 0.5, green), (0.75, 0.3, green), (0.75, 0.7, green)];
    for (u, v, color) in left {
        assert!(is_near(at(&art, Some(Side::Left), u, v), color), "{u} {v} {:?}", at(&art, Some(Side::Left), u, v));
    }
    // The front is at the left of that side: its text goes up.
    for (u, v, color) in [(0.25, 0.58, RED), (0.25, 0.42, BLUE), (0.75, 0.5, green)] {
        assert!(is_near(at(&art, Some(Side::Right), u, v), color), "{u} {v} {:?}", at(&art, Some(Side::Right), u, v));
    }
    for (u, v, color) in [(0.58, 0.75, RED), (0.42, 0.75, BLUE), (0.5, 0.25, green), (0.2, 0.75, green)] {
        assert!(is_near(at(&art, Some(Side::Top), u, v), color), "{u} {v} {:?}", at(&art, Some(Side::Top), u, v));
    }
}

#[test]
fn a_bad_one_is_left_out() {
    for toml in [
        "type = \"book\"",
        "type = \"bag\"\nsize = [180, 230, 35]",
        "type = \"book\"\nsize = [180, 230, 3]",
        "type = \"book\"\nsize = [180, 230, 35]\nfrnt = 1",
        "type = \"book\"\nsize = [180, 230, 35]\nmargins = [90, 20, 85, 20]",
        "type = \"book\"\nsize = [180, 230, 35]\nmargins = [-1, 20, 20, 20]",
        "type = \"simple\"\nsize = [180, 230, 35]\nmargins = [20, 20, 20, 20]",
    ] {
        assert!(made(toml, &[]).1.is_err(), "{toml}");
    }
    // But a side that is wrong is only that side.
    let toml = "type = \"book\"\nsize = [180, 230, 35]\n[front]\nimage = \"a.png\"\npdf = \"b.pdf\"";
    assert!(made(toml, &[]).1.unwrap().prints.iter().all(Option::is_none));
}

#[test]
fn contents_are_all_there_is_or_what_it_says() {
    let files = || [("b.pdf", vec![]), ("c.d64", vec![0; 174_848]), ("a.glb", vec![]), ("front.jpg", vec![])];
    let names = |toml: &str| -> Vec<String> {
        let (_dir, package) = made(toml, &files());
        let all = package.unwrap().contents();
        all.iter().map(|own| own.path().file_name().unwrap().to_string_lossy().into()).collect()
    };
    let toml = "type = \"simple\"\nsize = [180, 230, 35]\n";
    assert_eq!(names(toml), ["b.pdf", "c.d64", "a.glb"]);
    let some = format!("{toml}contents = [\"a.glb\", \"none.pdf\", \"b.pdf\"]");
    assert_eq!(names(&some), ["a.glb", "b.pdf"]);
}

#[test]
fn a_box_is_not_a_holder() {
    let dir = tempfile::tempdir().unwrap();
    for (name, toml) in [("Box", "type = \"book\"\nsize = [180, 230, 35]"), ("Holder", "label = \"A\"")] {
        std::fs::create_dir(dir.path().join(name)).unwrap();
        std::fs::write(dir.path().join(name).join(CONTAINER), toml).unwrap();
    }
    let packages = crate::documents::library::packages(dir.path());
    assert!(packages.len() == 1 && packages[0].dir.ends_with("Box"));
    let holders = crate::documents::library::holders(dir.path());
    assert!(holders.len() == 1);
}
