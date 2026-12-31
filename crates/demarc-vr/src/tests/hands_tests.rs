use super::*;

#[test]
fn a_vertex_goes_with_its_joints() {
    let mut rest = [Pose::IDENTITY; JOINTS];
    rest[1].position = Vec3::X;
    let vertex = |weights| Vertex {
        position: Vec3::X * 2.0,
        normal: Vec3::X,
        joints: [1, 0, 0, 0],
        weights,
    };
    let mesh = Mesh {
        rest,
        vertices: vec![
            vertex([1.0, 0.0, 0.0, 0.0]),
            vertex([0.5, 0.5, 0.0, 0.0]),
        ],
        indices: Vec::new(),
    };
    let same = mesh.bend(&rest);
    assert!(same.iter().all(|v| v[0].distance(Vec3::X * 2.0) < 1e-5));

    let mut joints = rest;
    joints[1].rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let bent = mesh.bend(&joints);
    assert!(bent[0][0].distance(Vec3::new(1.0, 1.0, 0.0)) < 1e-5);
    assert!(bent[0][1].distance(Vec3::Y) < 1e-5);
    assert!(bent[1][0].distance(Vec3::new(1.5, 0.5, 0.0)) < 1e-5);
}

fn floppy() -> Grip {
    Grip::Disk { size: Vec3::new(0.133, 0.0016, 0.133) }
}

#[test]
fn a_grip_bends_but_does_not_stretch() {
    let shape = Mesh::plain(0).rest;
    let stick = Grip::Joystick { size: Vec3::new(0.109, 0.116, 0.109) };
    let grips = [floppy(), stick, Grip::Mouse, Grip::Stick].map(|grip| grip.joints(&shape, 0));
    for joints in grips.into_iter().chain([idle(&shape, 0, true, false)]) {
        for i in (THUMB..JOINTS - 1).filter(|i| ![5, 10, 15, 20].contains(i)) {
            let length = |of: &Joints| of[i].position.distance(of[i + 1].position);
            assert!((length(&joints) - length(&shape)).abs() < 1e-4, "{i}");
            assert!((joints[i].rotation.length() - 1.0).abs() < 1e-4);
        }
    }
}

#[test]
fn a_floppy_is_between_the_thumb_and_the_index_finger() {
    for side in 0..2 {
        let joints = floppy().joints(&Mesh::plain(side).rest, side);
        let height = floppy().middle(side).y;
        assert!((joints[THUMB + 3].position.y - height - 0.0008 - SKIN).abs() < 1e-3);
        assert!(joints[FINGERS + 2].position.y < height);
    }
}

#[test]
fn the_left_hand_is_the_right_one_mirrored() {
    let [right, left] = [0, 1].map(|side| floppy().joints(&Mesh::plain(side).rest, side));
    for (a, b) in right.into_iter().zip(left) {
        assert!(mirrored(a).position.distance(b.position) < 1e-4);
        assert!(mirrored(a).rotation.dot(b.rotation).abs() > 0.9999);
    }
    let middle = [0, 1].map(|side| floppy().middle(side).x);
    assert_eq!(middle[0], -middle[1]);
}

#[test]
fn the_fingertips_are_on_the_mouse() {
    let joints = Grip::Mouse.joints(&Mesh::plain(0).rest, 0);
    for (finger, tip) in MOUSE_TIPS.into_iter().enumerate() {
        let away = joints[FINGERS + 5 * finger + 4].position.distance(tip);
        assert!((away - SKIN).abs() < 1e-3, "{finger}: {away}");
    }
    let away = joints[THUMB + 3].position.distance(MOUSE_THUMB);
    assert!((away - SKIN).abs() < 1e-3, "thumb: {away}");
}
