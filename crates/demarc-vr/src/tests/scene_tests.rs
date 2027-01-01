use super::*;
use crate::objects::chosen;
use crate::settings::{Keyboard, Monitor};

/// Baking takes seconds in a debug build.
static BAKED: LazyLock<Baked> = LazyLock::new(|| SCENE.bake(home(), vec![Lamp::Desk; SCENE.bodies.len()], cores()));
const OPEN: Shade = Shade { by: Lamp::Desk, lamp: 1.0, screen: 1.0, room: 1.0, window: 0.0, highlight: 1.0 };
static SCENE: LazyLock<Scene> = LazyLock::new(|| scene(Keyboard::C64));

fn shapes() -> &'static Shapes {
    room::shapes(Location::Room)
}

fn scene(keyboard: Keyboard) -> Scene {
    scene_of(false, Monitor::Commodore, keyboard)
}

fn bodies(mixed: bool, monitor: Monitor, keyboard: Keyboard) -> Vec<(&'static Object, Mesh)> {
    let objects = chosen(monitor, keyboard).into_iter();
    let objects = objects.filter(|o| !o.blocks.is_empty() && o.is_there(Location::Room, mixed, keyboard.id()));
    objects.map(|o| (o, Mesh::new(o).unwrap())).collect()
}

fn scene_of(mixed: bool, monitor: Monitor, keyboard: Keyboard) -> Scene {
    let bodies = bodies(mixed, monitor, keyboard);
    let bodies: Vec<_> = bodies
        .iter()
        .map(|(object, mesh)| (*object, mesh))
        .collect();
    Scene::new(Location::Room, mixed, &bodies)
}

/// Where the bodies start.
fn home() -> Placed {
    let bodies = bodies(false, Monitor::Commodore, Keyboard::C64);
    Placed(bodies.iter().map(|(object, _)| object.start()).collect())
}

fn body(role: Role) -> usize {
    let bodies = bodies(false, Monitor::Commodore, Keyboard::C64);
    bodies
        .iter()
        .position(|(object, _)| object.role == role)
        .unwrap()
}

/// `home` with one of them somewhere else.
fn with(role: Role, pose: Pose) -> Placed {
    let mut placed = home();
    placed.0[body(role)] = pose;
    placed
}

fn mesh(role: Role) -> Mesh {
    Mesh::new(a(role)).unwrap()
}

/// As the shader adds it up.
fn light(baked: &Baked, patches: &Patches, level: f32) -> Vec<Vec3> {
    let (patches, night) = shine(patches, false);
    let lights = baked.all.iter().map(|(transfer, ambient)| {
        let screen = transfer.iter().zip(&patches).map(|(t, p)| *t * *p);
        night + *ambient * level + screen.sum::<Vec3>()
    });
    lights.collect()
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
    let keyboard = &SCENE.bodies[body(Role::Keys)].model;
    (0..SCENE.positions.len())
        .filter(|i| !keyboard.contains(i))
        .filter(|&i| SCENE.normals[i].dot(normal) > 0.9)
        .min_by(|&a, &b| {
            let distance = |i: usize| SCENE.positions[i].distance(at);
            distance(a).total_cmp(&distance(b))
        })
        .unwrap()
}

#[test]
fn triangles_face_the_way_of_their_normal() {
    for object in chosen(Monitor::Commodore, Keyboard::C64) {
        let mesh = Mesh::new(object).unwrap();
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.positions[t[i] as usize]);
            // The C64 has a few without an area.
            let up = (b - a).cross(c - a).dot(mesh.normals[t[0] as usize]);
            assert!(up >= -1e-9, "{}: {up}", object.id);
        }
    }
}

