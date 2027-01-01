use super::*;

const SIZE: [f32; 3] = [0.18, 0.23, 0.035];
const KINDS: [BoxType; 3] = [BoxType::Simple, BoxType::Lid, BoxType::Book];

fn item(size: Vec3) -> Item {
    let half = size.with_y(0.0) / 2.0;
    Item { bounds: Bounds { min: -half, max: half.with_y(size.y) }, turn: Quat::IDENTITY }
}

/// The corners of `item` in its slot, in the frame of the box on its back.
fn lying(item: &Item, slot: &Slot) -> (Vec3, Vec3) {
    let Bounds { min, max } = item.bounds;
    let (a, b) = (slot.pose.at(min), slot.pose.at(max));
    (a.min(b), a.max(b))
}

#[test]
fn a_shut_one_is_as_large_as_it_says() {
    for kind in KINDS {
        let own = GameBox::new(kind, SIZE, [0.0; 4]);
        let Bounds { min, max } = own.bounds();
        let shape = own.shape(0.0, &Regions::default());
        let all = || shape.positions.iter().copied();
        let (low, high) = all().fold((Vec3::MAX, Vec3::MIN), |(a, b), at| (a.min(at), b.max(at)));
        assert!((low - min).abs().max_element() < 1e-4, "{kind:?} {low} {min}");
        assert!((high - max).abs().max_element() < 1e-4, "{kind:?} {high} {max}");
        let size = if kind == BoxType::Simple { [0.18, 0.23, 0.035] } else { [0.18, 0.035, 0.23] };
        assert!((high - low - Vec3::from(size)).abs().max_element() < 1e-4);
    }
}

#[test]
fn its_triangles_face_as_their_normals_however_far_it_is_open() {
    for kind in KINDS {
        let own = GameBox::new(kind, SIZE, [0.0; 4]);
        let count = own.shape(0.0, &Regions::default()).positions.len();
        for open in [0.0, 0.3, 0.5, 0.8, 1.0] {
            let shape = own.shape(open, &Regions::default());
            assert_eq!(shape.positions.len(), count);
            for corners in shape.indices.as_chunks::<3>().0 {
                let [a, b, c] = corners.map(|i| shape.positions[i as usize]);
                let flat = (b - a).cross(c - a);
                // The edges of the cardboard have no area in some places.
                if flat.length() > 1e-10 {
                    let normal = shape.normals[corners[0] as usize];
                    assert!(flat.normalize().dot(normal) > 0.99, "{kind:?} {open}");
                }
            }
        }
    }
}

#[test]
fn a_ray_hits_what_is_seen() {
    for kind in KINDS {
        let own = GameBox::new(kind, SIZE, [0.0; 4]);
        let middle = own.bounds().middle();
        let down = Ray { from: middle + Vec3::Y, dir: Vec3::NEG_Y };
        let shut = own.hit(0.0, down).unwrap();
        assert!((shut - (1.0 - own.bounds().max.y / 2.0)).abs() < 1e-3, "{kind:?} {shut}");
        // Into it, to the other side.
        let open = own.hit(1.0, down).unwrap();
        assert!(open > shut + 0.02, "{kind:?} {open}");
        assert!(own.hit(0.0, Ray { from: middle + Vec3::new(1.0, 1.0, 0.0), dir: Vec3::NEG_Y }).is_none());
    }
}

#[test]
fn an_open_one_lies_on_what_it_stood_on() {
    for kind in KINDS {
        let own = GameBox::new(kind, SIZE, [0.0; 4]);
        for open in [0.0, 0.5, 1.0] {
            let shape = own.shape(open, &Regions::default());
            let low = shape.positions.iter().map(|at| at.y).fold(f32::MAX, f32::min);
            assert!(low > -0.002, "{kind:?} {open} {low}");
        }
    }
    // The cover lies beside the tray, the lid under it.
    let wide = |kind| {
        let shape = GameBox::new(kind, SIZE, [0.0; 4]).shape(1.0, &Regions::default());
        let xs = || shape.positions.iter().map(|at| at.x);
        (xs().fold(f32::MAX, f32::min), xs().fold(f32::MIN, f32::max))
    };
    assert!(wide(BoxType::Book).0 < -0.25 && wide(BoxType::Book).1 < 0.091);
    assert!(wide(BoxType::Lid).0 > -0.095 && wide(BoxType::Lid).1 < 0.095);
}

#[test]
fn an_open_cover_slopes_from_the_top_of_the_spine_to_the_table() {
    let own = GameBox::new(BoxType::Book, SIZE, [0.0; 4]);
    let cover = own.slabs.iter().find(|slab| slab.part == Part::Lid).unwrap();
    let pose = own.part(Part::Lid, 1.0);
    let (near, far) = (pose.at(cover.min), pose.at(cover.max));
    assert!((near - Vec3::new(-0.09, SIZE[2] - WALL, -0.115)).length() < 1e-4, "{near}");
    assert!(far.y.abs() < 1e-4 && far.x < -0.26, "{far}");
    // The spine stays on the tray.
    assert!(own.slabs.iter().any(|slab| slab.part == Part::Tray && slab.prints[2] == Some(Side::Left)));
}

