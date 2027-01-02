//! The notice board behind the desk.

use super::*;

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn notes_are_added_to_the_notice_board_while_it_is_seen() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    world.vr.room.place_file = Some(dir.path().join("monitor.json"));
    let run = |world: &mut World, name: &str| {
        for _ in 0..5 {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
        let image = shot.read(&world.device);
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            image.save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
        image
    };
    let notes = |world: &World| -> Vec<ThingId> {
        let things = &world.vr.room.things;
        things.ids().filter(|&i| things[i].object.kind == Some(Kind::Note)).collect()
    };
    assert_eq!(notes(&world).len(), 2);
    run(&mut world, "notes_start");
    let place = world.vr.room.place.unwrap();
    let board = world.vr.room.things.find(|thing| thing.object.notes.is_some()).unwrap();
    let middle = world.vr.room.pose(&place, board).position;
    world.flight.position = place.at(crate::xr::room::DESK_EYES);
    look_at(&mut world.flight, middle);
    run(&mut world, "notes_seat");
    world.flight.position = middle + Vec3::Z * 0.45;
    look_at(&mut world.flight, middle);
    let before = run(&mut world, "notes_near");

    for text in ["Remember the milk", "Call Mom", "LOAD \"*\",8,1", "Edge of Disgrace is on side 2 of the blue disk"] {
        world.vr.room.add_note(&world.device, text, None).unwrap();
    }
    let after = run(&mut world, "notes_more");
    let changed = before.pixels().zip(after.pixels()).filter(|(a, b)| a != b).count();
    assert!(changed > 10_000, "{changed}");
    // The place of one that is gone is the next one's.
    let all = notes(&world);
    let id = world.vr.room.things[all[1]].object.id.clone();
    world.vr.room.remove(all[1]);
    let again = world.vr.room.add_note(&world.device, "Again", None).unwrap();
    assert_eq!(world.vr.room.things[again].object.id, id);
    while world.vr.room.add_note(&world.device, "More", None).is_ok() {}
    assert_eq!(notes(&world).len(), 28);
    let full = run(&mut world, "notes_full");

    // They go with the board, and are back with it.
    settings.location = Location::Tower;
    crate::settings::set(settings);
    run(&mut world, "notes_party");
    assert!(notes(&world).iter().chain([&board]).all(|&i| !world.vr.room.is_there(i)));
    settings.location = Location::Room;
    crate::settings::set(settings);
    run(&mut world, "notes_back");
    // The room is placed anew.
    let middle = world.vr.room.pose(&world.vr.room.place.unwrap(), board).position;
    world.flight.position = middle + Vec3::Z * 0.45;
    look_at(&mut world.flight, middle);
    let back = run(&mut world, "notes_back");
    let off = |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8);
    let changed = full.pixels().zip(back.pixels()).filter(off).count();
    assert!(changed < 2000, "{changed}");
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_click_on_the_first_notes_opens_the_settings_and_imports() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    world.vr.room.place_file = Some(dir.path().join("monitor.json"));
    let run = |world: &mut World, name: &str| {
        for _ in 0..5 {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    };
    run(&mut world, "click_start");
    let place = world.vr.room.place.unwrap();
    let eyes = place.at(crate::xr::room::DESK_EYES);
    let aim = |world: &mut World, click: Click| {
        let note = world.vr.room.things.find(|thing| thing.object.click == Some(click)).unwrap();
        world.flight.position = eyes;
        look_at(&mut world.flight, world.vr.room.pose(&place, note).position);
    };
    let pull = |world: &mut World, name: &str| {
        world.flight.select = true;
        run(world, name);
        world.flight.select = false;
        run(world, name);
    };
    aim(&mut world, Click::Import);
    run(&mut world, "click_import");
    assert_eq!(icon(&mut world), Some(Icon::Import));
    pull(&mut world, "click_import");
    assert!(!world.app.pages.is_open());
    aim(&mut world, Click::Settings);
    run(&mut world, "click_settings");
    assert_eq!(icon(&mut world), Some(Icon::Settings));
    pull(&mut world, "click_settings");
    assert!(world.app.pages.has_settings());
    let panel = world.vr.room.dialog().unwrap();
    for i in 0..=100 {
        let at = panel.at(Vec2::new((i % 2) as f32, i as f32 / 100.0));
        let ray = Ray::new(eyes, (at - eyes).normalize());
        assert!(!world.vr.room.behind_blocks(at.distance(eyes), ray.within(&place)), "{i}");
    }
    look_at(&mut world.flight, panel.center);
    run(&mut world, "click_dialog");

    // It stays before the eyes at another place.
    let seen = |world: &World| {
        let panel = world.vr.room.dialog().unwrap();
        let head = Pose { position: world.flight.position, rotation: Quat::from_rotation_y(world.flight.yaw), scale: 1.0 };
        head.find(panel.center)
    };
    let before = seen(&world);
    for (location, name) in [(Location::Tower, "tower"), (Location::Floor, "floor"), (Location::RecRoom, "recroom")] {
        crate::settings::set(crate::settings::Settings { location, ..settings });
        run(&mut world, &format!("click_{name}"));
        assert!(seen(&world).distance(before) < 0.01, "{name}: {} {before}", seen(&world));
    }
    click_dialog(&mut world, &shot, Vec2::new(0.1, 0.955));
    assert!(!world.app.pages.is_open() && world.vr.room.dialog().is_none());
}
