//! The waste bin under the desk.

use super::*;

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn what_is_thrown_in_the_bin_is_in_the_trash_until_that_is_emptied() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local");
    crate::places::create(&local);
    let desk = Place::Desk.dir(&local);
    for name in ["a.adf", "b.adf"] {
        std::fs::write(desk.join(name), "data").unwrap();
    }
    std::fs::write(desk.join("a.toml"), "[release]\ntitle = \"A\"").unwrap();
    std::fs::write(desk.join("x.pdf"), crate::documents::tests::pdf(3, (420, 595), "")).unwrap();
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
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    };
    let files = |world: &World| -> Vec<ThingId> {
        let things = &world.vr.room.things;
        things.ids().filter(|&i| things[i].media.is_some() || things[i].paper.is_some()).collect()
    };
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(30) && files(&world).len() < 3 {
        run(&mut world, 1);
    }
    assert_eq!(files(&world).len(), 3);
    ask_page(&mut world, PageRequest::Design(None, Default::default()));
    run(&mut world, 5);
    let disk_box = last(&world);
    let box_dir = world.vr.room.things[disk_box].rack.as_ref().unwrap().dir.clone();
    assert!(box_dir.is_dir());
    let place = world.vr.room.place.unwrap();
    let bin = world.vr.room.things.find(|thing| thing.object.bin.is_some()).unwrap();
    let own = world.vr.room.things[bin].object.bin.unwrap();
    let mouth = world.vr.room.pose(&place, bin).at(own.middle().with_y(own.max.y));

    // It is seen from the seat, under the desk, and not through that.
    world.flight.position = place.at(Vec3::ZERO);
    look_at(&mut world.flight, mouth);
    run(&mut world, 2);
    save(&world, "bin_seat");
    assert_eq!(icon(&mut world), Some(Icon::Trash));
    look_at(&mut world.flight, mouth + Vec3::Y * (scene::DESK - place.find(mouth).y));
    run(&mut world, 2);
    assert_ne!(icon(&mut world), Some(Icon::Trash));
    world.flight.position = mouth + Vec3::new(0.25, 0.35, 0.45);
    look_at(&mut world.flight, mouth - Vec3::Y * 0.1);
    run(&mut world, 2);
    save(&world, "bin_near");
    world.flight.position = place.at(Vec3::ZERO);
    look_at(&mut world.flight, mouth);
    run(&mut world, 2);

    let trash = crate::places::trash(&local);
    let of = |world: &World, name: &str| {
        let things = &world.vr.room.things;
        let is_it = |i: &ThingId| {
            let path = things[*i].media.as_ref().map(|disk| &disk.image).or(things[*i].paper.as_ref().map(|paper| &paper.path));
            path.is_some_and(|path| path.file_name().unwrap() == name)
        };
        files(world).into_iter().find(is_it).unwrap()
    };
    // Aimed there from the seat, and let go.
    let aim = |world: &mut World, thing: ThingId| {
        let room = &mut world.vr.room;
        let home = room.take_up(&place, thing);
        let held = room.pose(&place, thing);
        let from = place.at(Vec3::ZERO);
        let goal = room.target(&place, thing, &held, 0.0, Ray::new(from, (mouth - from).normalize()), None);
        (home, goal)
    };
    for (name, also) in [("a.adf", Some("a.toml")), ("x.pdf", None)] {
        let thing = of(&world, name);
        let (home, goal) = aim(&mut world, thing);
        assert!(goal.is_some_and(|goal| goal.trash), "{name}");
        world.vr.controls.release(&mut world.vr.room, &place, thing, None, goal, home);
        assert!(world.vr.room.things.get(thing).is_none());
        assert!(trash.join(name).is_file() && !desk.join(name).exists());
        assert!(also.is_none_or(|also| trash.join(also).is_file() && !desk.join(also).exists()));
        run(&mut world, 3);
    }
    // The box with what is in it.
    let (home, goal) = aim(&mut world, disk_box);
    assert!(goal.is_some_and(|goal| goal.trash));
    world.vr.controls.release(&mut world.vr.room, &place, disk_box, None, goal, home);
    assert!(world.vr.room.things.get(disk_box).is_none() && !box_dir.exists());
    assert!(trash.join(box_dir.file_name().unwrap()).join(crate::files::CONTAINER).is_file());
    run(&mut world, 3);

    // From the hand over its mouth.
    let over = |world: &mut World, thing: ThingId| {
        let room = &mut world.vr.room;
        let home = room.take_up(&place, thing);
        let position = place.find(mouth) + Vec3::Y * 0.1 - room.things[thing].object.bounds().middle();
        room.things[thing].pose = Some(place.put(&Pose { position, ..Pose::IDENTITY }));
        world.vr.controls.release(&mut world.vr.room, &place, thing, None, None, home);
    };
    let floppy = of(&world, "b.adf");
    over(&mut world, floppy);
    assert!(world.vr.room.things.get(floppy).is_none() && trash.join("b.adf").is_file());
    // What came with the room stays in it.
    let mouse = world.vr.room.index(Role::Mouse);
    let (_, goal) = aim(&mut world, mouse);
    assert!(goal.is_none_or(|goal| !goal.trash));
    over(&mut world, mouse);
    run(&mut world, 40);
    assert!(world.vr.room.things.get(mouse).is_some());
    assert!(world.vr.room.failed.is_none());

    // A click on it asks, and only Yes empties it.
    world.flight.select = true;
    run(&mut world, 2);
    world.flight.select = false;
    run(&mut world, 2);
    assert!(world.app.pages.has_dialog());
    run(&mut world, 3);
    save(&world, "bin_dialog");
    // Over the bin as seen from there, and nothing is before it.
    let panel = world.vr.room.dialog().unwrap();
    let eyes = world.flight.position;
    let (to_bin, to_panel) = ((mouth - eyes).normalize(), (panel.center - eyes).normalize());
    assert!(to_panel.y > to_bin.y && to_panel.x - to_bin.x < 0.1);
    assert!((panel.rotation * Vec3::Z).dot(-to_panel) > 0.999);
    look_at(&mut world.flight, panel.center);
    run(&mut world, 2);
    save(&world, "bin_dialog_centered");
    for uv in [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE, Vec2::splat(0.5)] {
        let at = panel.at(uv);
        let ray = Ray::new(eyes, (at - eyes).normalize());
        let hit = world.vr.room.nearest(&place, None, 0.0, ray);
        assert!(hit.is_none_or(|(_, distance)| distance > at.distance(eyes)), "{uv}");
        assert!(!world.vr.room.behind_blocks(at.distance(eyes), ray.within(&place)), "{uv}");
    }
    click_dialog(&mut world, &shot, Vec2::new(0.2, 0.71));
    assert!(!world.app.pages.has_dialog() && world.vr.room.dialog().is_none() && trash.is_dir());
    look_at(&mut world.flight, mouth);
    run(&mut world, 2);
    world.flight.select = true;
    run(&mut world, 2);
    world.flight.select = false;
    run(&mut world, 3);
    click_dialog(&mut world, &shot, Vec2::new(0.07, 0.71));
    assert!(!trash.exists() && desk.is_dir());
}
