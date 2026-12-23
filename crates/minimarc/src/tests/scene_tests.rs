use super::*;

/// Baking takes seconds in a debug build.
static BAKED: LazyLock<Baked> = LazyLock::new(|| SCENE.bake(Pose::IDENTITY, cores()));
static SCENE: LazyLock<Scene> = LazyLock::new(|| scene(Keyboard::C64));

fn scene(keyboard: Keyboard) -> Scene {
    Scene::new(false, Monitor::Commodore, keyboard)
}

/// Of all but the keyboard.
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
    for t in SCENE.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|i| SCENE.positions[t[i] as usize]);
        // The C64 has a few without an area.
        assert!((b - a).cross(c - a).dot(SCENE.normals[t[0] as usize]) >= 0.0);
    }
}

#[test]
fn the_screen_lights_what_is_in_front_of_it() {
    let mut light = Vec::new();
    BAKED.light(&[Vec3::ONE; PATCH_COUNT], 1.0, &mut light);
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
fn mixed_reality_has_only_the_monitor_and_the_keyboard() {
    for monitor in Monitor::ALL {
        let scene = Scene::new(true, monitor, Keyboard::C64);
        for &i in &scene.indices {
            let at = scene.positions[i as usize];
            let up = Vec3::new(at.x, 1.0, at.z);
            let hit = hit_monitor(monitor, 0.03, up, Vec3::NEG_Y).or(hit_keyboard(
                Keyboard::C64,
                0.0,
                up,
                Vec3::NEG_Y,
            ));
            assert!(hit.is_some() && at.y > DESK - 1e-3, "{at}");
        }
    }
    // Lit by the real room, from above.
    let scene = Scene::new(true, Monitor::Commodore, Keyboard::C64);
    let mut light = Vec::new();
    let baked = scene.bake(Pose::IDENTITY, cores());
    baked.light(&Patches::default(), 1.0, &mut light);
    let top = scene.normals.iter().position(|n| n.y > 0.99).unwrap();
    assert!(light[top].x > 0.5);
}

#[test]
fn stand_ins_are_inside_their_monitor() {
    for monitor in Monitor::ALL {
        let scene = Scene::new(true, monitor, Keyboard::C64);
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
fn keyboards_cover_their_stand_ins_on_the_table() {
    for keyboard in Keyboard::ALL {
        let scene = scene(keyboard);
        let surface = scene.surfaces.last().unwrap();
        let model = &scene.positions[surface.first..];
        let low = model.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!((low - DESK).abs() < 1e-3);
        // In front of the monitor, and not over the table's edge.
        assert!(model.iter().all(|p| p.z < -0.42 && p.z > -0.752));
        let hidden = (surface.first..scene.positions.len()).filter(|&i| {
            let at = scene.positions[i] + scene.normals[i] * OFFSET;
            let inside = |b: &Block| at.cmpgt(b.min).all() && at.cmplt(b.max).all();
            scene.blocks.iter().any(inside)
        });
        let hidden = hidden.count();
        assert!(hidden * 20 < model.len(), "{keyboard:?}: {hidden}");
    }
}

#[test]
fn each_key_is_hit_from_the_eyes() {
    for (keyboard, count) in [(Keyboard::C64, 66), (Keyboard::A1200, 96)] {
        let scene = scene(keyboard);
        assert_eq!(scene.keys.len(), count);
        let codes: std::collections::HashSet<_> = scene.keys.iter().map(|k| k.code).collect();
        assert_eq!(codes.len(), count);
        let end = scene.positions.len();
        for (i, key) in scene.keys.iter().enumerate() {
            // Return and Enter are not where the middle of their box is.
            let middle = (key.min[0] + key.max[0]) / 2.0;
            let top = key.pose.at(Vec3::new(middle, key.max[1], 0.0));
            assert!(top.z > -0.7 && top.z < -0.45 && key.vertices.end <= end);
            let model = &scene.positions[key.vertices.clone()];
            let near = |p: &Vec3| key.pose.find(*p).abs().max_element() < 0.09;
            assert!(model.iter().all(near));
            let (hit, distance) = scene.hit_key(Vec3::ZERO, top.normalize()).unwrap();
            assert_eq!(hit, i);
            assert!((distance - top.length()).abs() < 5e-3);
            // The case is not in front of it.
            let case = hit_keyboard(keyboard, 0.0, Vec3::ZERO, top.normalize());
            assert!(case.is_none_or(|c| c > distance - 0.02), "{}", key.code);
        }
    }
}

#[test]
fn the_caps_lock_light_moves_with_its_key() {
    let scene = scene(Keyboard::A1200);
    let caps = scene
        .keys
        .iter()
        .find(|k| k.code == libretro::RETROK_CAPSLOCK);
    assert_eq!(caps.unwrap().vertices.len(), 152 + 15);
}

#[test]
fn the_keyboards_shadow_moves_with_it() {
    let moved = Pose {
        position: Vec3::X * 0.45,
        rotation: Quat::from_rotation_y(0.3),
        scale: 1.0,
    };
    let baked = SCENE.bake(moved, cores());
    let shine = |baked: &Baked, i: usize| {
        let mut light = Vec::new();
        baked.light(&[Vec3::ONE; PATCH_COUNT], 1.0, &mut light);
        light[i].x
    };
    // On the table, under where the keyboard starts.
    let under = nearest(KEYBOARD_FOOT, Vec3::Y);
    assert!(shine(&baked, under) > 4.0 * shine(&BAKED, under));
    // The keyboard is now beside the screen, not in front of it.
    let key = SCENE.keys[0].vertices.start;
    assert!(shine(&baked, key) < 0.7 * shine(&BAKED, key));
    // As far as its light goes, one that has not moved is anywhere.
    let place = Pose {
        position: Vec3::ONE,
        ..moved
    };
    assert!(place.within(&place).is_near(&Pose::IDENTITY));
    assert!(!moved.is_near(&Pose::IDENTITY));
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
    BAKED.light(&patches, 1.0, &mut light);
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
    let mut phone = Loose::phone();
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
fn the_mouse_starts_on_the_table_beside_the_keyboard() {
    let mouse = Loose::mouse();
    for [at, normal, _] in &mouse.model {
        assert!(hit_mouse(1e-4, *at + *normal, -*normal).is_some(), "{at}");
        let at = *at + MOUSE_AT;
        assert!(at.y > DESK - 1e-4 && over_table(at));
        for keyboard in Keyboard::ALL {
            assert!(hit_keyboard(keyboard, 0.01, at, Vec3::Y).is_none());
        }
    }
    let eyes = hit_mouse(0.0, -MOUSE_AT, MOUSE_AT.normalize()).unwrap();
    assert!((eyes - MOUSE_AT.length()).abs() < 0.06);
}

#[test]
fn the_mouse_turns_with_its_textures() {
    let mouse = Loose::mouse();
    let turn = Quat::from_rotation_y(1.0);
    for (v, [_, normal, _]) in mouse.surface(turn).iter().zip(&mouse.model) {
        assert!(Vec3::from_slice(v).distance(turn * *normal) < 1e-5);
    }
}

#[test]
fn a_button_of_the_mouse_goes_down() {
    let mut mouse = Loose::mouse();
    mouse.place(&Pose::IDENTITY, false);
    let up = mouse.positions.clone();
    mouse.pressed = [false, true];
    mouse.place(&Pose::IDENTITY, false);
    let moved = || up.iter().zip(&mouse.positions).filter(|(a, b)| a != b);
    assert!(moved().count() > 100 && moved().all(|(a, _)| a.x > 0.0));
    let deepest = moved().map(|(a, b)| a.y - b.y).fold(0.0, f32::max);
    assert!((deepest - 0.0012).abs() < 2e-4, "{deepest}");
}

#[test]
fn the_mouse_stays_on_what_it_is_put_on() {
    let over = Vec3::new(0.3, DESK + 0.03, -0.6);
    assert_eq!(put_down(over, false), over.with_y(DESK));
    assert_eq!(put_down(over.with_y(0.0), false), over.with_y(0.0));
    let deep = over.with_y(DESK - 0.1);
    assert_eq!(put_down(deep, false), over.with_y(DESK));
    let beside = Vec3::new(1.5, ROOM.min.y - 0.03, -0.6);
    assert_eq!(put_down(beside, false), beside.with_y(ROOM.min.y));
    // A real table may go on.
    let beside = beside.with_y(DESK - 0.03);
    assert_eq!(put_down(beside, false), beside);
    assert_eq!(put_down(beside, true), beside.with_y(DESK));

    let to = Vec3::new(2.0, 0.3, -0.7);
    let on = over.with_y(DESK);
    assert_eq!(slide(on, to, false), Vec3::new(TABLE.max.x, DESK, -0.7));
    assert_eq!(slide(on, to, true), to.with_y(DESK));
    assert_eq!(slide(on.with_y(0.1), to, false), to.with_y(0.1));
}

#[test]
fn the_phones_screen_is_on_its_front() {
    let phone = Loose::phone();
    for [at, _, _] in &phone.model {
        assert!(at.z < 1e-4, "{at} covers the screen");
        assert!(hit_phone(0.0, Vec3::new(at.x, at.y, 1.0), Vec3::NEG_Z).is_some());
    }
}
