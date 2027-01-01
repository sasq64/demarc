use super::*;
use crate::room;

const BOOK: Vec3 = Vec3::new(0.18, 0.02, 0.24);

fn bounds(size: Vec3) -> Bounds {
    let half = Vec3::new(size.x, 0.0, size.z) / 2.0;
    Bounds { min: -half, max: half.with_y(size.y) }
}

#[test]
fn holders_fill_the_shelves_from_the_left() {
    let shapes = room::shapes(crate::settings::Location::Room);
    let case = bookcase(shapes).unwrap();
    let mut taken: Vec<Bounds> = Vec::new();
    while let Some(at) = free(shapes, &HOLDERS, Vec3::new(HOLDER.z, HOLDER.y, HOLDER.x), &taken) {
        let own = around(&holder(at, HOLDER), &bounds(HOLDER));
        assert!((own.max - at).abs().max_element() < HOLDER.y + 1e-3 && (own.max.z - at.z).abs() < 1e-4);
        assert!(own.min.cmpge(case.min).all() && own.max.cmple(case.max).all());
        for other in &taken {
            assert!(own.max.cmple(other.min + 1e-4).any() || own.min.cmpge(other.max - 1e-4).any());
        }
        taken.push(own);
    }
    assert_eq!(taken.len(), 40);
    assert!(taken[..8].windows(2).all(|two| two[1].max.z < two[0].max.z && two[0].min.y == two[1].min.y));
    // The top shelf is the last for holders and the first for books.
    assert!(taken[8].min.y < taken[7].min.y);
    let top = taken[32].min.y;
    assert!(taken[..32].iter().all(|own| own.min.y < top) && taken[32..].iter().all(|own| own.min.y == top));
    assert_eq!(free(shapes, &BOOKS, standing(BOOK), &taken[..32]).unwrap().y, top);
    // Two boxes go beside them, on another shelf.
    taken.truncate(13);
    let mut both = taken.clone();
    for _ in 0..2 {
        let at = free(shapes, &BOXES, Vec3::new(BOX_35.size.z, BOX_35.size.y, BOX_35.size.x), &both).unwrap();
        let own = around(&holder(at, BOX_35.size), &bounds(BOX_35.size));
        assert!(own.min.cmpge(case.min).all() && own.max.cmple(case.max).all());
        assert!(both.iter().all(|o| own.max.cmple(o.min + 1e-4).any() || own.min.cmpge(o.max - 1e-4).any()));
        assert!(own.min.y < both[..13].iter().map(|o| o.min.y).fold(f32::MAX, f32::min));
        both.push(own);
    }
    // A place that is given up is the next one's.
    let gone = taken.remove(2);
    let at = free(shapes, &HOLDERS, Vec3::new(HOLDER.z, HOLDER.y, HOLDER.x), &taken).unwrap();
    assert!((at.z - gone.max.z).abs() < 1e-3 && (at.y - gone.min.y).abs() < 1e-3);
    // Books go on the others too.
    taken.push(gone);
    let books = std::iter::from_fn(|| {
        let at = free(shapes, &BOOKS, standing(BOOK), &taken)?;
        let own = around(&book(at, BOOK), &bounds(BOOK));
        assert!((own.min.y - at.y).abs() < 1e-4 && (own.max.z - at.z).abs() < 1e-4 && (own.max.x - at.x).abs() < 1e-4);
        taken.push(own);
        Some(())
    });
    assert!(books.take(200).count() > 60);
}

#[test]
fn magazines_stand_side_by_side_and_get_thinner_to_fit() {
    for all in [vec![5.0; 13], vec![12.0; 13], vec![20.0], vec![3.0, 14.0, 5.0, 90.0], vec![4.0; 40]] {
        let sizes: Vec<_> = all.iter().map(|thick| Vec3::new(0.21, thick / 1000.0, 0.297)).collect();
        let (poses, squeeze) = stand(&sizes, ROOM);
        let total = all.iter().sum::<f32>() / 1000.0;
        assert_eq!(squeeze < 1.0, total > ROOM);
        let boxes = poses.iter().zip(&sizes).map(|(pose, size)| {
            around(pose, &bounds(Vec3::new(size.x, size.y * squeeze, size.z)))
        });
        let boxes: Vec<_> = boxes.collect();
        for own in &boxes {
            assert!(own.min.x > -0.0356 && own.max.x < 0.0356, "{own:?}");
            assert!(own.min.y > 0.002 && own.max.y < HOLDER.y && own.min.z > -0.1205 && own.max.z < 0.1205);
        }
        // Against each other, but not in.
        assert!(boxes.windows(2).all(|two| (two[1].max.x - two[0].min.x).abs() < 1e-5));
    }
    // The spine to the tall end and the front to the right, upright.
    let pose = stand(&[Vec3::new(0.21, 0.005, 0.297)], ROOM).0[0];
    assert!((pose.rotation * Vec3::NEG_X).distance(Vec3::Z) < 1e-5);
    assert!((pose.rotation * Vec3::Y).distance(Vec3::X) < 1e-5);
    assert!((pose.rotation * Vec3::NEG_Z).distance(Vec3::Y) < 1e-5);
    // Where models/magholder/README.md has the first one, but turned around.
    assert!(pose.position.distance(Vec3::new(0.0302, 0.1508, -0.0135)) < 1e-3);
}

