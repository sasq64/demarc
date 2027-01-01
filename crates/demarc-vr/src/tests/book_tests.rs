use super::*;

const SIZE: (f32, f32) = (0.21, 0.297);

fn opened(pages: usize, is_magazine: bool) -> Book {
    let mut book = Book::new(SIZE, pages, is_magazine);
    book.is_open = true;
    book.turn(true);
    settle(&mut book);
    book
}

fn folded(pages: usize) -> Book {
    let mut book = Book::new((0.28, 0.415), pages, true);
    book.is_folded = true;
    book
}

fn settle(book: &mut Book) {
    for _ in 0..2000 {
        if !book.advance(0.01, |_| true) {
            return;
        }
    }
    panic!("it goes on");
}

fn around(shape: &Shape) -> (Vec3, Vec3) {
    let first = shape.positions[0];
    shape.positions.iter().fold((first, first), |(a, b), p| (a.min(*p), b.max(*p)))
}

fn vertices(shape: &Shape, part: Part) -> Vec<Vec3> {
    let index = Part::ALL.iter().position(|own| *own == part).unwrap();
    let own = shape.parts[index].clone();
    let mut own = shape.indices[own.start as usize..own.end as usize].to_vec();
    own.sort();
    own.dedup();
    own.into_iter().map(|i| shape.positions[i as usize]).collect()
}

#[test]
fn it_is_as_thick_as_its_pages() {
    let thick = |pages| Book::new(SIZE, pages, false).bounds().y;
    assert!((thick(400) - thick(200) - 0.01).abs() < 1e-5);
    assert_eq!(Book::new(SIZE, 4, true).bounds().y, THINNEST);
}

#[test]
fn covers_can_be_thicker_than_pages() {
    let thick = |is_magazine, text: &str| {
        Book::new(SIZE, 100, is_magazine).with(&toml::from_str(text).unwrap()).bounds().y
    };
    let pages = "[pages]\nthickness = 0.1\n";
    let both = format!("{pages}[cover]\nthickness = 0.5");
    assert!((thick(false, &both) - 0.006).abs() < 1e-6);
    assert!((thick(true, pages) - 0.005).abs() < 1e-6);
    assert!((thick(true, &both) - 0.0058).abs() < 1e-6);
}

#[test]
fn closed_it_is_its_box() {
    let books = [(300, false), (64, true), (1, true), (2, true), (3, false)];
    let books = books.map(|(pages, is_magazine)| Book::new(SIZE, pages, is_magazine));
    for book in books.into_iter().chain([folded(48), folded(1)]) {
        let pages = book.pages;
        let bounds = book.bounds();
        let (min, max) = around(&book.shape());
        let half = Vec3::new(bounds.x, 0.0, bounds.z) / 2.0;
        assert!((min + half).length() < 1e-3, "{pages}: {min}");
        assert!((max - half - Vec3::Y * bounds.y).length() < 1e-3, "{pages}: {max}");
    }
}

#[test]
fn a_book_has_a_flat_spine_and_a_magazine_an_edge() {
    let at_spine = |is_magazine| {
        let book = Book::new(SIZE, 90, is_magazine);
        let shape = book.shape();
        let near = shape.positions.iter().filter(|p| p.x < -SIZE.0 / 2.0 + 1e-4);
        let (min, max) = near.fold((1f32, -1f32), |(a, b), p| (a.min(p.y), b.max(p.y)));
        (max - min) / book.bounds().y
    };
    assert!(at_spine(false) > 0.99);
    assert!(at_spine(true) < 0.01);
}

#[test]
fn every_side_faces_out() {
    let mut book = opened(60, false);
    let mut shapes = vec![Book::new(SIZE, 60, true).shape(), Book::new(SIZE, 60, false).shape(), book.shape()];
    book.turn(true);
    for _ in 0..4 {
        book.advance(0.1, |_| true);
        shapes.push(book.shape());
    }
    let mut book = folded(48);
    book.is_open = true;
    book.turn(true);
    for _ in 0..20 {
        shapes.push(book.shape());
        book.advance(0.07, |_| true);
    }
    for shape in shapes {
        for corners in shape.indices.as_chunks::<3>().0 {
            let [a, b, c] = corners.map(|i| shape.positions[i as usize]);
            let normal = (b - a).cross(c - a);
            if normal.length() > 1e-7 {
                let own = shape.normals[corners[0] as usize];
                assert!(normal.normalize().dot(own) > 0.3, "{a} {b} {c} {own}");
            }
        }
    }
}