#[test]
fn the_screen_lights_what_is_in_front_of_it() {
    let light = light(&BAKED, &[Vec3::ONE; PATCH_COUNT], 0.0);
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
        let screen = object(Role::Screen, monitor, Keyboard::C64);
        for at in scene
            .bodies
            .iter()
            .flat_map(|body| &scene.positions[body.model.clone()])
        {
            let up = Vec3::new(at.x, 1.0, at.z);
            let of_screen = screen.hit(0.03, Ray::new(up, Vec3::NEG_Y)).is_some();
            let hit = of_screen || a(Role::Keys).hit(0.0, Ray::new(up, Vec3::NEG_Y)).is_some();
            // A monitor starts as much higher as it reaches below the desk.
            let lift = if of_screen { screen.start().position.y } else { 0.0 };
            assert!(hit && at.y + lift > DESK - 1e-3, "{at}");
        }
    }
    // Lit by the real room, from above.
    let scene = scene_of(true, Monitor::Commodore, Keyboard::C64);
    let baked = scene.bake(Placed(vec![Pose::IDENTITY; 2]), vec![Lamp::Desk; 2], cores());
    let top = scene.normals.iter().position(|n| n.y > 0.99).unwrap();
    assert!(baked.all[top].1.x > 0.5);
}

#[test]
fn stand_ins_are_inside_their_objects() {
    for (monitor, keyboard) in Monitor::ALL
        .into_iter()
        .zip(Keyboard::ALL.into_iter().cycle())
    {
        for (object, mesh) in bodies(false, monitor, keyboard) {
            let hidden = mesh
                .positions
                .iter()
                .zip(&mesh.normals)
                .filter(|(at, normal)| {
                    let at = **at + **normal * OFFSET;
                    let inside = |b: &Block| at.cmpgt(b.min).all() && at.cmplt(b.max).all();
                    object.blocks.iter().any(inside)
                });
            let hidden = hidden.count();
            // But for what is down in its holes.
            assert!(
                hidden * 10 < mesh.positions.len(),
                "{}: {hidden}",
                object.id
            );
        }
    }
}

#[test]
fn keyboards_are_on_the_table_in_front_of_the_monitor() {
    for keyboard in Keyboard::ALL {
        let mesh = Mesh::new(object(Role::Keys, Monitor::Tv, keyboard)).unwrap();
        let low = mesh.positions.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!((low - DESK).abs() < 1e-3);
        assert!(mesh.positions.iter().all(|p| p.z < -0.42 && p.z > -0.775));
    }
}

#[test]
fn each_key_is_hit_from_the_eyes() {
    for (keyboard, count) in [(Keyboard::C64, 66), (Keyboard::A1200, 96), (Keyboard::Spectrum, 40), (Keyboard::AtariXl, 62), (Keyboard::AtariSt, 95), (Keyboard::Pc, 101)] {
        let object = object(Role::Keys, Monitor::Tv, keyboard);
        let mesh = Mesh::new(object).unwrap();
        let keys = keys(object, &mesh);
        assert_eq!(keys.len(), count);
        let codes: std::collections::HashSet<_> = keys.iter().map(|k| k.code).collect();
        assert_eq!(codes.len(), count);
        let end = mesh.positions.len();
        for (i, key) in keys.iter().enumerate() {
            // Return and Enter are not where the middle of their box is.
            let middle = (key.min.x + key.max.x) / 2.0;
            let top = key.pose.at(Vec3::new(middle, key.max.y, 0.0));
            assert!(top.z > -0.7 && top.z < -0.45 && key.vertices.end <= end);
            let model = &mesh.positions[key.vertices.clone()];
            let near = |p: &Vec3| key.pose.find(*p).abs().max_element() < 0.09;
            assert!(model.iter().all(near));
            let hits = keys.iter().enumerate();
            let hits = hits.filter_map(|(i, k)| Some((i, k.hit(Ray::new(Vec3::ZERO, top.normalize()))?)));
            let (hit, distance) = hits.min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            assert_eq!(hit, i);
            assert!((distance - top.length()).abs() < 5e-3);
            // The case is not in front of it.
            let case = object.hit(0.0, Ray::new(Vec3::ZERO, top.normalize()));
            assert!(case.is_none_or(|c| c > distance - 0.02), "{}", key.code);
        }
    }
}

