//! The drawers and the nightstand.

use super::*;

/// Needs a GPU. A click on the front of a drawer slides it out, and one more where it then is, back in.
#[test]
#[ignore]
fn a_click_slides_a_drawer_out_and_in() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    let mut app = VrApp::new(Vec::new(), None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let click = |world: &mut World| {
        world.flight.select = true;
        run(world, 3);
        world.flight.select = false;
        run(world, 40);
    };
    let save = |world: &World, name: &str| {
        let image = shot.read(&world.device);
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            image.save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
        image
    };
    run(&mut world, 25);
    let place = world.vr.room.place.unwrap();
    let drawers = &world.vr.room.shapes.drawers;
    assert_eq!(drawers.len(), 6);
    world.vr.room.lights[1] = true;
    world.app.player.redraw();
    for (i, drawer) in drawers.iter().enumerate() {
        let front = drawer.hit.middle();
        let before = front + drawer.slide.normalize() * 0.8 + Vec3::Y * 0.5;
        world.flight.position = place.at(before);
        look_at(&mut world.flight, place.at(front));
        run(&mut world, 3);
        let shut = save(&world, &format!("drawer{i}_shut"));
        assert_eq!(icon(&mut world), Some(Icon::Open));
        click(&mut world);
        assert_eq!(world.vr.room.drawers[i], (1.0, true));
        let open = save(&world, &format!("drawer{i}_open"));
        assert!(open != shut);
        // Not where it was.
        click(&mut world);
        assert_eq!(world.vr.room.drawers[i], (1.0, true));
        look_at(&mut world.flight, place.at(front + drawer.slide));
        run(&mut world, 3);
        assert_eq!(icon(&mut world), Some(Icon::Close));
        click(&mut world);
        assert_eq!(world.vr.room.drawers[i], (0.0, false));
        look_at(&mut world.flight, place.at(front));
        run(&mut world, 3);
        assert!(save(&world, &format!("drawer{i}_shut_again")) == shut);
    }
}

