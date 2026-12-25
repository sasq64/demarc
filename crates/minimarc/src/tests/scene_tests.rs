use super::*;
use crate::player::objects::chosen;
use crate::settings::{Keyboard, Monitor};

/// Baking takes seconds in a debug build.
static BAKED: LazyLock<Baked> = LazyLock::new(|| SCENE.bake(Placed::HOME, cores()));
static SCENE: LazyLock<Scene> = LazyLock::new(|| scene(Keyboard::C64));

fn scene(keyboard: Keyboard) -> Scene {
    scene_of(false, Monitor::Commodore, keyboard)
}

fn scene_of(mixed: bool, monitor: Monitor, keyboard: Keyboard) -> Scene {
    let of = |role| object(role, monitor, keyboard);
    Scene::new(mixed, of(Role::Screen), of(Role::Keys))
}

fn object(role: Role, monitor: Monitor, keyboard: Keyboard) -> &'static Object {
    let mut objects = chosen(monitor, keyboard).into_iter();
    objects.find(|object| object.role == role).unwrap()
}

fn a(role: Role) -> &'static Object {
    object(role, Monitor::Commodore, Keyboard::C64)
}

fn keyboard_foot() -> Vec3 {
    a(Role::Keys).foot(Quat::IDENTITY)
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
    BAKED.light(0, &[Vec3::ONE; PATCH_COUNT], 0.0, &mut light);
    let at = |x, y, z, normal| light[nearest(Vec3::new(x, y, z), normal)].x;
    let front = at(-0.25, -0.45, -0.68, Vec3::Y);
    let side = at(-0.46, -0.45, -0.68, Vec3::Y);
    let behind = at(0.0, -0.45, -1.35, Vec3::Y);
    assert!(
        front > 2.0 * side && side > 2.0 * behind && behind > 0.0,
        "{front} {side} {behind}"
    );
    // Under the table only what bounces off the room gets there.
    let under = at(0.0, -1.2, -0.8, Vec3::Y) - NIGHT.x;
    assert!(under < 0.1 * front, "{under} {front}");
    // A white screen does not light more than itself.
    assert!(light.iter().all(|l| l.x < SCREEN_GAIN * 1.2));
}

#[test]
fn mixed_reality_has_only_the_monitor_and_the_keyboard() {
    for monitor in Monitor::ALL {
        let scene = scene_of(true, monitor, Keyboard::C64);
        for &i in &scene.indices {
            let at = scene.positions[i as usize];
            let up = Vec3::new(at.x, 1.0, at.z);
            let hit = object(Role::Screen, monitor, Keyboard::C64).hit(0.03, up, Vec3::NEG_Y);
            let hit = hit.or(a(Role::Keys).hit(0.0, up, Vec3::NEG_Y));
            assert!(hit.is_some() && at.y > DESK - 1e-3, "{at}");
        }
    }
    // Lit by the real room, from above.
    let scene = scene_of(true, Monitor::Commodore, Keyboard::C64);
    let mut light = Vec::new();
    let baked = scene.bake(Placed::HOME, cores());
    baked.light(0, &Patches::default(), 1.0, &mut light);
    let top = scene.normals.iter().position(|n| n.y > 0.99).unwrap();
    assert!(light[top].x > 0.5);
}