#[test]
fn the_caps_lock_light_moves_with_its_key() {
    let object = object(Role::Keys, Monitor::Tv, Keyboard::A1200);
    let keys = keys(object, &Mesh::new(object).unwrap());
    let caps = keys.iter().find(|k| k.code == libretro::RETROK_CAPSLOCK);
    assert_eq!(caps.unwrap().vertices.len(), 152 + 15);
}

#[test]
fn the_keyboards_shadow_moves_with_it() {
    let moved = Pose {
        position: Vec3::X * 0.45,
        rotation: Quat::from_rotation_y(0.3),
        scale: 1.0,
    };
    let baked = SCENE.bake(with(Role::Keys, moved), vec![Lamp::Desk; SCENE.bodies.len()], cores());
    let shine = |baked: &Baked, i: usize| light(baked, &[Vec3::ONE; PATCH_COUNT], 0.0)[i].x;
    // On the table, under where the keyboard starts.
    let under = nearest(keyboard_foot(), Vec3::Y);
    assert!(shine(&baked, under) > 4.0 * shine(&BAKED, under));
    // The keyboard is now beside the screen, not in front of it.
    let keys = keys(self::a(Role::Keys), &mesh(Role::Keys));
    let key = SCENE.bodies[body(Role::Keys)].model.start + keys[0].vertices.start;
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
    let distance = monitor.hit(0.03, Ray::new(Vec3::ZERO, ahead)).unwrap();
    assert!(distance > 0.6 && distance < SCREEN_CENTER.length());
    assert!(monitor.hit(0.03, Ray::new(Vec3::ZERO, -ahead)).is_none());
    assert!(monitor.hit(0.03, Ray::new(Vec3::ZERO, Vec3::X)).is_none());
    assert_eq!(monitor.hit(0.03, Ray::new(SCREEN_CENTER, Vec3::X)), Some(0.0));
}

#[test]
fn a_patch_lights_its_own_side() {
    let mut patches = [Vec3::ZERO; PATCH_COUNT];
    patches[PATCHES.0] = Vec3::X;
    let light = light(&BAKED, &patches, 0.0);
    let bevel = Vec3::new(0.7, 0.0, 0.7);
    let left = light[nearest(SCREEN_CENTER + Vec3::new(-0.141, -0.015, 0.009), bevel)];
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
    let phone = mesh(Role::Ui);
    let shine = |rotation| {
        let pose = Pose {
            position: SCREEN_CENTER + Vec3::Z * 0.4,
            rotation: rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            scale: 1.0,
        };
        let light = light_alone(shapes(), &phone, &pose, &Pose::IDENTITY, OPEN, false, 2);
        let glass = phone.normals.iter().position(|n| n.y > 0.99).unwrap();
        let screen: f32 = light[glass][..PATCH_COUNT].iter().map(|v| *v as f32).sum();
        screen / 65535.0 * SCREEN_GAIN
    };
    assert_eq!(shine(Quat::IDENTITY), 0.0);
    assert!(shine(Quat::from_rotation_y(std::f32::consts::PI)) > 0.1);
}