/// Needs a GPU. Things go into an open drawer, out and in with it, are not there while it is shut, and
/// are still in it at the next start.
#[test]
#[ignore]
fn things_lie_in_the_drawers() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    world.vr.room.place_file = Some(dir.path().join("monitor.json"));
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let save = |world: &World, name: &str| {
        let image = shot.read(&world.device);
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            image.save(Path::new(&dir).join(format!("in_{name}.png"))).unwrap();
        }
        image
    };
    run(&mut world, 2);
    let mut floppies = Vec::new();
    for _ in 0..2 {
        let lines = ["Second"].map(String::from);
        let made = Made::new(made::Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
        world.vr.room.add(&world.device, &made).unwrap();
        floppies.push(last(&world));
        world.vr.room.reset(last(&world));
    }
    // The top one first.
    floppies.reverse();
    let place = world.vr.room.place.unwrap();
    let middle = |world: &World, thing: ThingId| {
        world.vr.room.pose(&place, thing).at(world.vr.room.things[thing].object.bounds().middle())
    };
    let step = |world: &mut World, aim: Pose, grip: bool, stick: Vec2, frames: u32| {
        for _ in 0..frames {
            let hand = Hand { aim: Some(aim), palm: Some(aim.position), tracked: true, grip, stick, ..Hand::default() };
            let actions = Actions { hands: [hand, Hand::default()], ..world.flight.actions(0.02) };
            let World { app, vr: VrSession { room, controls, input, .. }, .. } = &mut *world;
            app.controls(room, controls, input, &actions);
        }
    };
    let slide = |world: &mut World, drawer: usize, opens: bool| {
        world.vr.room.drawers[drawer].1 = opens;
        run(world, 40);
        assert_eq!(world.vr.room.drawers[drawer].0, opens as u32 as f32);
    };
    let drawers = &world.vr.room.shapes.drawers;
    let mouse = world.vr.room.index(Role::Mouse);
    let stick = world.vr.room.index(Role::Joystick);
    let keys = world.vr.room.index(Role::Keys);
    // In the drawer, in it as it is drawn, and not in the others on it.
    let lies_in = |world: &World, thing: ThingId, drawer: usize| {
        assert_eq!(world.vr.room.drawer_of(thing), Some(drawer));
        let space = world.vr.room.drawer_space(drawer).unwrap();
        let own = world.vr.room.rest(&place, thing).within(&place);
        let around = crate::shelf::around(&own, &world.vr.room.things[thing].object.bounds());
        assert!(around.min.cmpge(space.min - 2e-3).all(), "{around:?} {space:?}");
        assert!(around.max.cmple(space.max + 2e-3).all(), "{around:?} {space:?}");
    };
    // From over the drawer, to a point in it.
    let over = |drawer: usize| {
        let own = &drawers[drawer];
        let floor = (own.inside.middle() + own.slide).with_y(own.inside.min.y);
        let mut fly = Flight { position: place.at(floor + Vec3::new(0.0, 0.6, 0.0) + own.slide.normalize() * 0.15), ..Default::default() };
        look_at(&mut fly, place.at(floor));
        fly
    };
    let take = |world: &mut World, thing: ThingId| {
        let to = middle(world, thing);
        let mut fly = Flight { position: to + Vec3::new(0.0, 0.3, 0.1), ..Default::default() };
        look_at(&mut fly, to);
        step(world, fly.head(), false, Vec2::ZERO, 2);
        step(world, fly.head(), true, Vec2::ZERO, 20);
        assert_eq!(held(world), Some(thing), "{}", world.vr.room.things[thing].object.id);
    };
    // Aimed there with the stick, and let go.
    let aim_at = |world: &mut World, thing: ThingId, drawer: usize| {
        take(world, thing);
        let aim = over(drawer).head();
        if world.vr.room.uses_stick(thing) {
            // The next press aims it.
            step(world, aim, false, Vec2::ZERO, 2);
        } else {
            step(world, aim, true, Vec2::Y, 5);
        }
        step(world, aim, true, Vec2::ZERO, 20);
        step(world, aim, false, Vec2::ZERO, 30);
    };
    let put = |world: &mut World, thing: ThingId, drawer: usize| {
        aim_at(world, thing, drawer);
        assert!(held(world).is_none(), "{}", world.vr.room.things[thing].object.id);
        run(world, 5);
    };

    let shut = |world: &World, thing: ThingId| !world.vr.room.is_there(thing);
    // Shut, nothing goes in.
    let start = world.vr.room.rest(&place, mouse);
    put(&mut world, mouse, 0);
    assert!(world.vr.room.drawer_of(mouse).is_none() && world.vr.room.rest(&place, mouse).is_near(&start));

    slide(&mut world, 0, true);
    put(&mut world, mouse, 0);
    lies_in(&world, mouse, 0);
    put(&mut world, floppies[0], 0);
    lies_in(&world, floppies[0], 0);
    let print = |world: &World, thing: ThingId| world.vr.room.footprint(&place, thing);
    assert!(!print(&world, mouse).overlaps(&print(&world, floppies[0])));
    // The joystick is too high for this one, and stays in the hand.
    let lay = world.vr.room.rest(&place, stick);
    aim_at(&mut world, stick, 0);
    assert_eq!(held(&world), Some(stick));
    world.vr.controls.put_back(&mut world.vr.room);
    run(&mut world, 30);
    assert!(world.vr.room.rest(&place, stick).is_near(&lay));
    world.flight = over(0);
    run(&mut world, 3);
    let open = save(&world, "top_open");
    slide(&mut world, 0, false);
    assert!(shut(&world, mouse) && shut(&world, floppies[0]));
    let own = &drawers[0];
    let down = (own.inside.middle() + Vec3::Y, Vec3::NEG_Y);
    assert!(world.vr.room.hit(&place, mouse, 0.5, Ray::new(place.at(down.0), down.1)).is_none());
    assert!(save(&world, "top_shut") != open);
    slide(&mut world, 0, true);
    lies_in(&world, mouse, 0);
    assert!(!shut(&world, mouse));

    // Floppies stack, and are not thrown away as far down.
    take(&mut world, floppies[0]);
    world.vr.controls.put_back(&mut world.vr.room);
    run(&mut world, 30);
    lies_in(&world, floppies[0], 0);
    world.vr.room.reset(floppies[0]);
    slide(&mut world, 0, false);
    slide(&mut world, 2, true);
    let count = world.vr.room.things.len();
    for &floppy in &floppies {
        put(&mut world, floppy, 2);
        lies_in(&world, floppy, 2);
    }
    assert_eq!(world.vr.room.things.len(), count);
    let [a, b] = [0, 1].map(|i| world.vr.room.rest(&place, floppies[i]).position);
    assert!((b.y - a.y - 0.0016).abs() < 2e-4 && (b - a).with_y(0.0).length() < 1e-3, "{a} {b}");
    world.flight = over(2);
    run(&mut world, 3);
    save(&world, "floppies");
    // Out from under the other one, that falls.
    world.vr.room.take_up(&place, floppies[0]);
    world.vr.room.things[floppies[0]].carried = true;
    assert!((world.vr.room.rest(&place, floppies[1]).position.y - a.y).abs() < 2e-4);
    lies_in(&world, floppies[1], 2);
    world.vr.room.things[floppies[0]].carried = false;
    let home = world.vr.room.rest(&place, floppies[0]);
    world.vr.room.go_home(&place, floppies[0], home);
    lies_in(&world, floppies[0], 2);
    run(&mut world, 30);

    // With all three open, into the one under it.
    slide(&mut world, 0, true);
    slide(&mut world, 1, true);
    let ground = |world: &World, drawer: usize, up: f32| {
        let own = &drawers[drawer];
        let at = (own.inside.middle() + own.slide).with_y(own.inside.min.y + up);
        world.vr.room.ground(at).and_then(|own| own.drawer)
    };
    for drawer in 0..3 {
        assert_eq!(ground(&world, drawer, 0.05), Some(drawer));
    }
    assert_eq!(ground(&world, 0, 0.5), Some(0));
    slide(&mut world, 0, false);
    put(&mut world, stick, 1);
    lies_in(&world, stick, 1);
    slide(&mut world, 1, false);
    // The nightstand's, too low for the monitor and wide enough for the keyboard.
    slide(&mut world, 3, true);
    put(&mut world, keys, 3);
    lies_in(&world, keys, 3);
    world.flight = over(3);
    run(&mut world, 3);
    save(&world, "nightstand");
    let screen = world.vr.room.index(Role::Screen);
    let own = &drawers[3];
    let to = (own.inside.middle() + own.slide).with_y(own.inside.min.y + 0.05);
    let bounds = world.vr.room.things[screen].object.bounds();
    let from = place.put(&Pose { position: to - bounds.middle(), ..Pose::IDENTITY });
    assert!(world.vr.room.spot(&place, screen, &from).is_none());

    // At the next start they are in it, and it is shut.
    for drawer in 0..4 {
        slide(&mut world, drawer, false);
    }
    world.vr.room.save_places();
    let all = [mouse, stick, floppies[0], floppies[1], keys];
    let was = all.map(|thing| world.vr.room.things[thing].drawer.unwrap());
    world.vr.room.forget_places();
    assert!(all.iter().all(|&thing| world.vr.room.drawer_of(thing).is_none()));
    let head = world.vr.room.head.unwrap();
    world.vr.room.first_place(head);
    for (&thing, (drawer, at)) in all.iter().zip(was) {
        let (own, back) = world.vr.room.things[thing].drawer.expect("in a drawer");
        assert!(own == drawer && back.is_near(&at) && shut(&world, thing));
    }

    // The real room has no drawers: what one needs there comes out.
    settings.mixed_reality = true;
    crate::settings::set(settings);
    world.vr.room.mixed = true;
    world.vr.room.tidy();
    assert!(world.vr.room.is_there(keys) && world.vr.room.is_there(mouse));
    assert!(shut(&world, floppies[0]) && world.vr.room.drawer_of(floppies[0]) == Some(2));
}