#[test]
fn the_leaf_keeps_its_length_and_ends_on_the_other_side() {
    let mut book = opened(60, false);
    book.turn(true);
    let mut middle = false;
    while book.at < 2.0 {
        let leaf = vertices(&book.shape(), Part::Front);
        let row = &leaf[..LEAF];
        let long: f32 = row.windows(2).map(|p| p[0].distance(p[1])).sum();
        assert!((long / SIZE.0 - 1.0).abs() < 0.02, "{long}");
        middle |= row.iter().any(|p| p.y > SIZE.0 * 0.7);
        let last = leaf;
        book.advance(0.01, |_| true);
        if book.at == 2.0 {
            // The next one begins as the paper of the right side, and the last one is that of the left.
            let left = vertices(&book.shape(), Part::Left);
            let far = |points: &[Vec3]| points.iter().map(|p| p.x).fold(0.0, f32::min);
            assert!((far(&left) - far(&last)).abs() < 0.004);
        }
    }
    assert!(middle);
}

#[test]
fn a_leaf_lies_on_the_paper_when_it_starts_and_ends() {
    let mut book = opened(60, false);
    book.curl = 0.0;
    let off = |a: &[Vec3], b: &[Vec3]| {
        a.iter().map(|p| b.iter().map(|q| p.distance(*q)).fold(1.0, f32::min)).fold(0.0, f32::max)
    };
    let shape = book.shape();
    assert!(off(&vertices(&shape, Part::Right), &vertices(&shape, Part::Front)) < 0.001);
    book.at = 1.99999;
    let shape = book.shape();
    assert!(off(&vertices(&shape, Part::Left), &vertices(&shape, Part::Back)) < 0.001);
}

#[test]
fn the_pages_go_from_the_first_to_the_last() {
    let seen = |book: &Book| [Part::Left, Part::Front, Part::Back, Part::Right].map(|part| book.page(part));
    let mut book = opened(5, true);
    assert_eq!(seen(&book), [Some(1), Some(2), Some(3), Some(4)]);
    assert_eq!(book.wanted()[..2], [2, 1]);
    book.turn(true);
    settle(&mut book);
    assert_eq!(seen(&book), [Some(3), Some(4), None, None]);
    for _ in 0..5 {
        book.turn(true);
    }
    settle(&mut book);
    assert_eq!(seen(&book), [Some(3), Some(4), None, None]);
    for _ in 0..9 {
        book.turn(false);
    }
    settle(&mut book);
    assert!(book.is_at_cover() && book.open == 0.0 && !book.is_closed());
}

#[test]
fn nothing_empty_comes_after_the_last_page() {
    for (pages, is_magazine, end) in [
        (163, false, [Some(161), Some(162)]),
        (164, false, [Some(161), Some(162)]),
        (48, true, [Some(47), None]),
        (49, true, [Some(47), Some(48)]),
    ] {
        let mut book = opened(pages, is_magazine);
        book.jump(1000);
        settle(&mut book);
        book.turn(true);
        settle(&mut book);
        assert_eq!([Part::Left, Part::Front].map(|part| book.page(part)), end, "{pages}");
        // Only where there is no page is there no paper.
        assert_eq!(book.halves()[1].1 || book.leaf() < book.leaves(), end[1].is_some(), "{pages}");
    }
}

#[test]
fn one_page_opens_too() {
    let mut book = opened(1, true);
    assert_eq!(book.open, 1.0);
    book.is_open = false;
    settle(&mut book);
    assert!(book.is_closed());
}

#[test]
fn a_ray_hits_a_side() {
    let shape = opened(60, false).shape();
    let hit = |x: f32| shape.hit(Ray::new(Vec3::new(x, 0.5, 0.0), Vec3::NEG_Y));
    assert!(!hit(-0.1).unwrap().1);
    assert!(hit(0.1).unwrap().1);
    assert_eq!(hit(0.3), None);
}

#[test]
fn it_stays_shut_until_a_page_is_turned() {
    let mut book = Book::new(SIZE, 60, true);
    book.is_open = true;
    settle(&mut book);
    assert!(book.open == 0.0 && book.light() == 1.0);
    book.turn(true);
    settle(&mut book);
    assert!(book.open == 1.0 && book.at == 1.0);
}

#[test]
fn a_turn_waits_for_its_pages() {
    let mut book = Book::new(SIZE, 60, false);
    book.is_open = true;
    book.turn(true);
    let mut ready: Vec<usize> = Vec::new();
    let run = |book: &mut Book, ready: &[usize]| {
        for _ in 0..200 {
            book.advance(0.01, |page| ready.contains(&page));
        }
    };
    run(&mut book, &ready);
    assert_eq!(book.open, 0.0);
    assert_eq!(book.wanted()[..2], [1, 2]);
    ready.extend([1, 2]);
    run(&mut book, &ready);
    assert_eq!(book.open, 1.0);
    book.turn(true);
    book.turn(true);
    ready.push(3);
    run(&mut book, &ready);
    assert_eq!((book.at, book.curl), (1.0, 1.0));
    assert_eq!(book.wanted()[..2], [3, 4]);
    ready.push(4);
    run(&mut book, &ready);
    assert_eq!(book.at, 2.0);
    // And back.
    book.goal = 1;
    run(&mut book, &[3, 4]);
    assert_eq!(book.at, 2.0);
    run(&mut book, &ready);
    assert_eq!(book.at, 1.0);
}

