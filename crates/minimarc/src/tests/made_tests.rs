use super::*;

fn lines() -> Vec<String> {
    ["Edge of Disgrace", "Booze Design", "C64  Demo  2008"].map(String::from).to_vec()
}

#[test]
fn a_label_has_its_text_and_all_levels() {
    let made = Made::new(Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], crate::ui::FONT, &lines()).unwrap();
    let (width, height) = made.label.size;
    assert_eq!((width, height), (512, 192));
    let levels = (0..=height.ilog2()).map(|level| (width >> level) * (height >> level) * 4);
    assert_eq!(made.label.pixels.len() as u32, levels.sum::<u32>());
    let top = &made.label.pixels[..(width * height * 4) as usize];
    let dark = top.as_chunks::<4>().0.iter().filter(|p| p[0] < 100).count();
    // Text, and not all of it.
    assert!(dark > 2000 && dark < (width * height / 3) as usize, "{dark}");
    assert!(top.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
}

#[test]
fn a_long_title_stays_on_its_label() {
    let long = vec!["A title that goes on and on, far past what a label has room for".to_owned()];
    let made = Made::new(Kind::Cartridge, [200, 30, 30], LabelType::Blank, [0; 3], crate::ui::FONT, &long).unwrap();
    let (width, height) = made.label.size;
    let dark = |x: u32, y: u32| made.label.pixels[((y * width + x) * 4) as usize] < 100;
    assert!((0..height).all(|y| !dark(width - 1, y)) && (0..width).any(|x| (0..height).any(|y| dark(x, y))));
    assert!(made.color.x > 0.5 && made.color.y < 0.05);
}

#[test]
fn a_ruled_label_has_its_bar_and_a_rule_under_each_line() {
    let red = [200, 45, 40];
    let is = |made: &Made, x: u32, y: u32| {
        let (width, height) = made.label.size;
        let (x, y) = if made.kind == Kind::Floppy35 { (width - 1 - x, height - 1 - y) } else { (x, y) };
        let at = ((y * width + x) * 4) as usize;
        made.label.pixels[at..at + 3] == red
    };
    for kind in [Kind::Floppy525, Kind::Floppy35] {
        let left = Made::new(kind, [0; 3], LabelType::LinesLeft, red, crate::ui::FONT, &lines()).unwrap();
        let top = Made::new(kind, [0; 3], LabelType::LinesTop, red, crate::ui::FONT, &lines()).unwrap();
        let (width, height) = left.label.size;
        assert!((0..height).all(|y| is(&left, 0, y)) && !is(&left, width - 1, 0), "{kind:?}");
        assert!((0..width).all(|x| is(&top, x, 0)) && !is(&top, 0, height - 1), "{kind:?}");
        for made in [&left, &top] {
            let rules = (1..height).filter(|&y| is(made, width - 1, y) && !is(made, width - 1, y - 1));
            assert!(rules.count() >= lines().len(), "{kind:?}");
            let ink = made.label.pixels[..(width * height * 4) as usize].as_chunks::<4>().0.iter();
            assert!(ink.filter(|p| p[0] < 100).count() > 1000, "{kind:?}");
        }
    }
}

#[test]
fn every_kind_has_a_model_with_a_label() {
    for kind in [Kind::Cassette, Kind::Floppy525, Kind::Floppy35, Kind::Cartridge] {
        let made = Made::new(kind, [0; 3], LabelType::Blank, [0; 3], crate::ui::FONT, &lines()).unwrap();
        let object = made.object(1);
        let mesh = super::super::pack::Mesh::new(object).unwrap();
        let label = mesh.label().unwrap();
        assert!(!label.is_empty() && label.end as usize == mesh.indices.len(), "{kind:?}");
        let is_label = |part: &&super::super::pack::Part| part.name.starts_with("Label");
        assert!(mesh.parts.iter().skip_while(|part| !is_label(part)).all(|part| is_label(&part)), "{kind:?}");
        // It lies on the desk, inside its box.
        let size = kind.size();
        let inside = |p: &Vec3| p.y > -1e-3 && p.y < size.y + 1e-3 && p.x.abs() < size.x / 2.0 + 1e-3;
        assert!(mesh.positions.iter().all(inside), "{kind:?}");
        assert!(object.is_made() && object.start().position.y > super::super::scene::DESK);
    }
}