#[test]
fn what_stands_in_a_shadow_is_dark() {
    let shade = |placed: &Placed, bounds: Bounds, x: f32, z: f32| {
        let position = Vec3::new(x, DESK, z);
        SCENE.shade(placed, bounds, &Pose { position, ..Pose::IDENTITY }, Lamp::Desk)
    };
    let mouse = a(Role::Mouse).bounds();
    let disk = Bounds {
        min: Vec3::new(-0.067, 0.0, -0.067),
        max: Vec3::new(0.067, 0.0016, 0.067),
    };
    let home = home();
    for bounds in [mouse, disk] {
        let open = shade(&home, bounds, -0.4, -0.6);
        // The keyboard is in the way of a little of the screen.
        assert!(open.lamp > 0.95 && open.screen > 0.6, "{open:?}");
        let away = with(Role::Keys, Pose { position: Vec3::X * 5.0, ..Pose::IDENTITY });
        let clear = shade(&away, bounds, -0.4, -0.6);
        assert!(clear.screen > 0.99, "{clear:?}");
        let behind = shade(&home, bounds, 0.0, -0.95);
        assert!(behind.lamp < 0.2, "{behind:?}");
    }
    // The monitor's shadow goes along with it.
    let aside = with(Role::Screen, Pose { position: Vec3::X * 0.45, ..Pose::IDENTITY });
    assert!(shade(&aside, mouse, -0.05, -1.0).lamp > shade(&home, mouse, -0.05, -1.0).lamp + 0.5);

    let pose = Pose { position: Vec3::new(-0.4, DESK, -0.6), ..Pose::IDENTITY };
    let sum = |shade| {
        let light = light_alone(shapes(), &mesh(Role::Mouse), &pose, &Pose::IDENTITY, shade, false, 1);
        light.iter().map(|l| l[PATCH_COUNT] as u64).sum::<u64>()
    };
    let dark = sum(Shade { by: Lamp::Desk, lamp: 0.0, screen: 0.0, room: 1.0, window: 0.0, highlight: 0.0 });
    assert!(dark > 0 && dark * 3 < sum(OPEN));
}

#[test]
fn the_mouse_starts_on_the_table_beside_the_keyboard() {
    let mouse = mesh(Role::Mouse);
    let start = a(Role::Mouse).start().position;
    for (at, normal) in mouse.positions.iter().zip(&mouse.normals) {
        assert!(
            a(Role::Mouse).hit(1e-4, Ray::new(*at + *normal, -*normal)).is_some(),
            "{at}"
        );
        let at = *at + start;
        assert!(at.y > DESK - 1e-4 && is_over(&shapes().tops().next().unwrap(), at));
        for keyboard in Keyboard::ALL {
            assert!(
                object(Role::Keys, Monitor::Tv, keyboard)
                    .hit(0.01, Ray::new(at, Vec3::Y))
                    .is_none()
            );
        }
    }
    let eyes = a(Role::Mouse).hit(0.0, Ray::new(-start, start.normalize())).unwrap();
    assert!((eyes - start.length()).abs() < 0.06);
}

/// What lies on the nightstand has the wall lamp's light as the lightmap has it there, and that of the desk lamp with
/// that off. On the desk the wall lamp does nothing.
#[test]
fn the_nearest_lamp_lights_what_moves() {
    let top = shapes().nightstand.unwrap();
    let on = Pose { position: top.middle().with_y(top.max.y), ..Pose::IDENTITY };
    let desk = Pose { position: Vec3::new(-0.4, DESK, -0.6), ..Pose::IDENTITY };
    let by = |pose: &Pose, shines| Lamp::nearest(shapes(), pose.position, shines);
    assert_eq!([by(&on, true), by(&on, false)], [Lamp::Wall, Lamp::Desk]);
    assert_eq!([by(&desk, true), by(&desk, false)], [Lamp::Desk; 2]);

    let mouse = mesh(Role::Mouse);
    let bounds = a(Role::Mouse).bounds();
    let home = home();
    let light = |pose: &Pose, by| {
        let shade = SCENE.shade(&home, bounds, pose, by);
        assert!(shade.lamp > 0.95, "{shade:?}");
        let light = light_alone(shapes(), &mouse, pose, &Pose::IDENTITY, shade, false, 1);
        let up = mouse.normals.iter().position(|n| n.y > 0.95).unwrap();
        light[up][PATCH_COUNT] as f32 / 65535.0 * AMBIENT_MAX
    };
    let lit = light(&on, Lamp::Wall);
    assert!((0.6..1.2).contains(&lit), "{lit}");

    // So does a body.
    let mut lamps = vec![Lamp::Desk; SCENE.bodies.len()];
    let keys = body(Role::Keys);
    lamps[keys] = Lamp::Wall;
    let middle = a(Role::Keys).bounds().middle();
    let placed = with(Role::Keys, Pose { position: on.position + Vec3::Y * 0.03 - middle, ..Pose::IDENTITY });
    let mean = |baked: &Baked| {
        let light = &baked.bodies[keys];
        light.iter().map(|l| l[PATCH_COUNT] as f32).sum::<f32>() / light.len() as f32 / 65535.0 * AMBIENT_MAX
    };
    let by_desk = mean(&SCENE.bake(placed.clone(), vec![Lamp::Desk; SCENE.bodies.len()], cores()));
    let by_wall = mean(&SCENE.bake(placed, lamps, cores()));
    assert!(by_wall > 0.2 && by_wall > 5.0 * by_desk, "{by_wall} {by_desk}");
}

