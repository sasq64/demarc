use super::*;
use crate::objects::chosen_at;
use crate::settings::{Keyboard, Location, Monitor};

const BOX: Bounds = Bounds { min: Vec3::new(-0.1, 0.0, -0.05), max: Vec3::new(0.1, 0.02, 0.05) };
const TABLE: Bounds = Bounds { min: Vec3::new(-0.7, -0.5, -1.2), max: Vec3::new(0.7, -0.45, -0.5) };

fn at(x: f32, z: f32, yaw: f32) -> Footprint {
    let pose = Pose {
        position: Vec3::new(x, 0.0, z),
        rotation: Quat::from_rotation_y(yaw),
        scale: 1.0,
    };
    Footprint::new(&pose, &BOX)
}

#[test]
fn turned_boxes_overlap_by_their_own_sides() {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
    assert!(at(0.0, 0.0, 0.0).overlaps(&at(0.19, 0.0, 0.0)));
    assert!(!at(0.0, 0.0, 0.0).overlaps(&at(0.2, 0.0, 0.0)));
    // On end, one is only half as wide.
    assert!(!at(0.0, 0.0, 0.0).overlaps(&at(0.16, 0.0, FRAC_PI_2)));
    assert!(at(0.0, 0.0, 0.0).overlaps(&at(0.0, 0.14, FRAC_PI_2)));
    // Their upright boxes would overlap here.
    assert!(!at(0.0, 0.0, FRAC_PI_4).overlaps(&at(0.1, 0.1, FRAC_PI_4)));
    assert!(at(0.0, 0.0, FRAC_PI_4).overlaps(&at(0.1, -0.1, FRAC_PI_4)));
}

#[test]
fn it_turns_the_short_way_to_lie_along_another() {
    for yaw in [0.0, 0.3, 0.7, 1.2, 2.0, 3.5, 6.0] {
        for other in [0.0, 0.5, 1.6] {
            let turn = at(0.0, 0.0, yaw).turn_to(&at(0.0, 0.0, other));
            assert!(turn.abs() < std::f32::consts::FRAC_PI_4 + 1e-4);
            let quarters = (yaw + turn - other) / std::f32::consts::FRAC_PI_2;
            assert!((quarters - quarters.round()).abs() < 1e-4, "{yaw} {other} {turn}");
        }
    }
}

#[test]
fn a_free_spot_is_near_on_the_table_and_clear() {
    let own = at(0.0, -0.8, 0.0);
    assert_eq!(own.free_spot(Some(&TABLE), &[]), Some(own.center));
    let others = [at(0.02, -0.8, 0.3), at(-0.2, -0.8, 0.0)];
    let spot = own.free_spot(Some(&TABLE), &others).unwrap();
    assert!(own.at(spot).fits(Some(&TABLE), &others));
    assert!(spot.distance(own.center) < 0.16, "{spot}");
    // Over the edge it comes in to it.
    let edge = at(0.69, -0.51, 0.0).free_spot(Some(&TABLE), &[]).unwrap();
    assert!(edge.distance(Vec2::new(0.6, -0.55)) < 1e-4, "{edge}");
    let far = at(5.0, 5.0, 0.0);
    assert_eq!(far.free_spot(None, &[]), Some(far.center));
}

#[test]
fn a_full_table_has_no_free_spot() {
    let all = Footprint::new(&Pose::IDENTITY, &TABLE);
    assert_eq!(at(0.0, -0.8, 0.0).free_spot(Some(&TABLE), &[all]), None);
    let small = Bounds { max: Vec3::new(-0.6, 0.0, -0.5), ..TABLE };
    assert_eq!(at(-0.65, -0.8, 0.0).free_spot(Some(&small), &[]), None);
}

#[test]
fn on_a_top_it_sticks_out_no_more_than_it_may() {
    let top = at(0.0, 0.0, 0.0);
    let near = |a: Vec2, b: Vec2| a.distance(b) < 1e-5;
    assert!(near(at(0.03, -0.02, 0.0).onto(&top, 0.05), Vec2::new(0.03, -0.02)));
    assert!(near(at(0.3, -0.3, 0.0).onto(&top, 0.05), Vec2::new(0.05, -0.05)));
    assert!(near(at(0.3, -0.3, 0.0).onto(&top, 0.0), Vec2::ZERO));
    // On end it is 0.05 narrower than the top, and 0.05 deeper.
    let turned = at(0.3, 0.3, std::f32::consts::FRAC_PI_2);
    assert!(near(turned.onto(&top, 0.05), Vec2::new(0.1, 0.0)));
}

