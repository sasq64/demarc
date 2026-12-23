use super::*;

/// Baking takes seconds in a debug build.
static SCENE: LazyLock<Scene> = LazyLock::new(|| Scene::new(false, Monitor::Commodore));
static UNLIT: LazyLock<Scene> = LazyLock::new(|| Scene::unlit(false, Monitor::Commodore));

/// Of all but the C64.
fn nearest(at: Vec3, normal: Vec3) -> usize {
    (0..SCENE.surfaces.last().unwrap().first)
        .filter(|&i| SCENE.normals[i].dot(normal) > 0.9)
        .min_by(|&a, &b| {
            let distance = |i: usize| SCENE.positions[i].distance(at);
            distance(a).total_cmp(&distance(b))
        })
        .unwrap()
}

#[test]
fn triangles_face_the_way_of_their_normal() {
    for t in UNLIT.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|i| UNLIT.positions[t[i] as usize]);
        // The C64 has a few without an area.
        assert!((b - a).cross(c - a).dot(UNLIT.normals[t[0] as usize]) >= 0.0);
    }
}

#[test]
fn the_screen_lights_what_is_in_front_of_it() {
    let mut light = Vec::new();
    SCENE.light(&[Vec3::ONE; PATCH_COUNT], 1.0, &mut light);
    let at = |x, y, z, normal| light[nearest(Vec3::new(x, y, z), normal)].x;
    let front = at(-0.25, -0.45, -0.68, Vec3::Y);
    let side = at(-0.46, -0.45, -0.68, Vec3::Y);
    let behind = at(0.0, -0.45, -1.35, Vec3::Y);
    assert!(
        front > 2.0 * side && side > 2.0 * behind && behind > 0.0,
        "{front} {side} {behind}"
    );
    // Under the table only what bounces off the room gets there.
    assert!(at(0.0, -1.2, -0.8, Vec3::Y) < 0.1 * front);
    // A white screen does not light more than itself.
    assert!(light.iter().all(|l| l.x < SCREEN_GAIN * 1.2));
}

#[test]
fn mixed_reality_has_only_the_monitor_and_the_c64() {
    for monitor in Monitor::ALL {
        let scene = Scene::unlit(true, monitor);
        for &i in &scene.indices {
            let at = scene.positions[i as usize];
            let up = Vec3::new(at.x, 1.0, at.z);
            let hit = hit_monitor(monitor, 0.03, up, Vec3::NEG_Y).or(hit_c64(0.0, up, Vec3::NEG_Y));
            assert!(hit.is_some() && at.y > DESK - 1e-3, "{at}");
        }
    }
    // Lit by the real room, from above.
    let scene = Scene::new(true, Monitor::Commodore);
    let mut light = Vec::new();
    scene.light(&Patches::default(), 1.0, &mut light);
    let top = scene.normals.iter().position(|n| n.y > 0.99).unwrap();
    assert!(light[top].x > 0.5);
}

#[test]
fn stand_ins_are_inside_their_monitor() {
    for monitor in Monitor::ALL {
        let scene = Scene::unlit(true, monitor);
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
fn the_c64_covers_its_stand_ins_on_the_table() {
    let surface = UNLIT.surfaces.last().unwrap();
    let model = &UNLIT.positions[surface.first..];
    let low = model.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    assert!((low - DESK).abs() < 1e-3);
    // In front of the monitor, and not over the table's edge.
    assert!(model.iter().all(|p| p.z < -0.42 && p.z > -0.752));
    let hidden = (surface.first..UNLIT.positions.len()).filter(|&i| {
        let at = UNLIT.positions[i] + UNLIT.normals[i] * OFFSET;
        let inside = |b: &Block| at.cmpgt(b.min).all() && at.cmplt(b.max).all();
        UNLIT.blocks.iter().any(inside)
    });
    let hidden = hidden.count();
    assert!(hidden * 20 < model.len(), "{hidden}");
}

#[test]
fn each_key_of_the_c64_is_hit_from_the_eyes() {
    assert_eq!(UNLIT.keys.len(), 66);
    let codes: std::collections::HashSet<_> = UNLIT.keys.iter().map(|k| k.code).collect();
    assert_eq!(codes.len(), 66);
    let end = UNLIT.positions.len();
    for (i, key) in UNLIT.keys.iter().enumerate() {
        let top = key.pose.at(Vec3::Y * key.max[1]);
        assert!(top.z > -0.7 && top.z < -0.45 && key.vertices.end <= end);
        let model = &UNLIT.positions[key.vertices.clone()];
        let near = |p: &Vec3| key.pose.find(*p).abs().max_element() < 0.09;
        assert!(model.iter().all(near));
        let (hit, distance) = UNLIT.hit_key(Vec3::ZERO, top.normalize()).unwrap();
        assert_eq!(hit, i);
        assert!((distance - top.length()).abs() < 5e-3);
        // Its case is not in front of it.
        assert!(hit_c64(0.0, Vec3::ZERO, top.normalize()).is_none_or(|c| c > distance - 0.02));
    }
}

#[test]
fn a_ray_finds_the_monitor() {
    let distance = hit_monitor(
        Monitor::Commodore,
        0.03,
        Vec3::ZERO,
        SCREEN_CENTER.normalize(),
    )
    .unwrap();
    assert!(distance > 0.6 && distance < SCREEN_CENTER.length());
    assert!(
        hit_monitor(
            Monitor::Commodore,
            0.03,
            Vec3::ZERO,
            -SCREEN_CENTER.normalize()
        )
        .is_none()
    );
    assert!(hit_monitor(Monitor::Commodore, 0.03, Vec3::ZERO, Vec3::X).is_none());
    assert_eq!(
        hit_monitor(Monitor::Commodore, 0.03, SCREEN_CENTER, Vec3::X),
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
fn the_phone_is_lit_by_the_screen_it_faces() {
    let mut phone = Phone::new();
    let mut shine = |rotation| {
        let pose = Pose {
            position: SCREEN_CENTER + Vec3::Z * 0.4,
            rotation,
            scale: 1.0,
        };
        phone.place(&pose, false);
        let mut light = Vec::new();
        phone.light(&[Vec3::ONE; PATCH_COUNT], 0.0, &mut light);
        let glass = phone.model.iter().position(|v| v[1].z > 0.99).unwrap();
        light[glass].x
    };
    assert_eq!(shine(Quat::IDENTITY), 0.0);
    assert!(shine(Quat::from_rotation_y(std::f32::consts::PI)) > 0.1);
}

#[test]
fn the_phones_screen_is_on_its_front() {
    let phone = Phone::new();
    for [at, _, _] in &phone.model {
        assert!(at.z < 1e-4, "{at} covers the screen");
        assert!(hit_phone(0.0, Vec3::new(at.x, at.y, 1.0), Vec3::NEG_Z).is_some());
    }
}