#[test]
fn what_is_carried_stays_above_the_desk() {
    let over = Vec3::new(0.3, DESK + 0.03, -0.6);
    assert!(shapes().top_under(over).is_some() && shapes().keep_above(over) == over);
    let deep = over.with_y(DESK - 0.1);
    assert!(shapes().top_under(deep).is_some() && shapes().keep_above(deep) == over.with_y(DESK));
    let top = shapes().nightstand.unwrap();
    let on = top.middle().with_y(top.max.y);
    assert!(shapes().keep_above(on - Vec3::Y * 0.02) == on);
    // Under it, and beside it.
    for off in [over.with_y(DESK - 0.3), Vec3::new(1.5, DESK - 0.03, -0.6)] {
        assert!(shapes().top_under(off).is_none() && shapes().keep_above(off) == off);
    }
}

#[test]
fn the_mouse_slides_as_far_as_the_table_goes() {
    let over = Vec3::new(0.3, DESK, -0.6);
    let to = Vec3::new(2.0, 0.3, -0.7);
    let on = over;
    assert_eq!(
        shapes().slide(on, to, false),
        Vec3::new(shapes().table().max.x, DESK, -0.7)
    );
    assert_eq!(shapes().slide(on, to, true), to.with_y(DESK));
    assert_eq!(shapes().slide(on.with_y(0.1), to, false), to.with_y(0.1));
}

#[test]
fn the_phones_screen_is_on_its_front() {
    let phone = mesh(Role::Ui);
    for at in &phone.positions {
        assert!(at.y < 1e-4, "{at} covers the screen");
        assert!(
            a(Role::Ui)
                .hit(0.0, Ray::new(at.with_y(1.0), Vec3::NEG_Y))
                .is_some()
        );
    }
}

