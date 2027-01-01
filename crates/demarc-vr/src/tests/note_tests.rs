use super::*;
use crate::objects;
use crate::settings::{Keyboard, Monitor};

fn cork() -> Bounds {
    let objects = objects::chosen(Monitor::Commodore, Keyboard::C64);
    objects.iter().find_map(|object| object.notes).unwrap()
}

#[test]
fn notes_are_on_the_cork_and_beside_each_other() {
    let cork = cork();
    let places: Vec<_> = (0..).map_while(|n| place(&cork, n)).collect();
    assert_eq!(places.len(), 28);
    let corners = |pose: &Pose| {
        [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].map(|(x, y)| pose.at(Vec3::new(x, y, 0.0) * SIZE))
    };
    for (i, own) in places.iter().enumerate() {
        for at in corners(own) {
            assert!(at.cmpge(cork.min).all() && at.cmple(cork.max).all(), "{i}: {at}");
        }
        // None is over another, even when both are turned.
        let apart = |other: &Pose| {
            let away = (own.position - other.position).abs();
            away.max_element() > SIZE * (1.0 + TILT)
        };
        assert!(places[..i].iter().all(apart), "{i}");
    }
    assert!(places[0].position.x < places[1].position.x && places[0].position.y > places[7].position.y);
}

#[test]
fn a_note_faces_the_room() {
    let shape = shape();
    for corners in shape.indices.as_chunks::<3>().0 {
        let [a, b, c] = corners.map(|i| shape.positions[i as usize]);
        assert!((b - a).cross(c - a).z > 0.0);
    }
    assert!(shape.positions.iter().all(|at| (GLUED..=LIFTED).contains(&at.z)));
}

#[test]
fn text_is_written_as_large_as_fits() {
    let inked = |text: &str| {
        let picture = picture(text).unwrap();
        let pixels = &picture.pixels.as_chunks::<4>().0[..(PIXELS * PIXELS) as usize];
        let on: Vec<_> = (0..PIXELS * PIXELS).filter(|&i| pixels[i as usize][0] < 120).collect();
        let (xs, ys) = (on.iter().map(|i| i % PIXELS), on.iter().map(|i| i / PIXELS));
        (xs.clone().min().unwrap(), xs.max().unwrap(), ys.clone().min().unwrap(), ys.max().unwrap())
    };
    let (left, right, top, bottom) = inked("Settings");
    assert!(left > 10 && right < PIXELS - 10 && right - left > PIXELS / 2, "{left} {right}");
    let (_, _, high, low) = inked("Settings and a few more words than go on a line");
    assert!(low - high > 2 * (bottom - top));
    assert!(picture(&"word ".repeat(500)).is_err());
}