#[test]
fn drawers_are_in_the_order_of_the_room() {
    let shapes = crate::room::shapes(Location::Room);
    let night = shapes.nightstand.unwrap();
    assert_eq!(shapes.drawers.len(), 6);
    for (i, own) in shapes.drawers.iter().enumerate() {
        let middle = own.inside.middle();
        let is_night = middle.x > night.min.x && middle.x < night.max.x && middle.z > night.min.z && middle.z < night.max.z;
        assert_eq!(is_night, i >= 3, "{i}");
        assert!(i % 3 == 0 || middle.y < shapes.drawers[i - 1].inside.middle().y);
        let dir = Place::Drawer(i).dir(Path::new(""));
        assert_eq!(dir, Path::new(if is_night { "NightStand" } else { "Desk" }).join(format!("Drawer{}", i % 3 + 1)));
    }
}

/// Needs a GPU. The files of what is put somewhere go to that place's directory, and what has its files
/// there is there at the next start, also when it was left elsewhere.
#[test]
#[ignore]
fn files_are_where_their_things_are() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local");
    crate::places::create(&local);
    let night = Place::NightStand;
    for (place, name) in [(Place::Desk, "a.adf"), (Place::Drawer(1), "b.d64"), (Place::Drawer(3), "b.adf"), (night, "c.adf")] {
        std::fs::write(place.dir(&local).join(name), "data").unwrap();
    }
    for (place, name) in [(Place::Desk, "x.pdf"), (Place::Drawer(4), "x.pdf"), (Place::Drawer(2), "y.pdf"), (night, "z.pdf")] {
        std::fs::write(place.dir(&local).join(name), crate::documents::tests::pdf(3, (420, 595), "")).unwrap();
    }
    std::fs::write(Place::Desk.dir(&local).join("a.toml"), "[release]\ntitle = \"A\"").unwrap();
    crate::paths::set_local_dir(local.clone());
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    world.vr.room.place_file = Some(dir.path().join("monitor.json"));
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let all = |world: &World| -> Vec<ThingId> {
        let things = &world.vr.room.things;
        things.ids().filter(|&i| things[i].media.is_some() || things[i].paper.is_some()).collect()
    };
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(30) && all(&world).len() < 8 {
        run(&mut world, 1);
    }
    assert_eq!(all(&world).len(), 8);
    let place = world.vr.room.place.unwrap();
    let lies = |world: &World, thing: ThingId| match world.vr.room.drawer_of(thing) {
        Some(drawer) => Place::Drawer(drawer),
        None => world.vr.room.place_at(&place, thing, &world.vr.room.rest(&place, thing)),
    };
    let check = |world: &World| {
        for thing in all(world) {
            let id = &world.vr.room.things[thing].object.id;
            assert_eq!(world.vr.room.file_place(thing), Some(lies(world, thing)), "{id}");
        }
    };
    check(&world);
    let ids: std::collections::BTreeSet<_> = all(&world).iter().map(|&i| &world.vr.room.things[i].object.id).collect();
    assert_eq!(ids.len(), 8);
    let of = |world: &World, title: &str| {
        let is_it = |i: &ThingId| world.vr.room.things[*i].media.as_ref().is_some_and(|disk| disk.file.game_info.title == title);
        all(world).into_iter().find(is_it).unwrap()
    };
    let floppy = of(&world, "A");
    let paper = all(&world).into_iter().find(|&i| {
        let is_it = |paper: &Paper| paper.path == Place::Desk.dir(&local).join("x.pdf");
        world.vr.room.things[i].paper.as_ref().is_some_and(is_it)
    });
    let paper = paper.unwrap();
    // Let go over it.
    let drop = |world: &mut World, thing: ThingId, to: Place| {
        let shapes = world.vr.room.shapes;
        let at = match to {
            Place::Desk => DOCUMENTS + Vec3::Y * 0.1,
            Place::NightStand => shapes.nightstand.unwrap().middle().with_y(shapes.nightstand.unwrap().max.y + 0.1),
            Place::Drawer(i) => {
                world.vr.room.drawers[i].1 = true;
                run(world, 40);
                let own = &shapes.drawers[i];
                (own.inside.middle() + own.slide).with_y(own.inside.min.y + 0.05)
            }
        };
        let home = world.vr.room.take_up(&place, thing);
        let position = at - world.vr.room.things[thing].object.bounds().middle();
        world.vr.room.things[thing].pose = Some(place.put(&Pose { position, ..Pose::IDENTITY }));
        world.vr.room.drop_from_hand(&place, thing, home);
        run(world, 40);
        let there = lies(world, thing);
        assert_eq!(world.vr.room.file_place(thing), Some(there));
        if let Place::Drawer(i) = to {
            world.vr.room.drawers[i].1 = false;
            run(world, 40);
        }
        there
    };
    let has = |to: Place, name: &str| to.dir(&local).join(name).exists();
    for to in [Place::Drawer(0), night, Place::Drawer(5), Place::Desk, Place::Drawer(0)] {
        // The first is in the middle, with room for the other one beside it.
        assert_eq!(drop(&mut world, paper, to), to);
        assert!(has(to, "x.pdf"));
        assert_eq!(drop(&mut world, floppy, to), to);
        assert!(has(to, "a.adf") && has(to, "a.toml"));
    }
    assert!(!has(Place::Desk, "a.adf") && !has(Place::Desk, "x.pdf"));
    check(&world);

    // A floppy leaves no room for it there.
    assert_eq!(drop(&mut world, paper, Place::Drawer(1)), Place::Desk);
    assert!(has(Place::Desk, "x.pdf"));
    check(&world);

    // Where they were left in the drawer, else anywhere in it.
    world.vr.room.save_places();
    let was = world.vr.room.things[floppy].drawer.unwrap().1;
    let head = world.vr.room.head.unwrap();
    world.vr.room.forget_places();
    world.vr.room.first_place(head);
    check(&world);
    assert!(world.vr.room.things[floppy].drawer.unwrap().1.is_near(&was));
    let files: Vec<_> = all(&world).iter().filter_map(|&i| world.vr.room.thing_file(&world.vr.room.things[i])).collect();
    files.iter().for_each(|file| std::fs::remove_file(file).unwrap());
    world.vr.room.forget_places();
    world.vr.room.first_place(head);
    check(&world);
    // Not where another place's file was left.
    let desk = world.vr.room.thing_file(&world.vr.room.things[floppy]).unwrap();
    std::fs::write(desk, written_place(Some(place.put(&Pose { position: Vec3::new(0.0, scene::DESK, -0.3), ..Pose::IDENTITY })))).unwrap();
    world.vr.room.first_place(head);
    check(&world);
}

