//! The books and the magazines.

use super::*;

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it, and `MINIMARC_LOCAL` a Local folder
/// with other documents.
#[test]
#[ignore]
fn a_book_opens_in_the_hand_and_its_pages_turn() {
    read_document(0);
}

#[test]
#[ignore]
fn a_magazine_opens_in_the_hand_and_its_pages_turn() {
    read_document(1);
}

#[test]
#[ignore]
fn a_leaflet_opens_in_the_hand_and_its_pages_turn() {
    read_document(2);
}

#[test]
#[ignore]
fn a_folded_magazine_opens_in_the_hand_and_its_pages_turn() {
    read_document(3);
}

/// All of the document in the hand is in the view, and its middle is in the middle.
fn all_is_seen(world: &World, thing: ThingId) {
    let (head, pose) = (world.flight.head(), world.vr.room.pose(&world.vr.room.place.unwrap(), thing));
    let tan = Vec2::new(TAN_UP * SIZE.0 as f32 / SIZE.1 as f32, TAN_UP);
    let points = world.vr.room.things[thing].paper.as_ref().unwrap().shape.positions.iter();
    let points = points.map(|&at| {
        let at = head.find(pose.at(at));
        at.truncate() / -at.z / tan
    });
    let (min, max) = points.fold((Vec2::MAX, Vec2::MIN), |(min, max), at| (min.min(at), max.max(at)));
    assert!(min.min_element() > -1.0 && max.max_element() < 1.0, "{min} {max}");
    assert!((min + max).abs().max_element() < 0.1, "{min} {max}");
}