#[test]
fn things_lie_apart_in_it() {
    let items = [
        item(Vec3::new(0.03, 0.003, 0.03)),
        item(Vec3::new(0.14, 0.004, 0.2)),
        item(Vec3::new(0.09, 0.003, 0.094)),
        item(Vec3::new(0.03, 0.01, 0.03)),
    ];
    for kind in KINDS {
        let own = GameBox::new(kind, SIZE, [0.0; 4]);
        let (slots, squeeze) = own.slots(&items);
        assert!(slots.len() == items.len() && squeeze == 1.0);
        let all: Vec<_> = items.iter().zip(&slots).map(|(item, slot)| lying(item, slot)).collect();
        let (low, high) = own.hull();
        for (i, (a, b)) in all.iter().enumerate() {
            assert!(a.cmpgt(low).all() && b.cmplt(high).all(), "{kind:?} {i} {a} {b}");
            for (c, d) in &all[..i] {
                assert!(b.cmple(c + 1e-5).any() || a.cmpge(d - 1e-5).any(), "{kind:?} {i}");
            }
        }
    }
}

#[test]
fn things_lie_inside_its_margins() {
    let margins = [0.02, 0.01, 0.03, 0.04];
    let items = [item(Vec3::new(0.3, 0.005, 0.4)), item(Vec3::new(0.05, 0.003, 0.05)), item(Vec3::new(0.12, 0.003, 0.05))];
    for kind in [BoxType::Lid, BoxType::Book] {
        let own = GameBox::new(kind, SIZE, margins);
        let (low, high) = own.hull();
        let [left, top, right, bottom] = margins;
        let (low, high) = (low + Vec3::new(left, 0.0, top), high - Vec3::new(right, 0.0, bottom));
        let (slots, _) = own.slots(&items);
        for (item, slot) in items.iter().zip(&slots) {
            let (a, b) = lying(item, slot);
            assert!(a.cmpgt(low).all() && b.cmplt(high).all(), "{kind:?} {a} {b}");
        }
        // The tray is solid up to there, and as high as its walls.
        let trays = || own.slabs.iter().filter(|slab| slab.part == Part::Tray);
        let depth = |x: f32, z: f32| {
            let ray = Ray { from: Vec3::new(x, 1.0, z), dir: Vec3::NEG_Y };
            1.0 - trays().filter_map(|slab| hit_box(slab.min, slab.max, 0.0, ray)).fold(f32::MAX, f32::min)
        };
        let frame = SIZE[2] - WALL;
        for (x, z) in [(low.x, 0.0), (high.x, 0.0), (0.0, low.z), (0.0, high.z)] {
            let out = Vec2::new(x, z).normalize() * 0.001;
            assert!((depth(x + out.x, z + out.y) - frame).abs() < 1e-4, "{kind:?} {x} {z}");
            assert!((depth(x - out.x, z - out.y) - WALL).abs() < 1e-4, "{kind:?} {x} {z}");
        }
    }
}

#[test]
fn what_is_too_large_or_too_thick_is_made_to_fit() {
    let large = [item(Vec3::new(0.3, 0.005, 0.4))];
    let thick = [item(Vec3::new(0.15, 0.03, 0.2)), item(Vec3::new(0.15, 0.03, 0.2))];
    for kind in KINDS {
        let own = GameBox::new(kind, SIZE, [0.0; 4]);
        let (slots, _) = own.slots(&large);
        assert!(slots[0].pose.scale < 0.6);
        let (a, b) = lying(&large[0], &slots[0]);
        let (low, high) = own.hull();
        assert!(a.cmpgt(low).all() && b.cmplt(high).all());
        let (_, squeeze) = own.slots(&thick);
        assert!(squeeze > 0.3 && squeeze < 0.6, "{squeeze}");
    }
}

#[test]
fn what_is_behind_comes_up_higher_out_of_a_flap() {
    let own = GameBox::new(BoxType::Simple, SIZE, [0.0; 4]);
    let items = [item(Vec3::new(0.14, 0.004, 0.2)), item(Vec3::new(0.13, 0.004, 0.19))];
    let (slots, _) = own.slots(&items);
    let top = |i: usize, open: f32| {
        let pose = own.held(&slots[i], open);
        let Bounds { min, max } = items[i].bounds;
        pose.at(min).y.max(pose.at(max).y)
    };
    for i in 0..2 {
        assert!(top(i, 0.0) < SIZE[1] && top(i, 1.0) > SIZE[1] + 0.05);
    }
    assert!(top(0, 1.0) > top(1, 1.0));
    // The one behind is further from the front, which is at +z.
    assert!(own.held(&slots[0], 1.0).position.z < own.held(&slots[1], 1.0).position.z);
}

#[test]
fn a_lid_covers_the_sides_whole() {
    let own = GameBox::new(BoxType::Lid, SIZE, [0.0; 4]);
    let (low, high) = own.hull();
    for y in [0.02, 0.5, 0.98] {
        let at = low.lerp(high, 0.5).with_y(high.y * y);
        for dir in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let ray = Ray { from: at + dir, dir: -dir };
            let hits = |slab: &&Slab| hit_box(slab.min, slab.max, 0.0, ray).is_some();
            let first = own.slabs.iter().filter(hits).min_by(|a, b| {
                let far = |slab: &Slab| hit_box(slab.min, slab.max, 0.0, ray).unwrap();
                far(a).total_cmp(&far(b))
            });
            assert_eq!(first.unwrap().part, Part::Lid);
        }
    }
}