#[test]
fn a_hand_has_every_letter_of_what_it_writes() {
    let plain = ["Edge of Disgrace".to_owned()];
    let digits = ["0123456789".to_owned()];
    for lines in [&plain, &digits] {
        let hands: Vec<_> = (0..HANDS.len()).map(|pick| hand(lines, pick)).collect();
        assert!(HANDS.iter().all(|font| hands.contains(font)));
    }
    assert!((0..HANDS.len()).all(|pick| hand(&["#0123456789+".to_owned()], pick) != crate::ui::FONT));
    assert_eq!(hand(&["\u{4e16}\u{754c}".to_owned()], 3), crate::ui::FONT);
    for (pick, font) in HANDS.iter().enumerate() {
        Made::new(Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], font, &plain).unwrap_or_else(|e| panic!("{pick}: {e}"));
    }
}

fn set(platform: &'static str, images: u32) -> DiskSet {
    let file = EmuFile {
        platforms: Box::new([platform]),
        ..EmuFile::new("Desert Dream", "desert.dms".into())
    };
    DiskSet { name: "desert".into(), file, images, look: 0x0301_0200, gone: Vec::new(), labels: Vec::new() }
}

#[test]
fn a_small_floppy_has_one_disk_image_and_a_large_one_two() {
    let images = |platform, images| -> Vec<_> {
        let made = Made::of(&set(platform, images)).unwrap();
        let kind = if platform == "C64" { Kind::Floppy525 } else { Kind::Floppy35 };
        assert!(made.iter().all(|made| made.kind == kind));
        let media = made.iter().map(|made| made.medium.as_ref().unwrap());
        media.map(|medium| (medium.image(false), medium.image(true))).collect()
    };
    assert_eq!(images("C64", 1), [(0, 1)]);
    assert_eq!(images("C64", 2), [(0, 1)]);
    assert_eq!(images("C64", 3), [(0, 1), (2, 3)]);
    assert_eq!(images("Amiga OCS/ECS", 1), [(0, 0)]);
    assert_eq!(images("Amiga OCS/ECS", 3), [(0, 0), (1, 1), (2, 2)]);
}

#[test]
fn a_release_comes_on_its_systems_medium_and_with_its_computer() {
    for (platform, kind, computer) in [
        ("C64", Kind::Floppy525, Keyboard::C64),
        ("Amstrad CPC", Kind::Floppy525, Keyboard::C64),
        ("Atari XL", Kind::Floppy525, Keyboard::AtariXl),
        ("ZX Spectrum", Kind::Cassette, Keyboard::Spectrum),
        ("Amiga AGA", Kind::Floppy35, Keyboard::A1200),
        ("Atari ST", Kind::Floppy35, Keyboard::A1200),
        ("MS-Dos", Kind::Floppy35, Keyboard::A1200),
    ] {
        let made = Made::of(&set(platform, 1)).unwrap();
        assert_eq!((made.len(), made[0].kind), (1, kind), "{platform}");
        let object = made[0].object(0);
        assert!(object.is_medium());
        for keyboard in Keyboard::ALL {
            for mixed in [false, true] {
                assert_eq!(object.is_there(mixed, keyboard.id()), keyboard == computer, "{platform}");
            }
        }
    }
}

#[test]
fn a_cassette_is_written_on_above_its_hubs() {
    let made = Made::of(&DiskSet { look: 0x0401_0000, ..set("ZX Spectrum", 2) }).unwrap();
    assert_eq!(made.len(), 2);
    for made in &made {
        let (width, height) = made.label.size;
        let top = made.label.pixels[..(width * height * 4) as usize].as_chunks::<4>().0;
        let hubs = (height as f32 * 12.2 / 39.0) as usize * width as usize;
        let ink = |pixels: &[[u8; 4]]| pixels.iter().filter(|p| p.iter().take(3).all(|v| *v < 100)).count();
        assert_eq!(ink(&top[hubs..]), 0);
        assert!(ink(&top[..hubs]) > 400, "{}", ink(&top[..hubs]));
    }
    assert!(made[0].label.pixels != made[1].label.pixels);
}

#[test]
fn a_floppy_is_numbered_by_its_disk_images() {
    let numbers = |sides: u32, images: u32| -> Vec<_> {
        (0..images.div_ceil(sides)).map(|disk| number(disk * sides, sides, images)).collect()
    };
    assert_eq!(numbers(1, 1), [""]);
    assert_eq!(numbers(1, 2), ["#1", "#2"]);
    assert_eq!(numbers(2, 1), [""]);
    assert_eq!(numbers(2, 2), ["#1+2"]);
    assert_eq!(numbers(2, 3), ["#1+2", "#3"]);
}