#[test]
fn stand_ins_are_inside_their_monitor() {
    for monitor in Monitor::ALL {
        let scene = scene_of(true, monitor, Keyboard::C64);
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
            let middle = (key.min.x + key.max.x) / 2.0;
            let top = key.pose.at(Vec3::new(middle, key.max.y, 0.0));
            assert!(top.z > -0.7 && top.z < -0.45 && key.vertices.end <= end);
            let model = &scene.positions[key.vertices.clone()];
            let near = |p: &Vec3| key.pose.find(*p).abs().max_element() < 0.09;
            assert!(model.iter().all(near));
            let (hit, distance) = scene.hit_key(Vec3::ZERO, top.normalize()).unwrap();
            assert_eq!(hit, i);
            assert!((distance - top.length()).abs() < 5e-3);
            // The case is not in front of it.
            let case = object(Role::Keys, Monitor::Tv, keyboard).hit(0.0, Vec3::ZERO, top.normalize());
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
    let placed = Placed {
        keyboard: moved,
        ..Placed::HOME
    };
    let baked = SCENE.bake(placed, cores());
    let shine = |baked: &Baked, i: usize| {
        let mut light = Vec::new();
        baked.light(0, &[Vec3::ONE; PATCH_COUNT], 0.0, &mut light);
        light[i].x
    };
    // On the table, under where the keyboard starts.
    let under = nearest(keyboard_foot(), Vec3::Y);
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
    let monitor = a(Role::Screen);
    let ahead = SCREEN_CENTER.normalize();
    let distance = monitor.hit(0.03, Vec3::ZERO, ahead).unwrap();
    assert!(distance > 0.6 && distance < SCREEN_CENTER.length());
    assert!(monitor.hit(0.03, Vec3::ZERO, -ahead).is_none());
    assert!(monitor.hit(0.03, Vec3::ZERO, Vec3::X).is_none());
    assert_eq!(monitor.hit(0.03, SCREEN_CENTER, Vec3::X), Some(0.0));
}

#[test]
fn a_patch_lights_its_own_side() {
    let mut patches = [Vec3::ZERO; PATCH_COUNT];
    patches[PATCHES.0] = Vec3::X;
    let mut light = Vec::new();
    BAKED.light(0, &patches, 0.0, &mut light);
    let bevel = Vec3::new(0.7, 0.0, 0.7);
    let left = light[nearest(
        SCREEN_CENTER + Vec3::new(-0.141, -0.015, 0.009),
        bevel,
    )];
    let right = light[nearest(
        SCREEN_CENTER + Vec3::new(0.141, -0.015, 0.009),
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
    let mut phone = Loose::new(a(Role::Ui));
    let mut shine = |rotation| {
        let pose = Pose {
            position: SCREEN_CENTER + Vec3::Z * 0.4,
            rotation,
            scale: 1.0,
        };
        phone.place(&pose, &Pose::IDENTITY, false);
        let mut light = Vec::new();
        phone.light(&[Vec3::ONE; PATCH_COUNT], 0.0, &mut light);
        let glass = phone.model.iter().position(|v| v[1].z > 0.99).unwrap();
        light[glass].x
    };
    assert_eq!(shine(Quat::IDENTITY), NIGHT.x);
    assert!(shine(Quat::from_rotation_y(std::f32::consts::PI)) > 0.1);
}

#[test]
fn the_mouse_starts_on_the_table_beside_the_keyboard() {
    let mouse = Loose::new(a(Role::Mouse));
    let start = a(Role::Mouse).start().position;
    for [at, normal, _] in &mouse.model {
        assert!(a(Role::Mouse).hit(1e-4, *at + *normal, -*normal).is_some(), "{at}");
        let at = *at + start;
        assert!(at.y > DESK - 1e-4 && over_table(at));
        for keyboard in Keyboard::ALL {
            assert!(object(Role::Keys, Monitor::Tv, keyboard).hit(0.01, at, Vec3::Y).is_none());
        }
    }
    let eyes = a(Role::Mouse).hit(0.0, -start, start.normalize()).unwrap();
    assert!((eyes - start.length()).abs() < 0.06);
}

#[test]
fn the_mouse_turns_with_its_textures() {
    let mouse = Loose::new(a(Role::Mouse));
    let turn = Quat::from_rotation_y(1.0);
    for (v, [_, normal, _]) in mouse.surface(turn).iter().zip(&mouse.model) {
        assert!(Vec3::from_slice(v).distance(turn * *normal) < 1e-5);
    }
}

#[test]
fn a_button_of_the_mouse_goes_down() {
    let mut mouse = Loose::new(a(Role::Mouse));
    mouse.place(&Pose::IDENTITY, &Pose::IDENTITY, false);
    let up = mouse.positions.clone();
    mouse.pressed = [false, true];
    mouse.place(&Pose::IDENTITY, &Pose::IDENTITY, false);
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
    let beside = Vec3::new(1.5, SHAPES.room.min.y - 0.03, -0.6);
    assert_eq!(put_down(beside, false), beside.with_y(SHAPES.room.min.y));
    // A real table may go on.
    let beside = beside.with_y(DESK - 0.03);
    assert_eq!(put_down(beside, false), beside);
    assert_eq!(put_down(beside, true), beside.with_y(DESK));

    let to = Vec3::new(2.0, 0.3, -0.7);
    let on = over.with_y(DESK);
    assert_eq!(slide(on, to, false), Vec3::new(SHAPES.table().max.x, DESK, -0.7));
    assert_eq!(slide(on, to, true), to.with_y(DESK));
    assert_eq!(slide(on.with_y(0.1), to, false), to.with_y(0.1));
}

fn books() -> Vec<&'static Object> {
    let objects = chosen(Monitor::Commodore, Keyboard::C64).into_iter();
    objects.filter(|object| object.model == "books").collect()
}

fn bounds(book: &Object) -> (Vec3, Vec3) {
    let book = Loose::new(book);
    let corners = book.model.iter().map(|v| v[0]);
    corners.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)))
}