#[test]
fn it_jumps_once_the_pages_are_there() {
    let mut book = opened(300, false);
    book.jump(100);
    assert!(book.wanted()[..4].contains(&199) && book.wanted()[..4].contains(&200));
    for _ in 0..50 {
        book.advance(0.01, |page| page < 10);
    }
    assert!(book.is_jumping());
    assert_eq!(book.page(Part::Front), Some(2));
    assert!(book.advance(0.01, |_| true));
    assert_eq!((book.page(Part::Left), book.page(Part::Front)), (Some(199), Some(200)));
    settle(&mut book);
    assert_eq!(book.page(Part::Front), Some(200));
    // The next leaf turns, and to the cover it is shut.
    book.jump(101);
    assert!(!book.is_jumping());
    book.jump(0);
    settle(&mut book);
    assert!(book.is_at_cover() && book.open == 0.0);
    // Let go before they are there, it opens at them the next time.
    book.jump(1000);
    book.is_open = false;
    book.advance(0.01, |_| false);
    assert_eq!((book.is_jumping(), book.target()), (false, 149));
}

#[test]
fn a_leaf_has_the_number_of_its_left_page() {
    let book = Book::new(SIZE, 299, false);
    let numbers = [0, 1, 100, 150].map(|leaf| book.number(leaf));
    assert_eq!(numbers, ["1 / 299", "2 / 299", "200 / 299", "299 / 299"]);
}

#[test]
fn a_folded_one_shows_half_a_page_and_unfolds_before_it_opens() {
    let mut book = folded(48);
    let shape = book.shape();
    let cover = vertices(&shape, Part::Cover);
    let top = cover.iter().filter(|p| p.y > book.bounds().y / 2.0).count();
    assert!((cover.len() / 3..cover.len() * 2 / 3).contains(&top), "{top} of {}", cover.len());
    book.is_open = true;
    settle(&mut book);
    assert_eq!((book.unfolded, book.open), (0.0, 0.0));
    book.turn(true);
    while book.unfolded < 1.0 {
        assert_eq!(book.open, 0.0);
        assert!(book.advance(0.01, |_| true));
    }
    settle(&mut book);
    // Twice as large, with its lower edge where it was.
    let (min, max) = around(&book.shape());
    assert!((max.z - 0.14).abs() < 1e-3 && (min.z - 0.14 + 0.415).abs() < 1e-3, "{min} {max}");
    assert!(max.x - min.x > 0.53);
    book.is_open = false;
    while book.open > 0.0 {
        assert_eq!(book.unfolded, 1.0);
        book.advance(0.01, |_| true);
    }
    settle(&mut book);
    assert!(book.is_closed());
}

#[test]
fn a_folded_one_that_is_let_go_shuts_onto_its_cover_and_folds_up() {
    let mut book = folded(48);
    let shut = book.shape();
    book.is_open = true;
    book.turn(true);
    settle(&mut book);
    book.is_open = false;
    let mut last = book.shape();
    while !book.is_closed() {
        book.advance(0.01, |_| true);
        let shape = book.shape();
        assert!(around(&shape).0.y > -1e-3, "{} {}", book.open, book.unfolded);
        let far = shape.positions.iter().zip(&last.positions).map(|(a, b)| a.distance(*b));
        assert!(far.fold(0.0, f32::max) < 0.04, "{} {}", book.open, book.unfolded);
        if book.open == 0.0 && book.unfolded == 1.0 {
            let middle = book.thickness() / 2.0;
            assert!(vertices(&shape, Part::Cover).iter().all(|p| p.y < middle + 1e-4));
            assert!(vertices(&shape, Part::Rear).iter().all(|p| p.y > middle - 1e-4));
        }
        last = shape;
    }
    assert!(book.is_on_cover);
    for (a, b) in last.positions.iter().zip(&shut.positions) {
        assert!(a.distance(*b) < 1e-3, "{a} {b}");
    }
    for corners in shut.indices.as_chunks::<3>().0 {
        let corners = corners.map(|i| i as usize);
        let [a, b, c] = corners.map(|i| shut.positions[i]);
        // The spine of a magazine has no width, and no side.
        if (b - a).cross(c - a).length() > 1e-9 {
            assert!(corners.iter().all(|&i| last.normals[i].distance(shut.normals[i]) < 0.05));
        }
    }
}

#[test]
fn a_folded_one_that_is_let_go_as_it_unfolds_stays_above_the_desk() {
    let mut book = folded(48);
    book.is_open = true;
    book.turn(true);
    while book.unfolded < 0.95 {
        book.advance(0.01, |_| true);
    }
    book.is_open = false;
    while !book.is_closed() {
        book.advance(0.01, |_| true);
        assert!(book.light > 0.0 || around(&book.shape()).0.y > -1e-3, "{}", book.unfolded);
    }
}
