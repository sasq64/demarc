//! Boxes of games: opening them, and what is in them.

use super::*;
use crate::documents::tests::pdf;
use crate::prop::tests::glb;

/// A front with a frame and a diagonal, to see which way it is.
fn front() -> Vec<u8> {
    let image = image::RgbaImage::from_fn(360, 460, |x, y| {
        let is_frame = x < 20 || y < 20 || x >= 340 || y >= 440;
        image::Rgba(match (is_frame, y < 150, (x + 40).abs_diff(y) < 15) {
            (true, ..) => [30, 60, 160, 255],
            (_, _, true) => [250, 220, 40, 255],
            (_, true, _) => [200, 30, 30, 255],
            _ => [40, 130, 70, 255],
        })
    });
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// Every file under `dir`, with what is in it.
fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()).collect();
    all.sort();
    all.into_iter().map(|path| (path.clone(), std::fs::read(&path).unwrap())).collect()
}

/// From the shelf to the desk, open, its things out and back, shut. Each type has its own process.
fn goes_to_the_desk_and_back(kind: &str) {
    let dir = tempfile::tempdir().unwrap();
    let own = dir.path().join("BookCase/Game");
    std::fs::create_dir_all(&own).unwrap();
    let toml = format!(
        "type = \"{kind}\"\nsize = [180, 230, 35]\ncolor = \"#c8b090\"\n\
        [front]\nimage = \"front.png\"\n[left]\ntext = \"THE GAME\"\nbg_color = \"#1e3ca0\"\n\
        [back]\npdf = \"manual.pdf\"\npage = 1"
    );
    std::fs::write(own.join("container.toml"), toml).unwrap();
    std::fs::write(own.join("front.png"), front()).unwrap();
    std::fs::write(own.join("manual.pdf"), pdf(8, (400, 560), "")).unwrap();
    std::fs::write(own.join("game.d64"), vec![0; 174_848]).unwrap();
    std::fs::write(own.join("coin.glb"), glb(0.05, [0.0; 3], None)).unwrap();
    let was = files(&own);
    crate::paths::set_local_dir(dir.path().to_owned());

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
            shot.read(&world.device).save(Path::new(&dir).join(format!("box_{kind}_{name}.png"))).unwrap();
        }
    };
    let wait = |world: &mut World, done: &dyn Fn(&World) -> bool| {
        let started = Instant::now();
        while !done(world) && started.elapsed() < Duration::from_secs(30) {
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
    let click = |world: &mut World| {
        run(world, 1);
        world.flight.select = true;
        run(world, 2);
        world.flight.select = false;
        run(world, 1);
    };
    let aim = |world: &mut World| {
        world.flight.grip = true;
        run(world, 40);
        world.flight.grip = false;
        run(world, 40);
        assert!(held(world).is_none());
    };
    for side in 0..2 {
        world.vr.room.renderer.set_hand(&world.device, side, hands::Mesh::plain(side));
    }
    let find = |world: &World| world.vr.room.things.ids().find(|&i| world.vr.room.packed(i).is_some());
    wait(&mut world, &|world| find(world).is_some());
    let game = find(&world).unwrap();
    let place = world.vr.room.place.unwrap();
    let middle = |world: &World, thing: ThingId| {
        world.vr.room.pose(&place, thing).at(world.vr.room.things[thing].object.bounds().middle())
    };
    let home = world.vr.room.pose(&place, game);
    assert!(world.vr.room.on_shelf(game));
    // It stands, its spine to the room.
    let around = shelf::around(&home, &world.vr.room.things[game].object.bounds());
    let size = around.max - around.min;
    assert!((size - Vec3::new(0.18, 0.23, 0.035)).abs().max_element() < 1e-3, "{size}");

    let to = middle(&world, game);
    world.flight.position = to + Vec3::new(0.45, 0.1, 0.0);
    look_at(&mut world.flight, to);
    run(&mut world, 3);
    save(&world, "shelf");
    grip(&mut world);
    assert_eq!(held(&world), Some(game));
    save(&world, "hand");
    world.flight.position = Vec3::new(-0.2, 0.3, 0.0);
    look_at(&mut world.flight, Vec3::new(-0.35, scene::DESK, -0.6));
    aim(&mut world);
    let at = world.vr.room.pose(&place, game);
    assert!((at.position.y - scene::DESK).abs() < 1e-3, "{at:?}");

    let contents = |world: &World| -> Vec<ThingId> {
        world.vr.room.things.ids().filter(|&i| world.vr.room.things[i].home == Some(game)).collect()
    };
    wait(&mut world, &|world| contents(world).len() == 3 && world.vr.room.waiting(game) == 0);
    let all = contents(&world);
    assert!(all.iter().all(|&i| !world.vr.room.is_there(i)));
    let see = |world: &mut World| {
        world.flight.position = at.position + Vec3::new(0.0, 0.5, 0.45);
        look_at(&mut world.flight, at.position + Vec3::Y * 0.1);
    };
    see(&mut world);
    run(&mut world, 3);
    save(&world, "shut");
    let to = middle(&world, game);
    look_at(&mut world.flight, to);
    click(&mut world);
    for step in 1..4 {
        run(&mut world, 15);
        save(&world, &format!("opening{step}"));
    }
    wait(&mut world, &|world| world.vr.room.is_unpacked(game));
    run(&mut world, 5);
    see(&mut world);
    run(&mut world, 2);
    save(&world, "open");
    assert!(all.iter().all(|&i| world.vr.room.is_there(i)));

    // Each can be taken by pointing at a part of it that is seen.
    let point = |world: &mut World, thing: ThingId| {
        let bounds = world.vr.room.things[thing].object.bounds();
        let pose = world.vr.room.pose(&place, thing);
        let from = at.position + Vec3::new(0.0, 0.5, 0.45);
        world.flight.position = from;
        let spots = (0..441).map(|i| Vec3::new((i % 21) as f32, 10.0, (i / 21) as f32) / 20.0);
        let spots = spots.chain((0..441).map(|i| Vec3::new((i % 21) as f32, (i / 21) as f32, 10.0) / 20.0));
        for spot in spots {
            let to = pose.at(bounds.min + (bounds.max - bounds.min) * spot);
            let eye = world.flight.head().position;
            let ray = Ray { from: eye, dir: (to - eye).normalize() };
            if world.vr.room.nearest(&place, None, 0.0, ray).is_some_and(|(i, _)| i == thing) {
                look_at(&mut world.flight, to);
                return true;
            }
        }
        false
    };
    for &thing in &all {
        let name = world.vr.room.things[thing].object.id.clone();
        assert!(point(&mut world, thing), "{name} is hidden");
        grip(&mut world);
        assert_eq!(held(&world), Some(thing), "{name}");
        assert!(world.vr.room.things[thing].inside.is_none());
        if thing == all[0] {
            save(&world, "taken");
        }
        // In the air, far under the desk.
        world.flight.position = Vec3::new(0.3, -0.6, 1.2);
        (world.flight.yaw, world.flight.pitch) = (std::f32::consts::PI, 0.0);
        run(&mut world, 5);
        drop_it(&mut world, &shot);
        run(&mut world, 60);
        assert_eq!(world.vr.room.things[thing].inside, Some(game), "{name}");
        assert!(files(&own) == was);
    }

    // The manual stays on the desk.
    let manual = all.iter().copied().find(|&i| world.vr.room.things[i].paper.is_some()).unwrap();
    assert!(point(&mut world, manual));
    grip(&mut world);
    world.flight.position = Vec3::new(0.1, 0.2, 0.0);
    look_at(&mut world.flight, Vec3::new(0.25, scene::DESK, -0.52));
    aim(&mut world);
    let lies = world.vr.room.pose(&place, manual);
    assert!(world.vr.room.things[manual].inside.is_none() && (lies.position.y - scene::DESK).abs() < 0.02, "{lies:?}");

    // The coin stands on the manual, and falls to the desk when that is taken.
    let coin = all.iter().copied().find(|&i| world.vr.room.things[i].object.kind == Some(Kind::Prop)).unwrap();
    assert!(point(&mut world, coin));
    grip(&mut world);
    assert_eq!(held(&world), Some(coin));
    world.flight.position = Vec3::new(0.1, 0.2, 0.0);
    let to = middle(&world, manual) + Vec3::new(0.05, 0.0, -0.04);
    look_at(&mut world.flight, to);
    aim(&mut world);
    let top = middle(&world, manual).y + world.vr.room.thickness(manual, &lies) / 2.0;
    let foot = |world: &World| world.vr.room.pose(&place, coin).position.y;
    assert_eq!(world.vr.room.things[coin].on, Some(manual));
    assert!((foot(&world) - top).abs() < 1e-4 && top > scene::DESK, "{} {top}", foot(&world));
    let to = middle(&world, manual);
    world.flight.position = to + Vec3::new(0.0, 0.3, 0.25);
    look_at(&mut world.flight, to);
    run(&mut world, 2);
    save(&world, "on_manual");
    world.flight.position = to + Vec3::new(0.0, 0.4, 0.2);
    look_at(&mut world.flight, to);
    grip(&mut world);
    assert_eq!(held(&world), Some(manual));
    assert!(world.vr.room.things[coin].on.is_none() && (foot(&world) - scene::DESK).abs() < 1e-4, "{}", foot(&world));
    world.flight.position = Vec3::new(0.1, 0.2, 0.0);
    look_at(&mut world.flight, Vec3::new(0.25, scene::DESK, -0.52));
    aim(&mut world);
    assert!(world.vr.room.things[coin].on.is_none());
    assert!(point(&mut world, coin));
    grip(&mut world);
    assert_eq!(held(&world), Some(coin));
    world.flight.position = Vec3::new(0.3, -0.6, 1.2);
    (world.flight.yaw, world.flight.pitch) = (std::f32::consts::PI, 0.0);
    run(&mut world, 5);
    drop_it(&mut world, &shot);
    run(&mut world, 60);
    assert_eq!(world.vr.room.things[coin].inside, Some(game));
    let lies = world.vr.room.pose(&place, manual);
    assert!(world.vr.room.things[manual].inside.is_none() && (lies.position.y - scene::DESK).abs() < 0.02, "{lies:?}");
    assert!(files(&own) == was);
    see(&mut world);
    run(&mut world, 2);
    save(&world, "without");
    // At the next start it is in the box.
    assert!(world.vr.room.keeps_place(game) && !world.vr.room.keeps_place(manual));
    if kind == "book" {
        // The cover makes room for what lies where it was.
        let way = |world: &World| world.vr.room.packed(game).unwrap().way;
        assert_eq!(way(&world), 1.0);
        let beside = at.position - Vec3::X * 0.2;
        world.vr.room.things[manual].pose = Some(Pose { position: beside, ..lies });
        run(&mut world, 40);
        save(&world, "blocked");
        assert_eq!(way(&world), crate::game_box::UPRIGHT);
        world.vr.room.things[manual].pose = Some(lies);
        run(&mut world, 40);
        assert_eq!(way(&world), 1.0);
    }

    // It shuts, and the manual is still there.
    assert!(point(&mut world, game));
    click(&mut world);
    wait(&mut world, &|world| world.vr.room.is_shut(game));
    assert!(world.vr.room.is_there(manual) && all.iter().all(|&i| i == manual || !world.vr.room.is_there(i)));
    let to = middle(&world, game);
    look_at(&mut world.flight, to);
    grip(&mut world);
    assert_eq!(held(&world), Some(game));
    world.flight.position = Vec3::new(-0.9, 0.25, -0.5);
    look_at(&mut world.flight, Vec3::new(-2.0, 0.15, -0.8));
    aim(&mut world);
    assert!(world.vr.room.on_shelf(game) && world.vr.room.pose(&place, game).is_near(&home));
    assert!(world.vr.room.is_there(manual));
    // Let go in the air, it goes to its box.
    let to = middle(&world, manual);
    world.flight.position = to + Vec3::new(0.0, 0.4, 0.2);
    look_at(&mut world.flight, to);
    grip(&mut world);
    assert_eq!(held(&world), Some(manual));
    world.flight.position = Vec3::new(0.0, 0.3, 1.2);
    run(&mut world, 5);
    drop_it(&mut world, &shot);
    run(&mut world, 60);
    assert_eq!(world.vr.room.things[manual].inside, Some(game));
    assert!(files(&own) == was);
    assert!(!dir.path().join("Desk").exists() || files(&dir.path().join("Desk")).is_empty());
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_box_with_a_flap_goes_to_the_desk_and_back() {
    goes_to_the_desk_and_back("simple");
}

#[test]
#[ignore]
fn a_box_with_a_lid_goes_to_the_desk_and_back() {
    goes_to_the_desk_and_back("lid");
}

#[test]
#[ignore]
fn a_box_like_a_book_goes_to_the_desk_and_back() {
    goes_to_the_desk_and_back("book");
}