/// Take one of the documents, and turn its pages.
fn read_document(n: usize) {
    let dir = tempfile::tempdir().unwrap();
    let local = std::env::var_os("MINIMARC_LOCAL").map_or(dir.path().to_owned(), PathBuf::from);
    let documents = dir.path().join("Desk");
    std::fs::create_dir_all(&documents).unwrap();
    for (name, pages, size) in [("a.pdf", 300, (420, 595)), ("b.pdf", 40, (595, 842)), ("c.pdf", 3, (595, 842)), ("d.pdf", 48, (1176, 797))] {
        let pdf = crate::documents::tests::pdf(pages, size, "");
        std::fs::write(documents.join(name), pdf).unwrap();
    }
    std::fs::write(dir.path().join("layout.toml"), "[d]\npattern = \"d.pdf\"\nlayout = \"Datormagazin\"").unwrap();
    crate::paths::set_local_dir(local);
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    };
    let documents = |world: &World| -> Vec<ThingId> {
        world.vr.room.things.ids().filter(|&i| world.vr.room.things[i].paper.is_some()).collect()
    };
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(10) && documents(&world).len() < 4 {
        run(&mut world, 1);
    }
    let all = documents(&world);
    let Some(&thing) = all.get(n) else { return };
    let place = world.vr.room.place.unwrap();
    world.flight.position = Vec3::new(0.2, 0.1, 0.0);
    look_at(&mut world.flight, Vec3::new(0.35, scene::DESK, -0.5));
    run(&mut world, 3);
    save(&world, "documents");
    for side in 0..2 {
        world.vr.room.renderer.set_hand(&world.device, side, hands::Mesh::plain(side));
    }
    let at = |world: &World| {
        let paper = |thing: ThingId| world.vr.room.things[thing].paper.as_ref().unwrap();
        let held = held(world).filter(|&thing| !paper(thing).book.is_at_cover());
        held.and_then(|thing| paper(thing).book.page(Part::Front))
    };

    // Alone, for its pictures.
    let start = Vec3::new(0.35, scene::DESK, -0.4);
    for &other in &all {
        let away = if other == thing { Vec3::ZERO } else { Vec3::X * 3.0 };
        world.vr.room.things[other].pose = Some(Pose { position: start + away, ..Pose::IDENTITY });
    }
    // Where the desk lamp is mirrored in it.
    let under = Vec3::new(-0.2, scene::DESK, -0.55);
    world.vr.room.things[thing].pose = Some(Pose { position: under, ..Pose::IDENTITY });
    world.flight.position = under + Vec3::new(0.1, 0.47, 0.28);
    look_at(&mut world.flight, under);
    run(&mut world, 2);
    save(&world, &format!("document{n}_lamp"));
    world.vr.room.things[thing].pose = Some(Pose { position: start, ..Pose::IDENTITY });
    for (view, from) in [("above", Vec3::new(-0.05, 0.35, 0.2)), ("spine", Vec3::new(-0.25, 0.06, 0.1))] {
        world.flight.position = start + from;
        look_at(&mut world.flight, start);
        run(&mut world, 2);
        save(&world, &format!("document{n}_{view}"));
    }
    world.flight.position = start + Vec3::new(0.0, 0.35, 0.35);
    look_at(&mut world.flight, start);
    run(&mut world, 2);
    world.flight.grip = true;
    run(&mut world, 20);
    // It stays in the hand, with its cover up.
    world.flight.grip = false;
    run(&mut world, 20);
    assert_eq!(held(&world), Some(thing));
    assert_eq!(at(&world), None);
    world.flight.position = Vec3::new(0.0, 0.2, 0.3);
    (world.flight.yaw, world.flight.pitch) = (0.0, 0.0);
    run(&mut world, 10);
    save(&world, &format!("document{n}_cover"));
    all_is_seen(&world, thing);
    world.flight.select = true;
    run(&mut world, 1);
    world.flight.select = false;
    for i in 0..4 {
        run(&mut world, 8);
        save(&world, &format!("document{n}_opens{i}"));
    }
    let started = Instant::now();
    let is_open = |world: &World| !world.vr.room.things[thing].paper.as_ref().unwrap().moves();
    while !is_open(&world) && started.elapsed() < Duration::from_secs(20) {
        run(&mut world, 1);
    }
    run(&mut world, 60);
    save(&world, &format!("document{n}_open"));
    all_is_seen(&world, thing);
    let first = at(&world);
    assert_eq!(first, Some(2));

    // The trigger is the next one, once.
    world.flight.select = true;
    run(&mut world, 6);
    save(&world, &format!("document{n}_turns1"));
    run(&mut world, 6);
    save(&world, &format!("document{n}_turns2"));
    run(&mut world, 6);
    save(&world, &format!("document{n}_turns3"));
    run(&mut world, 30);
    world.flight.select = false;
    run(&mut world, 2);
    save(&world, &format!("document{n}_turned"));
    let pages = world.vr.room.things[thing].paper.as_ref().unwrap().book.wanted();
    if pages.contains(&4) {
        assert_eq!(at(&world), Some(4));
    }
    assert!(world.vr.room.renderer.keep_pages(thing, &pages).is_empty());
    let leaves = world.vr.room.things[thing].paper.as_ref().unwrap().book.last();
    if leaves > 1 {
        world.flight.stick.x = -NOTCH;
        run(&mut world, 40);
    }
    assert_eq!(at(&world), first);

    // The stick up looks for a page further on, faster than it turns them, and down for one before.
    let mut look_for = |way: f32, frames: u32, name: &str| {
        for _ in 0..frames {
            world.flight.stick.y = way * PERIOD.as_secs_f32();
            run(&mut world, 1);
        }
        assert_eq!(world.vr.room.renderer.notes.len(), 1);
        save(&world, &format!("document{n}_{name}"));
        run(&mut world, 1);
        let started = Instant::now();
        while !is_open(&world) && started.elapsed() < Duration::from_secs(20) {
            run(&mut world, 1);
        }
        run(&mut world, 10);
        assert!(world.vr.room.renderer.notes.is_empty());
        save(&world, &format!("document{n}_{name}_there"));
        world.vr.room.things[thing].paper.as_ref().unwrap().book.target()
    };
    let further = look_for(2.0, 40, "further");
    assert!(further > leaves / 4, "{further} of {leaves}");
    assert_eq!(look_for(-2.0, 150, "back"), 0);
    world.vr.room.things[thing].paper.as_mut().unwrap().book.jump(1);
    run(&mut world, 60);
    assert_eq!(at(&world), first);

    // Where one sits to read the wall lamp is what it is read by, and not the desk's.
    let (position, yaw) = (world.flight.position, world.flight.yaw);
    let sit = |world: &mut World| {
        let to = (!world.vr.room.seated).then_some(0);
        let seat = world.vr.room.change_seat(to);
        assert_eq!(world.vr.room.seat(), seat);
        world.vr.controls.seat = Some(seat);
        run(world, 3);
    };
    sit(&mut world);
    let mut bright = |lamp: bool, wall: bool, name: &str| {
        (world.vr.room.lamp, world.vr.room.lights[1]) = (lamp, wall);
        world.app.player.redraw();
        run(&mut world, 3);
        save(&world, &format!("document{n}_read_{name}"));
        let image = shot.read(&world.device);
        // The page.
        let part = image::imageops::crop_imm(&image, SIZE.0 * 55 / 100, SIZE.1 * 60 / 100, 80, 60).to_image();
        part.pixels().map(|p| p[1] as f32).sum::<f32>() / 4800.0
    };
    let (both, wall, desk) = (bright(true, true, "both"), bright(false, true, "wall"), bright(true, false, "desk"));
    assert!((both - wall).abs() < 3.0 && desk < both / 2.0, "{both} {wall} {desk}");
    (world.vr.room.lamp, world.vr.room.lights[1]) = (true, false);
    sit(&mut world);
    assert!(world.flight.position.distance(position) < 1e-3);
    (world.flight.position, world.flight.yaw) = (position, yaw);
    run(&mut world, 3);

    // The other hand points at a side and pulls its trigger, and then takes it.
    let two = |world: &mut World, target: Vec3, select: bool, grip: bool| {
        let first = world.flight.actions(0.02).hands[0];
        let mut other = Flight { position: Vec3::new(-0.1, 0.3, 0.3), ..Default::default() };
        look_at(&mut other, target);
        let hand = Hand { select, grip, ..other.actions(0.02).hands[0] };
        let actions = Actions { hands: [first, hand], seconds: 0.02, ..Default::default() };
        let World { app, vr: VrSession { room, controls, input, .. }, .. } = world;
        app.controls(room, controls, input, &actions);
    };
    let side = |world: &World, x: f32| world.vr.room.pose(&place, thing).at(Vec3::new(x, 0.03, 0.0));
    for (x, page) in [(0.07, 4), (-0.07, 2)] {
        for select in [false, true, false] {
            let target = side(&world, x);
            two(&mut world, target, select, false);
        }
        for _ in 0..60 {
            let target = side(&world, x);
            two(&mut world, target, false, false);
        }
        if pages.contains(&4) {
            assert_eq!(at(&world), Some(page));
        }
    }
    for grip in [false, true] {
        let target = side(&world, 0.07);
        two(&mut world, target, false, grip);
    }
    assert!(world.vr.controls.carried[0].is_none());
    assert_eq!(world.vr.controls.carried[1].as_ref().map(|carried| carried.thing), Some(thing));
    assert!(world.vr.room.has_open_book(thing));
    world.flight.grip = false;
    run(&mut world, 1);
    world.flight.position = start + Vec3::new(-0.1, 0.4, 0.35);
    look_at(&mut world.flight, start);
    // That controller is idle, and the book stays open where it was.
    let there = world.vr.room.rest(&place, thing);
    run(&mut world, 30);
    assert!(world.vr.room.has_open_book(thing) && world.vr.controls.carried[1].is_some());
    let now = world.vr.room.pose(&place, thing);
    assert!(now.is_near(&there), "{now:?} {there:?}");

    // Let go it is a box where it was taken.
    for grip in [false, true, false] {
        let target = side(&world, 0.07);
        two(&mut world, target, false, grip);
    }
    assert!(!world.vr.controls.is_carrying());
    // It shuts and folds before it falls.
    let started = Instant::now();
    while world.vr.room.things[thing].fall.is_some() && started.elapsed() < Duration::from_secs(20) {
        run(&mut world, 1);
    }
    assert!(world.vr.room.things[thing].paper.as_ref().unwrap().book.is_closed());
    let left = world.vr.room.pose(&place, thing);
    assert!((left.rotation * Vec3::Y).y > 0.999);
    assert!((left.position.y - scene::DESK).abs() < 1e-3);
    save(&world, &format!("document{n}_closed"));

    // To the last page.
    world.flight.position = start + Vec3::new(0.0, 0.35, 0.35);
    world.vr.room.things[thing].pose = Some(Pose { position: start, ..Pose::IDENTITY });
    look_at(&mut world.flight, start);
    run(&mut world, 2);
    world.flight.grip = true;
    run(&mut world, 30);
    world.flight.grip = false;
    assert_eq!(held(&world), Some(thing));
    for _ in 0..leaves + 1 {
        world.vr.room.things[thing].paper.as_mut().unwrap().book.turn(true);
    }
    world.flight.position = Vec3::new(0.0, 0.2, 0.3);
    (world.flight.yaw, world.flight.pitch) = (0.0, 0.0);
    while world.vr.room.things[thing].paper.as_ref().unwrap().moves() {
        run(&mut world, 1);
    }
    let count = world.vr.room.things[thing].paper.as_ref().unwrap().book.pages();
    assert_eq!(at(&world), Some(2 * leaves).filter(|page| *page < count));
    save(&world, &format!("document{n}_last"));
    for _ in 0..leaves + 1 {
        world.vr.room.things[thing].paper.as_mut().unwrap().book.turn(false);
    }
    while world.vr.room.things[thing].paper.as_ref().unwrap().moves() {
        run(&mut world, 1);
    }
    assert_eq!(at(&world), None);
    save(&world, &format!("document{n}_first"));
    drop_it(&mut world, &shot);
    assert_eq!(held(&world), None);
    while world.vr.room.things[thing].fall.is_some() {
        run(&mut world, 1);
    }

    // At the next start it is where it was left.
    world.vr.room.place_file = Some(dir.path().join("monitor.json"));
    world.vr.room.save_places();
    let left = world.vr.room.pose(&place, thing);
    let again = documents::load(&world.vr.room.local, documents::files(&Place::Desk.dir(&world.vr.room.local)), false, book::thickness).into_iter().nth(n).unwrap();
    let World { vr: VrSession { room, .. }, device, .. } = &mut world;
    room.things[thing].pose = Some(Pose { position: Vec3::X * 3.0, ..Pose::IDENTITY });
    room.add_document(device, again).unwrap();
    assert!(room.pose(&place, room.things.ids().next_back().unwrap()).is_near(&left));
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it, and `MINIMARC_LOCAL` a Local folder
/// with other books: a copy, as its files are moved.
#[test]
#[ignore]
fn a_magazine_goes_from_its_holder_to_the_desk_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let local = std::env::var_os("MINIMARC_LOCAL").map_or(dir.path().to_owned(), PathBuf::from);
    let books = dir.path().join("BookCase");
    // The first is too full.
    for (name, count, pages) in [("Alpha", 4, 600), ("Beta", 13, 116), ("Gamma", 0, 0)] {
        std::fs::create_dir_all(books.join(name)).unwrap();
        for i in 0..count {
            let pdf = crate::documents::tests::pdf(pages, (595, 842), "");
            std::fs::write(books.join(name).join(format!("{i:02}.pdf")), pdf).unwrap();
        }
    }
    let layout = "label = \"The First\"\ncolor = \"#d03020\"";
    std::fs::write(books.join("Alpha/container.toml"), layout).unwrap();
    std::fs::write(books.join("loose.pdf"), crate::documents::tests::pdf(300, (420, 595), "")).unwrap();
    crate::paths::set_local_dir(local);
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("holder_{name}.png"))).unwrap();
        }
    };
    for side in 0..2 {
        world.vr.room.renderer.set_hand(&world.device, side, hands::Mesh::plain(side));
    }
    let wait = |world: &mut World, done: &dyn Fn(&World) -> bool| {
        let started = Instant::now();
        while !done(world) && started.elapsed() < Duration::from_secs(60) {
            run(world, 1);
        }
        assert!(done(world));
    };
    let grip = |world: &mut World| {
        run(world, 1);
        world.flight.grip = true;
        run(world, 2);
        world.flight.grip = false;
        run(world, 30);
    };
    // Held, the grip aims, and lets go there.
    let aim = |world: &mut World, name: &str| {
        world.flight.grip = true;
        run(world, 40);
        save(world, name);
        world.flight.grip = false;
        run(world, 40);
        assert!(held(world).is_none(), "{name}");
    };
    let is_there = |world: &World, thing: ThingId| world.vr.room.is_there(thing);
    let has_loose = |world: &World| world.vr.room.things.values().iter().any(|thing| thing.paper.is_some() && thing.shelf.is_some());
    wait(&mut world, &has_loose);
    let holders: Vec<_> = world.vr.room.things.ids().filter(|&i| world.vr.room.things[i].rack.is_some()).collect();
    assert!(holders.len() >= 3);
    let holder = holders[0];
    let files = world.vr.room.waiting(holder);
    let place = world.vr.room.place.unwrap();
    let middle = |world: &World, thing: ThingId| {
        world.vr.room.pose(&place, thing).at(world.vr.room.things[thing].object.bounds().middle())
    };
    let home = world.vr.room.pose(&place, holder);
    assert!(world.vr.room.on_shelf(holder) && is_there(&world, holder));
    world.flight.position = Vec3::new(-0.9, 0.292, -0.5);
    look_at(&mut world.flight, Vec3::new(-2.0, 0.192, -0.7));
    run(&mut world, 3);
    save(&world, "bookcase");
    // Also with a white screen, which is far off.
    let poses: Vec<_> = world.vr.room.things.ids().map(|i| world.vr.room.pose(&place, i)).collect();
    let head = world.flight.head();
    let side = TAN_UP * SIZE.0 as f32 / SIZE.1 as f32;
    let view = render::View { position: head.position, rotation: head.rotation, tan: [-side, side, TAN_UP, -TAN_UP] };
    let renderer = &mut world.vr.room.renderer;
    renderer.set_light(&[Vec3::ONE; 12], 1.0);
    renderer.draw(&world.device, std::slice::from_ref(&view), &place, &poses, false, true).unwrap();
    let white = read(renderer.targets().next().unwrap().image.texture(), &world.device);
    if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
        white.save(Path::new(&dir).join("holder_white.png")).unwrap();
    }
    // The front of the first, under its label, is as red as on the desk.
    if std::env::var_os("MINIMARC_LOCAL").is_none() {
        for image in [shot.read(&world.device), white] {
            let [r, g, b, _] = image.get_pixel(365, 371).0.map(u32::from);
            assert!(r > 2 * g && r > 2 * b, "{r} {g} {b}");
        }
    }
    world.flight.position = middle(&world, holder) + Vec3::new(0.45, 0.1, 0.0);
    let to = middle(&world, holder);
    look_at(&mut world.flight, to);
    run(&mut world, 3);
    save(&world, "shelf");
    grip(&mut world);
    assert_eq!(held(&world), Some(holder));
    save(&world, "hand");
    wait(&mut world, &|world| world.vr.room.waiting(holder) == 0);
    let inside = |world: &World| -> Vec<ThingId> {
        let mut all: Vec<_> = world.vr.room.things.ids().filter(|&i| world.vr.room.holder_of(i) == Some(holder)).collect();
        all.sort_by_cached_key(|&i| documents::by_number(&world.vr.room.things[i].paper.as_ref().unwrap().path.to_string_lossy()));
        all
    };
    assert_eq!(inside(&world).len(), files);
    // As they are drawn, each ends where the next begins, and all are between the holder's sides.
    let fits = |world: &World| {
        let owner = world.vr.room.pose(&place, holder);
        let sides: Vec<_> = inside(world)
            .into_iter()
            .map(|i| {
                let pose = world.vr.room.pose(&place, i);
                let shape = &world.vr.room.things[i].paper.as_ref().unwrap().shape;
                let across = shape.positions.iter().map(|&at| owner.find(pose.at(at)).x);
                across.fold((f32::MAX, f32::MIN), |(min, max), x| (min.min(x), max.max(x)))
            })
            .collect();
        assert!(sides.iter().all(|side| side.0 > -0.0365 && side.1 < 0.0365), "{sides:?}");
        assert!(sides.windows(2).all(|two| two[1].1 <= two[0].0 + 2e-4), "{sides:?}");
    };
    run(&mut world, 40);
    fits(&world);
    world.flight.position = Vec3::new(0.0, 0.1, 0.0);
    look_at(&mut world.flight, Vec3::new(0.1, 0.0, -0.6));
    run(&mut world, 30);
    save(&world, "hand_open");
    // The other hand takes a magazine by pointing at it, and the holder by its label.
    let first = inside(&world)[0];
    for (at, takes) in [
        (world.vr.room.pose(&place, first).at(Vec3::new(0.0, 0.002, -0.14)), false),
        (world.vr.room.pose(&place, holder).at(Vec3::new(0.0, 0.2, 0.12)), true),
    ] {
        let out = world.vr.room.pose(&place, holder).rotation * Vec3::new(0.2, 0.0, 0.4);
        let from = at + if takes { out } else { Vec3::Y * 0.3 };
        let dir = (at - from).normalize();
        let aim = Pose { position: from, rotation: Quat::from_rotation_arc(Vec3::NEG_Z, dir), scale: 1.0 };
        let hand = Hand { aim: Some(aim), ..Default::default() };
        assert_eq!(world.vr.room.takes(&place, holder, &hand), takes);
    }

    // Onto the desk.
    world.flight.position = Vec3::new(-0.2, 0.3, 0.0);
    look_at(&mut world.flight, Vec3::new(-0.4, scene::DESK, -0.65));
    aim(&mut world, "aimed");
    let at = world.vr.room.pose(&place, holder);
    assert!((at.position.y - scene::DESK).abs() < 1e-3, "{at:?}");
    // The low end to the right.
    assert!((at.rotation * Vec3::NEG_Z).distance(Vec3::X) < 1e-3, "{at:?}");
    world.flight.position = at.position + Vec3::new(0.1, 0.4, 0.55);
    look_at(&mut world.flight, at.position + Vec3::Y * 0.2);
    run(&mut world, 3);
    save(&world, "desk");

    // The stick goes through it, and what it gets to comes up until the hand points elsewhere.
    let all = inside(&world);
    let height = |world: &World, i: usize| {
        let low = shelf::around(&world.vr.room.pose(&place, all[i]), &world.vr.room.things[all[i]].object.bounds()).min.y;
        low - scene::DESK
    };
    let page = {
        let bounds = world.vr.room.things[all[1]].object.bounds();
        bounds.max.z - bounds.min.z
    };
    assert!(all.len() > 2 && height(&world, 1) < 0.01);
    let browse = |world: &mut World| {
        for _ in 0..200 {
            if world.vr.room.shown_in_box(holder) == Some(all[1]) && world.vr.room.renderer.pointed == Some(all[1]) {
                break;
            }
            world.flight.stick = Vec2::Y * PERIOD.as_secs_f32();
            run(world, 1);
        }
        world.flight.stick = Vec2::ZERO;
        run(world, 40);
        assert_eq!(world.vr.room.renderer.pointed, Some(all[1]));
    };
    browse(&mut world);
    save(&world, "browsed");
    assert!((height(&world, 1) - page / 2.0).abs() < 0.01, "{}", height(&world, 1));
    assert!(height(&world, 0) < 0.01 && height(&world, 2) < 0.01);
    // A notch of the wheel is one of them, also from another part of the holder.
    let yaw = world.flight.yaw;
    let pitch = world.flight.pitch;
    let shown = |world: &World| all.iter().position(|&i| world.vr.room.shown_in_box(holder) == Some(i)).unwrap();
    let around = world.vr.room.things[holder].object.bounds();
    let corner = around.min + (around.max - around.min) * Vec3::new(0.5, 0.1, 0.9);
    let corner = world.vr.room.pose(&place, holder).at(corner);
    let was = world.flight.head().rotation * Vec3::NEG_Z;
    look_at(&mut world.flight, corner);
    assert!((world.flight.head().rotation * Vec3::NEG_Z).angle_between(was) > 2.0 * CYCLE_TURN);
    run(&mut world, 5);
    assert_eq!(world.vr.room.renderer.pointed, Some(all[1]));
    for (by, to) in [(1.0, 2), (-1.0, 1), (-0.5, 1), (-0.5, 0), (1.0, 1)] {
        world.flight.turn_wheel(by);
        run(&mut world, 5);
        assert_eq!(shown(&world), to);
        assert_eq!(world.vr.room.renderer.pointed, Some(all[to]));
    }
    world.flight.pitch = pitch;
    world.flight.yaw = yaw + 1.0;
    run(&mut world, 40);
    assert!(height(&world, 1) < 0.01);
    world.flight.yaw = yaw;
    browse(&mut world);
    grip(&mut world);
    assert_eq!(held(&world), Some(all[1]));
    assert!((0..all.len()).all(|i| i == 1 || height(&world, i) < 0.01));
    let was = world.flight.position;
    world.flight.position = Vec3::new(0.0, 0.3, 1.2);
    run(&mut world, 5);
    drop_it(&mut world, &shot);
    run(&mut world, 60);
    assert_eq!(inside(&world), all);
    assert!(height(&world, 1) < 0.01);
    // The trigger brings up what it points at, while it is held.
    world.flight.position = was;
    let to = world.vr.room.pose(&place, all[2]).at(Vec3::new(0.0, 0.0, -page / 2.0 + 0.002));
    look_at(&mut world.flight, to);
    run(&mut world, 2);
    let pointed = world.vr.room.renderer.pointed.unwrap();
    let i = all.iter().position(|&i| i == pointed).unwrap();
    world.flight.select = true;
    run(&mut world, 40);
    assert_eq!(world.vr.room.shown_in_box(holder), Some(pointed));
    assert!((height(&world, i) - page / 2.0).abs() < 0.01);
    world.flight.select = false;
    run(&mut world, 40);
    assert!(height(&world, i) < 0.01);

    // The magazine furthest back is the last one.
    let last = *inside(&world).last().unwrap();
    let path = |world: &World| world.vr.room.things[last].paper.as_ref().unwrap().path.clone();
    let (was, bytes) = (path(&world), std::fs::read(path(&world)).unwrap());
    let point = |world: &mut World| {
        let bounds = world.vr.room.things[last].object.bounds();
        let to = world.vr.room.pose(&place, last).at(Vec3::new(0.0, 0.0, -bounds.max.z + 0.02));
        world.flight.position = to + at.rotation * Vec3::new(-0.35, 0.2, -0.05);
        look_at(&mut world.flight, to);
    };
    point(&mut world);
    run(&mut world, 2);
    assert_eq!(world.vr.room.renderer.pointed, Some(last));
    save(&world, "pointed");
    grip(&mut world);
    assert_eq!(held(&world), Some(last));
    assert_eq!(inside(&world).len(), files - 1);
    // It is as thick as it is again.
    let thickness = |world: &World| {
        let ys = world.vr.room.things[last].paper.as_ref().unwrap().shape.positions.iter().map(|at| at.y);
        ys.fold((f32::MAX, f32::MIN), |(min, max), y| (min.min(y), max.max(y)))
    };
    let own = world.vr.room.things[last].object.bounds();
    let (low, high) = thickness(&world);
    assert!((high - low - (own.max.y - own.min.y)).abs() < 1e-3, "{low} {high} {own:?}");
    assert_eq!(path(&world), was);
    world.flight.position = Vec3::new(0.0, 0.2, 0.3);
    (world.flight.yaw, world.flight.pitch) = (0.0, 0.0);
    wait(&mut world, &|world| world.vr.room.things[last].paper.as_ref().unwrap().small == [false; 2]);
    run(&mut world, 5);
    save(&world, "magazine");

    // Let go in the air, it goes back, and its file has not moved.
    world.flight.position = Vec3::new(0.0, 0.3, 1.2);
    run(&mut world, 5);
    drop_it(&mut world, &shot);
    run(&mut world, 40);
    assert_eq!(inside(&world).len(), files);
    assert_eq!(path(&world), was);

    point(&mut world);
    grip(&mut world);
    assert_eq!(held(&world), Some(last));
    world.flight.position = Vec3::new(0.1, 0.2, 0.0);
    look_at(&mut world.flight, Vec3::new(0.25, scene::DESK, -0.52));
    aim(&mut world, "to_desk");
    let name = was.file_name().unwrap();
    let desk = Place::Desk.dir(&world.vr.room.local);
    assert_eq!(path(&world), desk.join(name));
    assert_eq!(std::fs::read(path(&world)).unwrap(), bytes);
    assert!(!was.exists());

    // Back by pointing at the holder.
    let take = |world: &mut World| {
        let to = middle(world, last);
        world.flight.position = to + Vec3::new(0.0, 0.4, 0.2);
        look_at(&mut world.flight, to);
        grip(world);
        assert_eq!(held(world), Some(last));
    };
    take(&mut world);
    world.flight.position = at.position + Vec3::new(0.1, 0.5, 0.5);
    look_at(&mut world.flight, at.position + Vec3::Y * 0.2);
    aim(&mut world, "to_holder");
    assert_eq!(path(&world), was);
    assert!(was.exists() && !desk.join(name).exists());
    assert_eq!(inside(&world).last(), Some(&last));
    fits(&world);
    save(&world, "back");

    // Beside it, by letting go over it. It shuts before it goes in.
    point(&mut world);
    grip(&mut world);
    let over = world.vr.room.pose(&place, holder).at(Vec3::new(0.0, 0.33, -0.02));
    bring(&mut world, &shot, last, over);
    world.vr.room.things[last].paper.as_mut().unwrap().book.turn(true);
    wait(&mut world, &|world| !world.vr.room.things[last].paper.as_ref().unwrap().moves());
    save(&world, "over");
    let above = world.vr.room.pose(&place, last);
    drop_it(&mut world, &shot);
    assert!(held(&world).is_none());
    let mut closing = 0;
    while !world.vr.room.things[last].paper.as_ref().unwrap().book.is_closed() {
        assert!(world.vr.room.pose(&place, last).is_near(&above));
        run(&mut world, 1);
        closing += 1;
    }
    assert!(closing > 2);
    run(&mut world, 40);
    assert!(world.vr.room.things[last].fall.is_none());
    fits(&world);
    assert_eq!(inside(&world).len(), files);

    // The holder goes back to its place.
    world.flight.position = at.at(Vec3::new(0.05, 0.35, 0.5));
    look_at(&mut world.flight, at.at(Vec3::new(0.0, 0.2, 0.12)));
    grip(&mut world);
    assert_eq!(held(&world), Some(holder));
    world.flight.position = Vec3::new(-0.9, 0.25, -0.5);
    look_at(&mut world.flight, Vec3::new(-2.0, 0.15, -0.8));
    aim(&mut world, "to_shelf");
    assert!(world.vr.room.on_shelf(holder) && world.vr.room.pose(&place, holder).is_near(&home));
    assert!(inside(&world).iter().all(|&i| !is_there(&world, i)));
    save(&world, "shelved");

    // A loose book goes to the desk and back too.
    let book = world.vr.room.things.ids().find(|&i| world.vr.room.things[i].paper.is_some() && world.vr.room.on_shelf(i));
    let book = book.unwrap();
    let file = |world: &World| world.vr.room.things[book].paper.as_ref().unwrap().path.clone();
    let was = file(&world);
    let to = middle(&world, book);
    world.flight.position = to + Vec3::new(0.45, 0.1, 0.0);
    look_at(&mut world.flight, to);
    run(&mut world, 2);
    save(&world, "book");
    grip(&mut world);
    assert_eq!(held(&world), Some(book));
    world.flight.position = Vec3::new(0.1, 0.2, 0.0);
    look_at(&mut world.flight, Vec3::new(0.25, scene::DESK, -0.52));
    aim(&mut world, "book_to_desk");
    assert_eq!(file(&world).parent(), Some(desk.as_path()));
    let to = middle(&world, book);
    world.flight.position = to + Vec3::new(0.0, 0.4, 0.2);
    look_at(&mut world.flight, to);
    grip(&mut world);
    world.flight.position = Vec3::new(-0.9, 0.0, -0.5);
    look_at(&mut world.flight, Vec3::new(-2.0, -0.6, -0.7));
    aim(&mut world, "book_to_shelf");
    assert_eq!(file(&world), was);
    assert!(world.vr.room.on_shelf(book));
}