/// Needs a GPU. The nightstand takes things as the desk does, lit by the wall lamp.
#[test]
#[ignore]
fn things_lie_on_the_nightstand() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(Vec::new(), None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let save = |world: &World, name: &str| {
        let image = shot.read(&world.device);
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            image.save(Path::new(&dir).join(format!("night_{name}.png"))).unwrap();
        }
        image
    };
    run(&mut world, 2);
    let mut floppies = Vec::new();
    for _ in 0..2 {
        let lines = ["Second"].map(String::from);
        let made = Made::new(made::Kind::Floppy525, [0; 3], LabelType::Blank, [200; 3], crate::FONT, &lines).unwrap();
        world.vr.room.add(&world.device, &made).unwrap();
        floppies.push(last(&world));
        world.vr.room.reset(last(&world));
    }
    let place = world.vr.room.place.unwrap();
    let top = world.vr.room.shapes.nightstand.unwrap();
    let mouse = world.vr.room.index(Role::Mouse);
    // Pointed at from over the bed's end, with what a hand has from the desk.
    let put = |world: &mut World, thing: ThingId, x: f32, z: f32| {
        let point = top.middle().with_y(top.max.y) + Vec3::new(x, 0.0, z);
        let from = place.at(point + Vec3::new(-0.2, 0.6, -0.5));
        let dir = (place.at(point) - from).normalize();
        let home = world.vr.room.take_up(&place, thing);
        let goal = world.vr.room.target(&place, thing, &home, 0.0, Ray::new(from, dir), None).unwrap();
        world.vr.room.put(&place, thing, goal, home);
        run(world, 40);
        let bounds = world.vr.room.things[thing].object.bounds();
        let at = world.vr.room.pose(&place, thing).within(&place);
        let middle = at.at(bounds.middle());
        assert!(middle.with_y(0.0).distance(point.with_y(0.0)) < 0.1, "{middle} {point}");
        crate::shelf::around(&at, &bounds).min.y - top.max.y
    };
    let near = |a: f32, b: f32| (a - b).abs() < 3e-4;
    assert!(near(put(&mut world, mouse, 0.2, -0.05), 0.0));
    assert!(near(put(&mut world, floppies[1], -0.1, 0.0), 0.0));
    assert!(near(put(&mut world, floppies[0], -0.09, 0.01), 0.0016));
    // It stays at the next start.
    let was = world.vr.room.rest(&place, mouse);
    world.vr.room.tidy();
    assert!(world.vr.room.rest(&place, mouse).is_near(&was));
    // The mouse slides on it, not off it.
    let to = world.vr.room.shapes.slide(place.find(was.position), Vec3::new(3.0, 0.0, 2.0), false);
    assert!((to.x - top.max.x).abs() < 1e-4 && near(to.y, top.max.y));

    world.flight.position = place.at(top.middle() + Vec3::new(-0.15, 0.55, -0.45));
    look_at(&mut world.flight, place.at(top.middle()));
    let bright = |image: &image::RgbaImage| image.pixels().map(|p| p[0] as u64).sum::<u64>();
    run(&mut world, 5);
    let off = save(&world, "off");
    world.vr.room.lights[1] = true;
    world.app.player.redraw();
    run(&mut world, 5);
    assert!(bright(&save(&world, "on")) > bright(&off));

    // The keyboard's light is baked.
    let keys = world.vr.room.index(Role::Keys);
    for thing in [mouse, floppies[0], floppies[1]] {
        world.vr.room.reset(thing);
    }
    assert!(near(put(&mut world, keys, 0.0, 0.0), 0.0));
    run(&mut world, 60);
    save(&world, "keys");
    world.vr.room.lamp = false;
    world.app.player.redraw();
    run(&mut world, 5);
    save(&world, "keys_alone");
}

