use super::*;

fn near(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-4
}

#[test]
fn a_panel_faces_the_eyes() {
    for center in [
        Vec3::new(0.0, 0.0, -2.0),
        Vec3::new(0.0, -0.6, -1.2),
        Vec3::new(1.0, 0.5, -1.0),
    ] {
        let panel = Panel::facing_eyes(center, Vec2::ONE);
        assert!(near(panel.rotation * Vec3::Z, -center.normalize()));
        // Not rolled.
        assert!((panel.rotation * Vec3::X).y.abs() < 1e-4);
    }
}

#[test]
fn a_ray_finds_its_point_on_the_panel() {
    let panel = Panel::facing_eyes(Vec3::new(0.0, -0.6, -1.2), Vec2::new(0.9, 0.5));
    let hand = Vec3::new(0.2, -0.3, -0.1);
    for uv in [
        Vec2::new(0.1, 0.9),
        Vec2::new(0.5, 0.5),
        Vec2::new(1.2, 0.0),
    ] {
        let to = panel.at(uv);
        let (distance, found) = panel.hit(hand, (to - hand).normalize()).unwrap();
        assert!(found.distance(uv) < 1e-4, "{found} for {uv}");
        assert!((distance - hand.distance(to)).abs() < 1e-4);
        assert_eq!(inside(found), uv.x <= 1.0);
    }
}

#[test]
fn the_top_left_is_up_and_to_the_left() {
    let panel = Panel::facing_eyes(Vec3::new(0.0, 0.0, -2.0), Vec2::new(2.0, 1.0));
    assert!(near(panel.at(Vec2::ZERO), Vec3::new(-1.0, 0.5, -2.0)));
}

#[test]
fn a_ray_away_from_the_panel_misses() {
    let panel = Panel::facing_eyes(Vec3::new(0.0, 0.0, -2.0), Vec2::ONE);
    assert!(panel.hit(Vec3::ZERO, Vec3::Z).is_none());
    assert!(panel.hit(Vec3::ZERO, Vec3::X).is_none());
    assert!(panel.hit(Vec3::new(0.0, 0.0, -3.0), Vec3::Z).is_none());
}

#[test]
fn a_beam_joins_its_ends_and_faces_the_eye() {
    let (from, to) = (Vec3::new(0.2, -0.4, -0.2), Vec3::new(0.0, 0.1, -2.0));
    let beam = beam(from, to, 0.01, Vec3::ZERO).unwrap();
    assert!(near(beam.at(Vec2::new(0.5, 1.0)), from));
    assert!(near(beam.at(Vec2::new(0.5, 0.0)), to));
    let normal = beam.rotation * Vec3::Z;
    assert!(normal.dot(-beam.center) > 0.0);
}

#[test]
fn a_panel_finds_what_a_point_is_over() {
    let panel = Panel::facing_eyes(Vec3::new(0.3, -0.2, -0.5), Vec2::new(0.08, 0.16));
    let uv = Vec2::new(0.2, 0.7);
    let (found, height) = panel.find(panel.at(uv) + panel.rotation * Vec3::Z * 0.03);
    assert!(found.distance(uv) < 1e-4);
    assert!((height - 0.03).abs() < 1e-5);
}

#[test]
fn what_is_held_follows_the_hand_upright() {
    let held = Pose {
        position: Vec3::new(0.5, 1.2, -0.3),
        rotation: Quat::from_rotation_y(0.4),
        scale: 1.5,
    };
    let pivot = Vec3::new(0.0, -0.2, -0.8);
    let hand = Pose {
        position: Vec3::new(0.2, 1.0, 0.1),
        rotation: Quat::from_rotation_y(0.3) * Quat::from_rotation_x(-0.5),
        scale: 1.0,
    };
    let grab = Grab::new(&hand, &held, pivot);
    let same = grab.follow(&hand);
    assert!(near(same.position, held.position));
    assert!(same.rotation.angle_between(held.rotation) < 1e-3);

    let turn = Quat::from_rotation_y(0.7);
    let turned = grab.follow(&Pose {
        position: hand.position + Vec3::X,
        rotation: turn * hand.rotation,
        scale: 1.0,
    });
    let expected = hand.position + Vec3::X + turn * (held.at(pivot) - hand.position);
    assert!(near(turned.at(pivot), expected));
    assert!(turned.rotation.angle_between(turn * held.rotation) < 1e-3);

    let tilted = grab.follow(&Pose {
        rotation: Quat::from_rotation_z(0.6) * hand.rotation,
        ..hand
    });
    assert!(near(tilted.rotation * Vec3::Y, Vec3::Y));
}

#[test]
fn what_is_in_the_hand_turns_with_it() {
    let (pivot, offset) = (Vec3::new(0.0, 0.01, 0.02), Vec3::new(0.0, 0.03, -0.1));
    let far = Pose { position: Vec3::new(1.0, 0.0, -3.0), ..Pose::IDENTITY };
    let hand = Pose {
        position: Vec3::new(0.2, 1.0, 0.1),
        rotation: Quat::from_rotation_x(-0.5),
        scale: 1.0,
    };
    let turn = Quat::from_rotation_y(std::f32::consts::PI);
    let held = Grab::in_hand(&far, pivot, offset, turn).follow(&hand);
    assert!(near(held.at(pivot), hand.at(offset)));
    assert!(held.rotation.angle_between(hand.rotation * turn) < 1e-3);
}