#[test]
fn the_lamp_shines_on_the_desk() {
    let under = Vec3::new(-0.206, DESK, -0.736);
    let open = |_, _| false;
    let light = lamp(&shapes().bulb, open, under, Vec3::Y);
    // As much as Blender has in the lightmap there.
    assert!(light.x > 2.0 && light.x < 3.2, "{light}");
    assert_eq!(lamp(&shapes().bulb, open, under, Vec3::NEG_Y), Vec3::ZERO);
    assert_eq!(lamp(&shapes().bulb, |_, _| true, under, Vec3::Y), Vec3::ZERO);
    // Outside its cone.
    assert_eq!(lamp(&shapes().bulb, open, Vec3::new(-2.0, 0.0, 1.0), Vec3::X), Vec3::ZERO);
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
    let desk = SCENE.bake_desk(&home(), true, cores());
    let shade = |x: f32, z: f32| {
        let uv =
            (Vec3::new(x, 0.0, z) - shapes().table().min) / (shapes().table().max - shapes().table().min);
        let (width, height) = DESK_SHADE;
        desk[(uv.z * height as f32) as usize * width + (uv.x * width as f32) as usize]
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
    assert_eq!(shapes().table().max.y, DESK);
    assert!((low.y - shapes().room.min.y).abs() < 1e-3 && (low.x - shapes().room.min.x).abs() < 1e-3);
    // The desk's top.
    let top = |p: &&Vec3| (p.y - DESK).abs() < 1e-3 && is_over(&shapes().tops().next().unwrap(), **p);
    assert!(room.positions.iter().filter(top).count() > 500);
    // What stands on it does so on something.
    for (object, _) in bodies(false, Monitor::Commodore, Keyboard::C64) {
        for block in &object.blocks {
            assert!(
                [block.min, block.max]
                    .map(|p| object.start().at(p))
                    .into_iter()
                    .all(|at| is_over(&shapes().tops().next().unwrap(), at))
            );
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
    // Turned and scaled with all that it lights, it is as before.
    let placed = with(Role::Screen, monitor);
    let own = SCENE.bodies[body(Role::Screen)].model.clone();
    for i in own.step_by(97) {
        let light = |placed: &Placed| {
            let (at, normal) = SCENE.vertex(i, placed);
            let monitor = &placed.0[SCENE.screen];
            let sum: Vec3 = share(|_, _| false, monitor, at, normal, 2).iter().sum();
            sum.x
        };
        assert!((light(&placed) - light(&home())).abs() < 1e-3);
    }
    // Its shadow on the desk goes along too.
    let aside = with(
        Role::Screen,
        Pose {
            position: Vec3::X * 0.45,
            ..Pose::IDENTITY
        },
    );
    let texel = |x: f32, z: f32| {
        let uv =
            (Vec3::new(x, 0.0, z) - shapes().table().min) / (shapes().table().max - shapes().table().min);
        (uv.z * DESK_SHADE.1 as f32) as usize * DESK_SHADE.0 + (uv.x * DESK_SHADE.0 as f32) as usize
    };
    let [before, after] = [home(), aside].map(|placed| SCENE.bake_desk(&placed, true, cores()));
    assert!(before[texel(-0.05, -1.0)] < 60 && after[texel(-0.05, -1.0)] == 255);
}

#[test]
fn fine_shadows_have_all_their_edges() {
    let placed = home();
    let desk = SCENE.bake_desk(&placed, true, cores());
    let (width, height) = DESK_SHADE;
    let table = shapes().table();
    let every = parallel(cores(), width * height, |i| {
        let uv = Vec3::new(
            ((i % width) as f32 + 0.5) / width as f32,
            1.0,
            ((i / width) as f32 + 0.5) / height as f32,
        );
        let at = table.min + (table.max - table.min) * uv;
        let bare = brightness(lamp(&shapes().bulb, |_, _| false, at, Vec3::Y));
        let (there, seen) = SCENE.lamp_seen(&placed, at);
        ((bare * seen + SHADOW) / (bare * there + SHADOW) * 255.0).round() as u8
    });
    let wrong = desk.iter().zip(&every).filter(|(a, b)| a.abs_diff(**b) > 8).count();
    assert!(wrong < 100, "{wrong}");
    // As dark all in all as without.
    let coarse = SCENE.bake_desk(&placed, false, cores());
    let mean = |shade: &[u8]| shade.iter().map(|v| *v as f64).sum::<f64>() / shade.len() as f64;
    assert!((mean(&desk) - mean(&coarse)).abs() < 2.0, "{} {}", mean(&desk), mean(&coarse));
}

#[test]
#[ignore = "takes the time, and saves pictures in $MINIMARC_SHOTS"]
fn the_shadows_on_the_desk() {
    for threads in [1, 3, cores()] {
        for fine in [false, true] {
            let mut times: Vec<_> = (0..9)
                .map(|_| {
                    let started = std::time::Instant::now();
                    std::hint::black_box(SCENE.bake_desk(&home(), fine, threads));
                    started.elapsed()
                })
                .collect();
            times.sort();
            println!("{threads} threads, fine {fine}: {:?}, {:?} to {:?}", times[4], times[0], times[8]);
        }
        let started = std::time::Instant::now();
        std::hint::black_box(SCENE.bake(home(), vec![Lamp::Desk; SCENE.bodies.len()], threads));
        println!("{threads} threads, the rest: {:?}", started.elapsed());
    }
    let Ok(dir) = std::env::var("MINIMARC_SHOTS") else { return };
    for (name, fine) in [("coarse", false), ("fine", true)] {
        let shade = SCENE.bake_desk(&home(), fine, cores());
        let (width, height) = DESK_SHADE;
        let image = image::GrayImage::from_raw(width as u32, height as u32, shade).unwrap();
        image.save(std::path::Path::new(&dir).join(format!("desk_{name}.png"))).unwrap();
    }
}

#[test]
fn a_ray_finds_the_lamp() {
    let hit = |at: Vec3| shapes().hit_lamp(Ray::new(Vec3::ZERO, at.normalize()));
    for at in [
        shapes().bulb.at,
        Vec3::new(-0.53, -0.43, -1.06),
        Vec3::new(-0.563, -0.196, -1.093),
        Vec3::new(-0.47, 0.022, -1.0),
    ] {
        let distance = hit(at).unwrap();
        assert!((distance - at.length()).abs() < 0.11, "{at} {distance}");
        assert!(shapes().hit_lamp(Ray::new(Vec3::ZERO, -at.normalize())).is_none());
    }
    // The monitor, and between the arms.
    assert!(hit(SCREEN_CENTER).is_none());
    assert!(hit(Vec3::new(-0.42, -0.15, -1.0)).is_none());
}

#[test]
fn the_packed_light_is_the_light() {
    let warm = Vec3::new(1.0, 0.7, 0.4);
    let transfer: Transfer = std::array::from_fn(|i| warm * i as f32 * 0.02);
    let ambient = Vec3::new(2.5, 1.0, 0.03);
    let light = packed(&transfer, ambient);
    let [r, g] = light[PATCH_COUNT + 4].to_ne_bytes();
    let [b, _] = light[PATCH_COUNT + 5].to_ne_bytes();
    let tint = Vec3::new(r as f32, g as f32, b as f32) / 255.0;
    for (t, packed) in transfer.iter().zip(light) {
        assert!((tint * packed as f32 / 65535.0).distance(*t) < 2e-3);
    }
    for (i, v) in ambient.to_array().into_iter().enumerate() {
        assert!((light[PATCH_COUNT + i] as f32 / 65535.0 * AMBIENT_MAX - v).abs() < 1e-3);
    }
}

#[test]
fn the_window_light_gets_to_the_fronts_in_the_bookcase() {
    let bulb = shapes().window_light().unwrap();
    let case = crate::shelf::bookcase(shapes()).unwrap();
    let front = Vec3::new(case.max.x - 0.01, 0.0, case.middle().z);
    let shelves = shapes().rests.iter().filter(|rest| rest.middle().x < case.max.x).map(|rest| rest.max.y);
    let shelves = shelves.filter(|y| *y > case.min.y + 0.2 && *y < bulb.y - 0.3);
    for shelf in shelves {
        assert!(shapes().from_window(bulb, front.with_y(shelf + 0.1), Vec3::X) > 0.05, "{shelf}");
        assert_eq!(shapes().from_window(bulb, front.with_y(shelf + 0.1), Vec3::NEG_X), 0.0);
        // A board is over what is deep in there.
        let deep = Vec3::new(case.min.x + 0.01, shelf + 0.32, front.z);
        assert_eq!(shapes().from_window(bulb, deep, Vec3::Y), 0.0, "{shelf}");
    }
}

#[test]
fn the_window_light_gets_to_the_computer_and_the_monitor() {
    for role in [Role::Keys, Role::Screen] {
        let light = &BAKED.bodies[body(role)];
        let lit = light.iter().filter(|light| light[PATCH_COUNT + 3] > 0).count();
        assert!(lit * 10 > light.len() * 9, "{role:?}: {lit} of {}", light.len());
    }
}