/// Needs a GPU. The phone starts in the top drawer of the desk, and on the desk where there is none. It is used
/// only while it can be seen.
#[test]
#[ignore]
fn the_phone_starts_in_the_top_drawer() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.location = Location::Room;
    crate::settings::set(settings);
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(Vec::new(), None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("phone_{name}.png"))).unwrap();
        }
    };
    run(&mut world, 2);
    let place = world.vr.room.place.unwrap();
    let phone = world.vr.room.index(Role::Ui);
    let on_screen = |world: &World| {
        let panel = world.vr.room.panel(&place, Screen::Ui);
        let from = panel.center + panel.rotation * Vec3::Z * 0.3;
        let hit = world.vr.room.pick(&place, Ray::new(from, (panel.center - from).normalize()), true);
        matches!(hit, Some((Hit::Screen(Screen::Ui, _), _)))
    };
    assert_eq!(world.vr.room.drawer_of(phone), Some(0));
    assert!(!world.vr.room.is_there(phone) && !on_screen(&world));
    let look = |world: &mut World| {
        let at = world.vr.room.panel(&place, Screen::Ui).center;
        world.flight.position = at + Vec3::new(0.0, 0.4, 0.15);
        look_at(&mut world.flight, at);
    };
    world.vr.room.drawers[0].1 = true;
    run(&mut world, 40);
    look(&mut world);
    run(&mut world, 5);
    save(&world, "drawer");
    assert!(world.vr.room.is_there(phone) && on_screen(&world));

    // Taken and let go nowhere, it goes back there.
    let home = world.vr.room.take_up(&place, phone);
    world.vr.room.things[phone].pose = Some(Pose { position: Vec3::new(0.0, 0.0, 1.0), ..home });
    world.vr.room.drop_from_hand(&place, phone, home);
    run(&mut world, 40);
    assert_eq!(world.vr.room.drawer_of(phone), Some(0));
    world.vr.room.forget_places();
    world.vr.room.tidy();
    assert_eq!(world.vr.room.drawer_of(phone), Some(0));

    settings.location = Location::Tower;
    crate::settings::set(settings);
    run(&mut world, 5);
    look(&mut world);
    run(&mut world, 5);
    save(&world, "hall");
    assert!(world.vr.room.drawer_of(phone).is_none() && world.vr.room.is_there(phone) && on_screen(&world));
    settings.location = Location::Room;
    crate::settings::set(settings);
    run(&mut world, 5);
    assert_eq!(world.vr.room.drawer_of(phone), Some(0));
}

