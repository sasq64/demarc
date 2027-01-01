use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// White, with red from 0.2 to 0.4 across and down, and blue from 0.6 to 0.8.
fn front() -> Picture {
    let image = RgbaImage::from_fn(200, 200, |x, y| match (x / 40, y / 40) {
        (1, 1) => Rgba(RED),
        (3, 3) => Rgba(BLUE),
        _ => Rgba([255; 4]),
    });
    Picture { size: (200, 200), pixels: image.into_raw() }
}

fn made(text: &str, thick: f32) -> RgbaImage {
    let spine: Spine = toml::from_str(text).unwrap();
    spine.check().unwrap();
    let picture = spine.picture(Path::new("."), &front(), thick).unwrap();
    let (w, h) = picture.size;
    RgbaImage::from_raw(w, h, picture.pixels[..(w * h * 4) as usize].to_vec()).unwrap()
}

const RECTS: &str = "front_rects = [[0.2, 0.2, 0.2, 0.2], [0.6, 0.6, 0.2, 0.2]]\nbg_color = \"#00ff00\"";

#[test]
fn parts_of_the_front_go_from_the_top_down() {
    let spine = made(RECTS, 0.1);
    assert_eq!(spine.dimensions(), (20, 200));
    // As wide as the spine, in the middle.
    for x in [0, 19] {
        let seen = [70, 90, 110, 130].map(|y| spine.get_pixel(x, y).0);
        assert_eq!(seen, [[0, 255, 0, 255], RED, BLUE, [0, 255, 0, 255]]);
    }
}

#[test]
fn parts_that_are_too_long_are_made_smaller() {
    let spine = made(RECTS, 0.8);
    assert_eq!(spine.dimensions(), (160, 200));
    let seen = [(80, 1), (80, 198), (10, 50), (150, 50)].map(|(x, y)| spine.get_pixel(x, y).0);
    assert_eq!(seen, [RED, BLUE, [0, 255, 0, 255], [0, 255, 0, 255]]);
}

#[test]
fn rows_are_under_each_other() {
    let spine = made("front_rows = [[[0.2, 0.2, 0.2, 0.2], [0.6, 0.6, 0.2, 0.2]], [[0.6, 0.6, 0.2, 0.1]]]", 0.3);
    assert_eq!(spine.dimensions(), (60, 200));
    // The front is to the right.
    let seen = [(40, 70), (40, 130), (10, 100), (10, 50)].map(|(x, y)| spine.get_pixel(x, y).0);
    assert_eq!(seen, [RED, BLUE, BLUE, [255; 4]]);
}

#[test]
fn a_text_goes_down_with_its_top_to_the_front() {
    let spine = made("text = \"LLLL\"\ntext_color = \"#ff0000\"", 0.2);
    assert_eq!(spine.get_pixel(1, 1).0, [255; 4]);
    let is_ink = |x: u32, y: u32| spine.get_pixel(x, y).0[1] < 128;
    let inked = |x: u32| (0..200).filter(|&y| is_ink(x, y)).count();
    let columns: Vec<_> = (0..40).filter(|&x| inked(x) > 0).collect();
    // The feet of the letters are away from the front.
    assert!(inked(columns[1]) > 2 * inked(columns[columns.len() - 2]));
}

#[test]
fn texts_go_from_one_end_to_the_other() {
    let spine = made("text = [\"L\", \"L\"]\ntext_color = \"#ff0000\"", 0.2);
    let inked = |y: u32| (0..40).any(|x| spine.get_pixel(x, y).0[1] < 128);
    let rows: Vec<_> = (0..200).filter(|&y| inked(y)).collect();
    assert!(rows[0] < 12 && rows[rows.len() - 1] > 187, "{rows:?}");
    assert!(!(60..140).any(inked));
}

#[test]
fn a_spine_that_says_nothing_has_no_picture() {
    assert!(Spine::default().picture(Path::new("."), &front(), 0.1).is_none());
}