#[test]
fn the_books_start_on_the_desk_and_in_the_bookcase() {
    let on_desk = |start: &Pose| (start.position.y - DESK).abs() < 1e-4;
    assert_eq!(books().iter().filter(|book| on_desk(&book.start())).count(), 1);
    // The others stand on a shelf, their spines to the room.
    let bookcase = &SHAPES.blocks[3];
    for object in books() {
        let (min, max) = bounds(object);
        assert!(min.y.abs() < 1e-4 && min.x + max.x < 1e-4, "{}", object.id);
        let book = Loose::new(object);
        assert_eq!(book.indices.len() % 3, 0);
        assert!(book.indices.iter().all(|i| (*i as usize) < book.model.len()));
        let start = object.start();
        if on_desk(&start) {
            continue;
        }
        let corners = [min, max].map(|corner| start.at(corner));
        let (low, high) = (corners[0].min(corners[1]), corners[0].max(corners[1]));
        assert!((low.y - (1.07 - 1.17)).abs() < 1e-4);
        assert!(low.cmpge(bookcase.min).all() && high.cmple(bookcase.max).all());
        assert!((start.rotation * Vec3::NEG_X).x > 0.99);
    }
}

#[test]
fn a_book_is_taken_by_its_box_and_stands_on_its_lowest_corner() {
    let book = books()[0];
    let (min, max) = bounds(book);
    let above = Vec3::new(0.0, 1.0, 0.0);
    let hit = book.hit(0.0, above, Vec3::NEG_Y).unwrap();
    assert!((hit - (1.0 - max.y)).abs() < 1e-5);
    let beside = above + Vec3::X * (max.x + 0.01);
    assert!(book.hit(0.0, beside, Vec3::NEG_Y).is_none());
    assert!((book.foot(Quat::IDENTITY).y - min.y).abs() < 1e-5);
    // On its spine, which is at -x.
    let foot = book.foot(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
    assert!((foot.x - min.x).abs() < 1e-5);
}

#[test]
fn the_phones_screen_is_on_its_front() {
    let phone = Loose::new(a(Role::Ui));
    for [at, _, _] in &phone.model {
        assert!(at.z < 1e-4, "{at} covers the screen");
        assert!(a(Role::Ui).hit(0.0, Vec3::new(at.x, at.y, 1.0), Vec3::NEG_Z).is_some());
    }
}

#[test]
fn the_lamp_shines_on_the_desk() {
    let under = Vec3::new(-0.206, DESK, -0.736);
    let open = |_, _| false;
    let light = lamp(open, under, Vec3::Y);
    // As much as Blender has in the lightmap there.
    assert!(light.x > 2.0 && light.x < 3.2, "{light}");
    assert_eq!(lamp(open, under, Vec3::NEG_Y), Vec3::ZERO);
    assert_eq!(lamp(|_, _| true, under, Vec3::Y), Vec3::ZERO);
    // Outside its cone.
    assert_eq!(lamp(open, Vec3::new(-2.0, 0.0, 1.0), Vec3::X), Vec3::ZERO);
}

/// How much is left of the lamp's light on the room at a point, and how much gets there from
/// the screen.
fn on_the_room(at: Vec3, normal: Vec3) -> (f32, f32) {
    let room = SCENE.room.as_ref().unwrap();
    let nearest = (0..room.lit)
        .filter(|&i| room.normals[i].dot(normal) > 0.9)
        .min_by_key(|&i| (room.positions[i].distance(at) * 1e6) as u32);
    let light = BAKED.room[nearest.unwrap()].map(|v| v as f32 / 65535.0);
    (light[PATCH_COUNT], light[..PATCH_COUNT].iter().sum())
}

#[test]
fn the_monitor_and_the_keyboard_shade_the_room() {
    let (lamp, screen) = on_the_room(Vec3::new(-0.3, DESK, -0.6), Vec3::Y);
    assert!(lamp > 0.99 && screen > 0.015, "{lamp} {screen}");
    let (lamp, screen) = on_the_room(Vec3::new(0.0, DESK, -0.95), Vec3::Y);
    assert!(lamp < 0.2 && screen < 0.01, "{lamp} {screen}");
    assert!(on_the_room(Vec3::new(0.0, DESK, -0.62), Vec3::Y).0 < 0.2);
}

#[test]
fn the_desks_shadow_is_under_what_stands_there() {
    let shade = |x: f32, z: f32| {
        let uv = (Vec3::new(x, 0.0, z) - SHAPES.table().min) / (SHAPES.table().max - SHAPES.table().min);
        let (width, height) = DESK_SHADE;
        BAKED.desk[(uv.z * height as f32) as usize * width + (uv.x * width as f32) as usize]
    };
    assert!(shade(0.0, -0.62) < 60 && shade(0.0, -0.95) < 60);
    assert_eq!((shade(-0.4, -0.6), shade(-0.5, -1.0)), (255, 255));
}

#[test]
fn the_blocks_are_where_the_room_is() {
    let room = SCENE.room.as_ref().unwrap();
    let low = room.positions[..room.lit]
        .iter()
        .fold(Vec3::MAX, |a, b| a.min(*b));
    assert_eq!(SHAPES.table().max.y, DESK);
    assert!((low.y - SHAPES.room.min.y).abs() < 1e-3 && (low.x - SHAPES.room.min.x).abs() < 1e-3);
    // The desk's top.
    let top = |p: &&Vec3| (p.y - DESK).abs() < 1e-3 && over_table(**p);
    assert!(room.positions.iter().filter(top).count() > 500);
    // What stands on it does so on something.
    for block in &SCENE.blocks[SHAPES.blocks.len()..] {
        for x in [block.min.x, block.max.x] {
            for z in [block.min.z, block.max.z] {
                assert!(over_table(Vec3::new(x, 0.0, z)));
            }
        }
    }
}

#[test]
fn the_screens_light_moves_with_the_monitor() {
    let monitor = Pose {
        position: Vec3::new(-0.1, 0.0, 0.1),
        rotation: Quat::from_rotation_y(0.4),
        scale: 1.2,
    };
    let own = |scene: &Scene, i| scene.mover(i, &Placed::HOME).is_some();
    // Turned and scaled with all that it lights, it is as before.
    let placed = Placed {
        monitor,
        keyboard: monitor,
    };
    for i in (0..SCENE.positions.len())
        .step_by(97)
        .filter(|&i| own(&SCENE, i))
    {
        let light = |placed: &Placed| {
            let (at, normal) = SCENE.vertex(i, placed);
            let sum: Vec3 = share(|_, _| false, &placed.monitor, at, normal, 2)
                .iter()
                .sum();
            sum.x
        };
        assert!((light(&placed) - light(&Placed::HOME)).abs() < 1e-3);
    }
    // Its shadow on the desk goes along too.
    let aside = Placed {
        monitor: Pose {
            position: Vec3::X * 0.45,
            ..Pose::IDENTITY
        },
        ..Placed::HOME
    };
    let texel = |x: f32, z: f32| {
        let uv = (Vec3::new(x, 0.0, z) - SHAPES.table().min) / (SHAPES.table().max - SHAPES.table().min);
        (uv.z * DESK_SHADE.1 as f32) as usize * DESK_SHADE.0 + (uv.x * DESK_SHADE.0 as f32) as usize
    };
    let baked = SCENE.bake(aside, cores());
    assert!(BAKED.desk[texel(-0.05, -1.0)] < 60 && baked.desk[texel(-0.05, -1.0)] == 255);
}

#[test]
fn a_ray_finds_the_lamp() {
    let hit = |at: Vec3| hit_lamp(Vec3::ZERO, at.normalize());
    for at in [
        SHAPES.bulb.at,
        Vec3::new(-0.53, -0.43, -1.06),
        Vec3::new(-0.563, -0.196, -1.093),
        Vec3::new(-0.47, 0.022, -1.0),
    ] {
        let distance = hit(at).unwrap();
        assert!((distance - at.length()).abs() < 0.11, "{at} {distance}");
        assert!(hit_lamp(Vec3::ZERO, -at.normalize()).is_none());
    }
    // The monitor, and between the arms.
    assert!(hit(SCREEN_CENTER).is_none());
    assert!(hit(Vec3::new(-0.42, -0.15, -1.0)).is_none());
}
