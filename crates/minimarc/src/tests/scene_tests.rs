use super::*;

static SCENE: LazyLock<Scene> = LazyLock::new(|| Scene::new(false, Monitor::Commodore));

fn nearest(at: Vec3, normal: Vec3) -> usize {
    (0..SCENE.positions.len())
        .filter(|&i| SCENE.normals[i].dot(normal) > 0.9)
        .min_by(|&a, &b| {
            let distance = |i: usize| SCENE.positions[i].distance(at);
            distance(a).total_cmp(&distance(b))
        })
        .unwrap()
}

#[test]
fn triangles_face_the_way_of_their_normal() {
    for t in SCENE.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|i| SCENE.positions[t[i] as usize]);
        assert!((b - a).cross(c - a).dot(SCENE.normals[t[0] as usize]) > 0.0);
    }
}

#[test]
fn the_screen_lights_what_is_in_front_of_it() {
    let mut light = Vec::new();
    SCENE.light(&[Vec3::ONE; PATCH_COUNT], 1.0, &mut light);
    let at = |x, y, z, normal| light[nearest(Vec3::new(x, y, z), normal)].x;
    let front = at(0.27, -0.45, -0.65, Vec3::Y);
    let side = at(0.45, -0.45, -0.65, Vec3::Y);
    let behind = at(0.0, -0.45, -1.35, Vec3::Y);
    assert!(front > 2.0 * side && side > 2.0 * behind && behind > 0.0);
    // Under the table only what bounces off the room gets there.
    assert!(at(0.0, -1.2, -0.8, Vec3::Y) < 0.1 * front);
    // A white screen does not light more than itself.
    assert!(light.iter().all(|l| l.x < SCREEN_GAIN * 1.2));
}

#[test]
fn mixed_reality_has_only_the_monitor() {
    for monitor in Monitor::ALL {
        let scene = Scene::new(true, monitor);
        let mut light = Vec::new();
        scene.light(&Patches::default(), 1.0, &mut light);
        for &i in &scene.indices {
            let at = scene.positions[i as usize];
            let up = Vec3::new(at.x, 1.0, at.z);
            assert!(hit_monitor(monitor, up, Vec3::NEG_Y).is_some() && at.y > DESK - 1e-3);
        }
        // Lit by the real room, from above.
        let top = scene.normals.iter().position(|n| n.y > 0.99).unwrap();
        assert!(light[top].x > 0.5);
    }
}

#[test]
fn stand_ins_are_inside_their_monitor() {
    for monitor in Monitor::ALL {
        let scene = Scene::new(true, monitor);
        let last = scene.faces.last().unwrap();
        let first = last.first + (last.cells[0] + 1) * (last.cells[1] + 1);
        let hidden = (first..scene.positions.len()).filter(|&i| {
            let at = scene.positions[i] + scene.normals[i] * OFFSET;
            let inside = |b: &Block| at.cmpgt(b.min).all() && at.cmplt(b.max).all();
            scene.blocks.iter().any(inside)
        });
        let hidden = hidden.count();
        // But for what is down in its holes.
        assert!(
            hidden * 20 < scene.positions.len() - first,
            "{monitor:?}: {hidden}"
        );
    }
}

#[test]
fn a_ray_finds_the_monitor() {
    let distance = hit_monitor(Monitor::Commodore, Vec3::ZERO, SCREEN_CENTER.normalize()).unwrap();
    assert!(distance > 0.6 && distance < SCREEN_CENTER.length());
    assert!(hit_monitor(Monitor::Commodore, Vec3::ZERO, -SCREEN_CENTER.normalize()).is_none());
    assert!(hit_monitor(Monitor::Commodore, Vec3::ZERO, Vec3::X).is_none());
    assert_eq!(
        hit_monitor(Monitor::Commodore, SCREEN_CENTER, Vec3::X),
        Some(0.0)
    );
}

#[test]
fn a_patch_lights_its_own_side() {
    let mut patches = [Vec3::ZERO; PATCH_COUNT];
    patches[PATCHES.0] = Vec3::X;
    let mut light = Vec::new();
    SCENE.light(&patches, 1.0, &mut light);
    let bevel = Vec3::new(0.7, 0.0, 0.7);
    let left = light[nearest(
        SCREEN_CENTER + Vec3::new(-0.141, -0.015, 0.009) * MONITOR_SCALE,
        bevel,
    )];
    let right = light[nearest(
        SCREEN_CENTER + Vec3::new(0.141, -0.015, 0.009) * MONITOR_SCALE,
        bevel * Vec3::new(-1.0, 1.0, 1.0),
    )];
    assert!(left.x > 4.0 * right.x);
    assert!(left.x > 10.0 * left.y);
}

#[test]
fn patches_take_the_colors_under_them() {
    let red = u32::from_ne_bytes([255, 0, 0, 255]);
    let blue = u32::from_ne_bytes([0, 0, 255, 255]);
    let pixels: Vec<u32> = (0..384 * 272)
        .map(|i| if i % 384 < 192 { red } else { blue })
        .collect();
    let colors = Colors::new(384, 272, &pixels);
    let size = (400, 300);
    let full = colors.patches(size, (0.0, 0.0, 400.0, 300.0), [0.0, 0.0, 1.0, 1.0]);
    assert!(full[0].distance(Vec3::X) < 1e-3 && full[3].distance(Vec3::Z) < 1e-3);
    // Only the right half of the frame, on the right half of the screen.
    let half = colors.patches(size, (200.0, 0.0, 200.0, 300.0), [0.5, 0.0, 0.5, 1.0]);
    assert_eq!(half[0], Vec3::ZERO);
    assert!(half[2].distance(Vec3::Z) < 1e-3);
}

#[test]
fn the_view_ends_at_its_tangents() {
    let eye = Vec3::new(0.1, 0.2, 0.3);
    let m = view_projection(eye, Quat::IDENTITY, [-1.0, 0.5, 0.8, -1.2], 0.1);
    let corner = m.project_point3(eye + Vec3::new(1.0, 1.6, -2.0));
    assert!(corner.distance(Vec3::new(1.0, 1.0, 0.05)) < 1e-4);
    let corner = m.project_point3(eye + Vec3::new(-0.1, -0.12, -0.1));
    assert!(corner.distance(Vec3::new(-1.0, -1.0, 1.0)) < 1e-4);
}

#[test]
fn the_tablet_is_lit_by_the_screen_it_faces() {
    let mut tablet = Tablet::new();
    let mut shine = |rotation| {
        let pose = Pose {
            position: SCREEN_CENTER + Vec3::Z * 0.4,
            rotation,
            scale: 1.0,
        };
        tablet.place(&pose, false);
        let mut light = Vec::new();
        tablet.light(&[Vec3::ONE; PATCH_COUNT], 0.0, &mut light);
        let glass = tablet.model.iter().position(|v| v[1].z > 0.99).unwrap();
        light[glass].x
    };
    assert_eq!(shine(Quat::IDENTITY), 0.0);
    assert!(shine(Quat::from_rotation_y(std::f32::consts::PI)) > 0.1);
}

#[test]
fn the_tablets_screen_is_on_its_front() {
    let tablet = Tablet::new();
    for [at, _, _] in &tablet.model {
        assert!(at.z < 1e-4, "{at} covers the screen");
        assert!(hit_tablet(Vec3::new(at.x, at.y, 1.0), Vec3::NEG_Z).is_some());
    }
}
