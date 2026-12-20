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