#[test]
fn what_is_held_goes_further_along_the_ray() {
    let held = Pose {
        position: Vec3::NEG_Z,
        ..Pose::IDENTITY
    };
    let mut grab = Grab::new(&Pose::IDENTITY, &held, Vec3::ZERO);
    grab.adjust(0.0, 2.0);
    assert!(near(
        grab.follow(&Pose::IDENTITY).position,
        held.position * 2.0
    ));
    grab.adjust(0.5, 1000.0);
    let moved = grab.follow(&Pose::IDENTITY);
    assert!(near(moved.position, held.position * 8.0));
    assert!(moved.rotation.angle_between(Quat::from_rotation_y(0.5)) < 1e-3);
}

#[test]
fn a_panel_needs_finer_levels_up_close() {
    let panel = Panel::facing_eyes(Vec3::NEG_Z, Vec2::new(0.36, 0.27));
    let halvings = |z| panel.halvings(Vec3::new(0.0, 0.0, z), 2880);
    assert!((2.0..3.0).contains(&halvings(0.0)));
    assert!(halvings(-0.85) < 0.0);
    // The nearest part counts, not the middle.
    let side = panel.halvings(Vec3::new(0.18, 0.0, -0.85), 2880);
    assert!((side - halvings(-0.85)).abs() < 1e-3);
    assert!(halvings(-1.0).is_finite());
}

#[test]
fn two_hands_resize_what_is_held_around_its_pivot() {
    let pivot = Vec3::new(0.0, -0.2, -0.8);
    let mut grab = Grab::new(&Pose::IDENTITY, &Pose::IDENTITY, pivot);
    grab.stretch(Some(0.3));
    grab.stretch(Some(0.6));
    let held = grab.follow(&Pose::IDENTITY);
    assert!((held.scale - 2.0).abs() < 1e-4);
    assert!(near(held.at(pivot), pivot));
    // Letting go and taking hold again goes on from there.
    grab.stretch(None);
    grab.stretch(Some(0.2));
    assert!((grab.follow(&Pose::IDENTITY).scale - 2.0).abs() < 1e-4);
    grab.stretch(Some(9.0));
    assert_eq!(grab.follow(&Pose::IDENTITY).scale, Grab::SCALE.1);
}

#[test]
fn a_point_is_found_where_it_was_put() {
    let pose = Pose {
        position: Vec3::new(0.5, 1.2, -0.3),
        rotation: Quat::from_rotation_y(0.4),
        scale: 1.7,
    };
    let point = Vec3::new(0.1, -0.2, -0.8);
    assert!(near(pose.find(pose.at(point)), point));
}

#[test]
fn a_saved_place_comes_back_unless_it_is_far_away() {
    for yaw in [0.4, 3.0, -2.5] {
        let pose = Pose {
            position: Vec3::new(0.5, 1.2, -0.3),
            rotation: Quat::from_rotation_y(yaw),
            scale: 1.7,
        };
        let back = Pose::from_saved(&pose.to_saved(), Vec3::Y).unwrap();
        assert!(near(back.position, pose.position));
        assert!(near(back.rotation * Vec3::X, pose.rotation * Vec3::X));
        assert_eq!(back.scale, pose.scale);
        assert!(Pose::from_saved(&pose.to_saved(), Vec3::X * 9.0).is_none());
        let old = Pose::from_saved(&[0.5, 1.2, -0.3, yaw, 1.7], Vec3::Y).unwrap();
        assert!(near(old.rotation * Vec3::X, pose.rotation * Vec3::X));
    }
    assert!(Pose::from_saved(&[f32::NAN; 8], Vec3::ZERO).is_none());
    assert!(Pose::from_saved(&[0.0; 8], Vec3::ZERO).is_none());
}

#[test]
fn what_is_held_freely_turns_every_way() {
    let held = Pose {
        position: Vec3::new(0.3, -0.2, -0.5),
        rotation: Quat::from_rotation_x(0.3),
        scale: 1.2,
    };
    let grab = Grab::new(&Pose::IDENTITY, &held, Vec3::ZERO).free();
    let turn = Quat::from_rotation_z(0.8) * Quat::from_rotation_x(-0.5);
    let turned = grab.follow(&Pose {
        rotation: turn,
        ..Pose::IDENTITY
    });
    assert!(near(turned.position, turn * held.position));
    assert!(turned.rotation.angle_between(turn * held.rotation) < 1e-3);
}

#[test]
fn a_pose_within_another_is_at_the_same_place() {
    let pose = |x, yaw, scale| Pose {
        position: Vec3::new(x, 1.2, -0.3),
        rotation: Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.2),
        scale,
    };
    let (a, around) = (pose(0.5, 0.4, 1.7), pose(-0.2, -1.0, 0.6));
    let point = Vec3::new(0.1, -0.2, 0.3);
    assert!(near(around.at(a.within(&around).at(point)), a.at(point)));
}

#[test]
fn a_panel_is_in_front_of_another() {
    let far = Panel::facing_eyes(Vec3::NEG_Z, Vec2::ONE);
    let near = Panel::facing_eyes(Vec3::new(0.3, 0.0, -0.4), Vec2::splat(0.3));
    assert!(in_front(&near, &far));
    assert!(!in_front(&far, &near));
}