#[test]
fn it_lies_flat_and_keeps_its_heading() {
    let yaw = Quat::from_rotation_y(0.7);
    let tilted = Quat::from_rotation_x(0.4) * yaw;
    let lies = flat(tilted, false);
    assert!((lies * Vec3::Y).distance(Vec3::Y) < 1e-5);
    assert!((lies * Vec3::X).dot(yaw * Vec3::X) > 0.95);
    let over = Quat::from_rotation_x(2.8) * yaw;
    assert!((flat(over, true) * Vec3::Y).distance(Vec3::NEG_Y) < 1e-5);
    assert!((flat(over, false) * Vec3::Y).distance(Vec3::Y) < 1e-5);
}

#[test]
fn a_fall_ends_where_it_goes_and_gets_faster() {
    let from = Pose { position: Vec3::Y * 0.3, ..Pose::IDENTITY };
    let mut fall = Fall::new(from, &Pose::IDENTITY);
    assert!(fall.pose(&Pose::IDENTITY).is_near(&from));
    let mut heights = vec![0.3];
    while fall.advance(0.02) {
        heights.push(fall.pose(&Pose::IDENTITY).position.y);
    }
    let steps: Vec<_> = heights.windows(2).map(|h| h[0] - h[1]).collect();
    assert!(steps.len() > 5 && steps.windows(2).all(|s| s[0] < s[1]));
    assert!(fall.pose(&Pose::IDENTITY).is_near(&Pose::IDENTITY));
}

#[test]
fn everything_starts_clear_of_the_rest() {
    for location in Location::ALL {
        let shapes = crate::room::shapes(location);
        let table = Bounds { min: shapes.table().min, max: shapes.table().max };
        let lamp = Footprint::new(&Pose::IDENTITY, &shapes.lamp_foot);
        for (monitor, keyboard) in Monitor::ALL.into_iter().flat_map(|m| Keyboard::ALL.map(|k| (m, k))) {
            let objects = chosen_at(location, monitor, keyboard);
            let there = objects.iter().filter(|o| o.rests && o.is_there(location, false, keyboard.id()));
            // The monitor stands on that.
            let has_desktop = there.clone().any(|o| o.top.is_some());
            let there = there.filter(|o| !has_desktop || o.slot.as_deref() != Some("monitor"));
            let prints = there.map(|o| (&o.id, Footprint::new(&o.start(), &o.bounds()), o.start()));
            let on_desk: Vec<_> = prints
                .filter(|(_, _, start)| shapes.top_under(start.position).is_some() || *start == Pose::IDENTITY)
                .collect();
            assert!(on_desk.len() >= 2);
            for (i, (id, own, _)) in on_desk.iter().enumerate() {
                assert!(own.fits(Some(&table), &[lamp]), "{location:?} {id}: {own:?}");
                for (other, print, _) in &on_desk[..i] {
                    // The CM14's glass bulges out over the ST's back.
                    if (id.as_str(), other.as_str()) == ("cm14", "atarist") {
                        continue;
                    }
                    assert!(!own.overlaps(print), "{location:?}: {id} and {other}");
                }
            }
        }
    }
}

#[test]
fn small_things_share_a_top_without_overlap() {
    const DIE: Bounds = Bounds { min: Vec3::new(-0.01, 0.0, -0.01), max: Vec3::new(0.01, 0.02, 0.01) };
    let die = |x: f32, z: f32| Footprint::new(&Pose { position: Vec3::new(x, 0.0, z), ..Pose::IDENTITY }, &DIE);
    let top = at(0.0, 0.0, 0.3);
    assert_eq!(die(0.0, 0.0).spot_on(&top, &[]), Some(Vec2::ZERO));
    let second = die(0.0, 0.0).spot_on(&top, &[die(0.0, 0.0)]).unwrap();
    assert!(!die(second.x, second.y).overlaps(&die(0.0, 0.0)) && second.length() < 0.05, "{second}");
    // From beside it, all of it is on it.
    let edge = die(0.3, 0.0).spot_on(&top, &[]).unwrap();
    assert!(top.grown(-0.0099).contains(edge), "{edge}");
    let small = die(0.0, 0.0);
    assert!(die(0.0, 0.0).spot_on(&small, &[die(0.0, 0.0)]).is_none());
    assert!(top.spot_on(&small, &[]).is_none());
}