/// Needs a GPU. What is on the desk, in its drawers and in the bookcase is there in the rec room too, and what the
/// bedroom alone has a place for waits there.
#[test]
#[ignore]
fn the_rec_room_has_the_desk_and_the_bookcase_of_the_bedroom() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    (settings.mixed_reality, settings.location, settings.keyboard) = (false, Location::Room, Keyboard::C64);
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local");
    crate::places::create(&local);
    for (place, name) in [(Place::Desk, "a.adf"), (Place::Drawer(1), "b.adf"), (Place::NightStand, "c.adf"), (Place::Drawer(3), "d.adf")] {
        std::fs::write(place.dir(&local).join(name), "data").unwrap();
    }
    let pdf = || crate::documents::tests::pdf(30, (420, 595), "");
    for holder in ["BookCase/Zzap", "BookCase/Crash", "Shelf/Games"] {
        std::fs::create_dir_all(local.join(holder)).unwrap();
        std::fs::write(local.join(holder).join("container.toml"), "").unwrap();
    }
    std::fs::write(local.join("BookCase/Zzap/1.pdf"), pdf()).unwrap();
    std::fs::write(local.join("BookCase/book.pdf"), pdf()).unwrap();
    crate::paths::set_local_dir(local.clone());
    let mut app = VrApp::new(Vec::new(), None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    world.vr.room.place_file = Some(dir.path().join("monitor.json"));
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let mut go = |world: &mut World, location: Location| {
        settings.location = location;
        crate::settings::set(settings);
        run(world, 3);
        assert_eq!(world.vr.room.location, location);
    };
    let book = |world: &World| world.vr.room.things.find(|thing| thing.paper.is_some() && thing.shelf.is_some());
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(20) && book(&world).is_none() {
        run(&mut world, 1);
    }
    let book = book(&world).unwrap();
    let place = world.vr.room.place.unwrap();
    let floppies = ["a", "b", "c", "d"].map(|name| {
        let is_it = |thing: &Thing| thing.media.as_ref().is_some_and(|disk| disk.image.file_stem().unwrap() == name);
        world.vr.room.things.find(is_it).unwrap()
    });
    let rack = |world: &World, name: &str| {
        world.vr.room.things.find(|thing| thing.rack.as_ref().is_some_and(|rack| rack.dir.ends_with(name))).unwrap()
    };
    let (zzap, crash, games) = (rack(&world, "Zzap"), rack(&world, "Crash"), rack(&world, "Games"));
    // A holder on the desk, and one on the nightstand.
    let put = |world: &mut World, thing: ThingId, at: Vec3| {
        let home = world.vr.room.take_up(&place, thing);
        world.vr.room.things[thing].pose = Some(place.put(&Pose { position: at, ..Pose::IDENTITY }));
        world.vr.room.drop_from_hand(&place, thing, home);
        run(world, 40);
        assert!(!world.vr.room.on_shelf(thing));
    };
    let night = crate::room::shapes(Location::Room).nightstand.unwrap();
    put(&mut world, crash, night.middle().with_y(night.max.y + 0.05));
    let all = [floppies[0], floppies[1], floppies[2], floppies[3], zzap, crash, games, book];
    let places = |world: &World| all.map(|thing| world.vr.room.rest(&place, thing));
    let was = places(&world);
    let case = |location| crate::shelf::bookcase(crate::room::shapes(location)).unwrap();
    let by = case(Location::RecRoom).min - case(Location::Room).min;

    go(&mut world, Location::RecRoom);
    if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
        world.flight.position = Vec3::new(0.9, 0.1, 0.3);
        look_at(&mut world.flight, case(Location::RecRoom).middle());
        run(&mut world, 3);
        shot.read(&world.device).save(Path::new(&dir).join("rec_bookcase.png")).unwrap();
    }
    let now = places(&world);
    assert!(now[0].is_near(&was[0]) && now[1].is_near(&was[1]));
    for i in [4, 7] {
        assert!(now[i].position.distance(was[i].position + by) < 1e-4, "{i}");
        assert!(world.vr.room.is_there(all[i]), "{i}");
    }
    for i in [2, 3, 5, 6] {
        assert!(!world.vr.room.is_there(all[i]), "{i}");
    }

    // Moved here, kept for the next start, and there in the bedroom too.
    put(&mut world, zzap, Vec3::new(0.4, scene::DESK + 0.1, -0.7));
    put(&mut world, floppies[1], DOCUMENTS + Vec3::Y * 0.1);
    assert_eq!(world.vr.room.file_place(floppies[1]), Some(Place::Desk));
    world.vr.room.save_places();
    let moved = places(&world);
    let head = world.vr.room.head.unwrap();
    world.vr.room.forget_places();
    world.vr.room.first_place(head);
    for (i, (now, moved)) in places(&world).iter().zip(&moved).enumerate() {
        assert!(now.is_near(moved), "{i}");
    }
    go(&mut world, Location::Room);
    let back = places(&world);
    for i in [0, 1, 4] {
        assert!(back[i].is_near(&moved[i]), "{i}");
    }
    for i in [2, 3, 5, 6, 7] {
        assert!(back[i].is_near(&was[i]), "{i}");
    }
    assert!(all.iter().all(|&i| i == floppies[3] || world.vr.room.is_there(i)));

    // What is on a table of the rec room is on the desk in the bedroom.
    go(&mut world, Location::RecRoom);
    let table = world.vr.room.shapes.tables[0];
    put(&mut world, floppies[0], table.middle().with_y(table.max.y + 0.1));
    assert!(world.vr.room.rest(&place, floppies[0]).position.x > table.min.x);
    go(&mut world, Location::Room);
    let at = world.vr.room.rest(&place, floppies[0]);
    assert!(world.vr.room.shapes.top_under(at.position + Vec3::Y * 0.01).is_some(), "{}", at.position);
}