/// The sides of a floppy in a box: the corners of its section, seen from the side, from the lower back around.
fn section(own: &BoxModel, pose: &Pose) -> [glam::Vec2; 4] {
    let (low, thick) = (own.edge.z, own.edge.y * 2.0);
    [(0.0, low), (0.0, -low), (thick, -low), (thick, low)].map(|(y, z)| {
        let at = pose.at(Vec3::new(0.0, y, z));
        glam::Vec2::new(at.z, at.y)
    })
}

#[test]
fn floppies_lean_apart_and_stay_in_their_box() {
    // As the models' README.md have the frontmost, the floor, the back wall inside, and the front one
    // with its height and how much it leans out.
    let boxes = [
        (&BOX_35, Vec3::new(0.0, 0.05055, 0.07157), 0.0035, -0.0975, 0.0955, 0.034, 0.0),
        (&BOX_525, Vec3::new(0.0, 0.070703, 0.1265), 0.006, -0.1717, 0.1535, 0.045, 0.34),
    ];
    for (own, front, floor, back, wall, height, slope) in boxes {
        assert!(own.slot(0, own.room, 0.0).position.distance(front) < 2e-5);
        assert!(own.slot(own.room - 1, own.room, 0.0).position.distance(own.slot) < 1e-5);
        // Its label to the front.
        assert!((own.slot(0, 1, 0.0).rotation * Vec3::Y).z > 0.9);
        for count in [1, 7, own.room] {
            for step in 0..=(count - 1) * 4 {
                let at = step as f32 / 4.0;
                let pose = |i: usize| own.slot(i, count, (at - i as f32).clamp(0.0, 1.0));
                let all: Vec<_> = (0..count).map(|i| section(own, &pose(i))).collect();
                for two in all.windows(2) {
                    // The one behind is wholly behind the back of the one before it.
                    let (from, to) = (two[0][0], two[0][1]);
                    let out = (to - from).perp().normalize();
                    assert!(two[1].iter().all(|p| (*p - from).dot(out) > -1e-4), "{:?} {count} {at}", own.kind);
                }
                // Over the front wall, the back one and the floor.
                for p in all.iter().flatten() {
                    assert!(p.y > floor && p.x > back, "{:?} {count} {at} {p}", own.kind);
                    assert!(p.y > height || p.x < wall + slope * (p.y - floor), "{:?} {count} {at} {p}", own.kind);
                }
            }
        }
    }
}

#[test]
fn boxes_stand_on_the_shelf_over_the_desk_and_books_do_not() {
    let shapes = room::shapes(crate::settings::Location::Room);
    let (top, space) = (shapes.box_shelf.unwrap(), wall(shapes).unwrap());
    // Over the desk, above the eyes and at the wall behind the monitor.
    let desk = shapes.table();
    assert!(top.min.x >= desk.min.x && top.max.x <= desk.max.x && top.min.y > 0.2 && top.min.z < -1.2);
    // Deep enough for a box of 5.25" floppies, which is 352 mm with its grip.
    assert!(top.max.z - top.min.z > 0.352 + INSET);
    let mut taken: Vec<Bounds> = Vec::new();
    while let Some(at) = on_wall(shapes, &BOX_35.shut, &taken) {
        let own = around(&at, &BOX_35.shut);
        assert!(own.min.cmpge(space.min).all() && own.max.cmple(space.max).all(), "{own:?}");
        assert!((own.min.y - top.min.y).abs() < 1e-5 && (top.max.z - own.max.z - INSET).abs() < 1e-5);
        assert!(taken.iter().all(|other| own.min.x >= other.max.x + GAP - 1e-5));
        assert_eq!(target(shapes, Some(&at)).unwrap().min, space.min);
        taken.push(own);
    }
    assert_eq!(taken.len(), 10);
    // The bigger ones fit too, also beside the others.
    let mut mixed = taken[..2].to_vec();
    while let Some(at) = on_wall(shapes, &BOX_525.shut, &mixed) {
        let own = around(&at, &BOX_525.shut);
        assert!(own.min.cmpge(space.min).all() && own.max.cmple(space.max).all(), "{own:?}");
        assert!(mixed.iter().all(|other| own.min.x >= other.max.x + GAP - 1e-5));
        mixed.push(own);
    }
    assert!(mixed.len() >= 5, "{}", mixed.len());
    // A place that is given up is the next one's.
    let gone = taken.remove(3);
    let again = around(&on_wall(shapes, &BOX_35.shut, &taken).unwrap(), &BOX_35.shut);
    assert!(again.min.distance(gone.min) < 1e-5);
    // A book's place is in the bookcase, whatever stands there, and so is what is aimed at for it.
    let case = bookcase(shapes).unwrap();
    let at = book(free(shapes, &BOOKS, standing(BOOK), &taken).unwrap(), BOOK);
    assert!(at.position.cmpge(case.min).all() && at.position.cmple(case.max).all());
    assert_eq!(target(shapes, Some(&at)).unwrap().min, case.min);
    assert_eq!(target(shapes, None).unwrap().min, case.min);
}