#[test]
fn a_destroyed_floppy_is_not_made_again() {
    let set = DiskSet { gone: vec![2], ..set("C64", 5) };
    let made = Made::of(&set).unwrap();
    let first: Vec<_> = made.iter().map(|made| made.medium.as_ref().unwrap().first).collect();
    assert_eq!(first, [0, 4]);
}

#[test]
fn the_floppies_of_a_set_look_alike() {
    let made = Made::of(&set("Amiga AGA", 3)).unwrap();
    // The bar is in the last row and column, as the label is turned.
    let corner = |made: &Made| {
        let end = (made.label.size.0 * made.label.size.1 * 4) as usize;
        made.label.pixels[end - 4..end].to_vec()
    };
    assert!(made.iter().all(|other| other.color == made[0].color && corner(other) == corner(&made[0])));
    assert!(made[0].label.pixels != made[1].label.pixels);
    let ids: Vec<_> = made.iter().map(|made| made.object(0).id.clone()).collect();
    assert_eq!(ids, ["made-desert-0", "made-desert-1", "made-desert-2"]);
}

#[test]
fn a_label_has_the_sets_picture_without_its_margin() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("label.png");
    let mut picture = image::RgbaImage::from_pixel(200, 160, image::Rgba([255; 4]));
    for (x, y) in (10..190).flat_map(|x| (10..150).map(move |y| (x, y))) {
        let color = if y < 80 { [200, 0, 0, 255] } else { [0, 0, 200, 255] };
        picture.put_pixel(x, y, image::Rgba(color));
    }
    picture.save(&path).unwrap();
    let broken = dir.path().join("broken.png");
    std::fs::write(&broken, "no picture").unwrap();
    let made = Made::of(&DiskSet { labels: vec![Some(path), Some(broken)], ..set("Amiga", 3) }).unwrap();
    let plain = Made::of(&set("Amiga", 3)).unwrap();
    let (width, height) = made[0].label.size;
    assert_eq!((width, height), plain[0].label.size);
    // Turned, so its bottom is first.
    let pixels = &made[0].label.pixels;
    let end = (width * height * 4) as usize;
    assert_eq!((&pixels[..4], &pixels[end - 4..end]), (&[0, 0, 200, 255][..], &[200, 0, 0, 255][..]));
    for i in [1, 2] {
        assert!(made[i].label.pixels == plain[i].label.pixels);
    }
}

#[test]
fn a_white_label_is_not_trimmed_to_its_text() {
    let mut picture = image::RgbaImage::from_pixel(100, 80, image::Rgba([255; 4]));
    assert_eq!(trimmed(&picture), (0, 0, 100, 80));
    picture.put_pixel(50, 40, image::Rgba([0, 0, 0, 255]));
    assert_eq!(trimmed(&picture), (0, 0, 100, 80));
}

#[test]
fn the_two_sizes_of_floppies_have_stacks_of_their_own() {
    let start = |platform, count| Made::of(&set(platform, 1)).unwrap()[0].object(count).start().position;
    let (large, small) = (start("C64", 0), start("Amiga", 0));
    let wide = (Kind::Floppy525.size().x + Kind::Floppy35.size().x) / 2.0;
    assert!((large.x - small.x).abs() > wide + 0.02);
    let up = start("Amiga", 2) - small;
    assert!((up - Vec3::Y * 2.0 * Kind::Floppy35.size().y).length() < 1e-5);
}

#[test]
fn a_thing_is_taken_by_its_box_and_stands_on_its_lowest_corner() {
    let made = Made::new(Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], crate::ui::FONT, &lines()).unwrap();
    let (thing, size) = (made.object(0), Kind::Floppy525.size());
    let above = Vec3::Y;
    let hit = thing.hit(0.0, above, Vec3::NEG_Y).unwrap();
    assert!((hit - (1.0 - size.y)).abs() < 1e-5);
    assert!(thing.hit(0.0, above + Vec3::X * (size.x / 2.0 + 0.01), Vec3::NEG_Y).is_none());
    assert!(thing.foot(Quat::IDENTITY).y.abs() < 1e-5);
    let foot = thing.foot(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
    assert!((foot.x + size.x / 2.0).abs() < 1e-5);
}
