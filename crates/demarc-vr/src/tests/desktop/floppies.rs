//! Floppies, the drives and the disk boxes.

use super::*;

/// Needs a GPU. A floppy made for a release, seen from the seat, in `MINIMARC_SHOTS`.
#[test]
#[ignore]
fn a_made_floppy_lies_on_the_desk() {
    let (device, _) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    let objects = objects::chosen(settings.monitor, settings.keyboard);
    let mut renderer = Renderer::new(&device, Location::Room, false, objects.clone()).unwrap();
    let lines = ["Edge of Disgrace", "Booze Design", "C64  Demo  2008"].map(String::from);
    let made = Made::new(made::Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
    let floppy = made.object(0);
    let id = renderer.new_id();
    renderer.add(&device, id, floppy, &made, true).unwrap();
    let tape = Made::new(made::Kind::Cassette, [200, 40, 30], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
    let cassette = tape.object(4);
    let id = renderer.new_id();
    renderer.add(&device, id, cassette, &tape, true).unwrap();
    let made35 = Made::new(made::Kind::Floppy35, [40, 70, 150], LabelType::Horizontal, [200, 45, 40], crate::FONT, &lines).unwrap();
    let small = made35.object(5);
    let id = renderer.new_id();
    renderer.add(&device, id, small, &made35, true).unwrap();
    let mut poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
    poses.push(floppy.start());
    poses.push(Pose {
        position: floppy.start().position + Vec3::new(0.0, 0.0, 0.12),
        ..cassette.start()
    });
    poses.push(Pose {
        position: floppy.start().position + Vec3::new(0.13, 0.0, 0.05),
        ..small.start()
    });
    renderer.set_light(&[Vec3::new(0.2, 0.3, 0.9); 12], 1.0);
    let from = Vec3::new(-0.45, -0.1, -0.2);
    let mut flight = Flight {
        position: from,
        ..Default::default()
    };
    look_at(&mut flight, floppy.start().position);
    let up = TAN_UP * 0.5;
    let side = up * SIZE.0 as f32 / SIZE.1 as f32;
    let view = render::View {
        position: from,
        rotation: Quat::from_euler(glam::EulerRot::YXZ, flight.yaw, flight.pitch, 0.0),
        tan: [-side, side, up, -up],
    };
    for _ in 0..3 {
        renderer
            .draw(&device, std::slice::from_ref(&view), &Pose::IDENTITY, &poses, false, true)
            .unwrap();
    }
    device.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let image = read(renderer.targets().next().unwrap().image.texture(), &device);
    if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
        image.save(Path::new(&dir).join("made.png")).unwrap();
    }
    // The label's paper.
    let paper = image.pixels().filter(|p| p.0[0] > 150 && p.0[1] > 140 && p.0[2] > 120);
    assert!(paper.count() > 2000);
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_floppy_goes_into_the_drive_and_the_latch_gives_it_back() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut app = VrApp::new(vec![
        Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt"),
    ], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            let image = shot.read(&world.device);
            image.save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    };
    run(&mut world, 5);
    let lines = ["Edge of Disgrace", "Booze Design"].map(String::from);
    let made = Made::new(made::Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
    world.vr.room.add(&world.device, &made).unwrap();
    let floppy = last(&world);
    let drive = world.vr.room.things.find(|thing| thing.object.id == "1541").unwrap();
    let zone = world.vr.room.things[drive].object.zone.as_ref().unwrap();
    let place = world.vr.room.place.unwrap();
    let at = |world: &World, thing: ThingId| world.vr.room.pose(&place, thing);
    let (mouth, inside) = (zone.pose(&at(&world, drive), 0.0, false), zone.pose(&at(&world, drive), 1.0, false));

    let start = at(&world, floppy).position;
    let hand = Vec3::new(0.0, 0.3, 0.4);
    world.flight.position = start + hand;
    look_at(&mut world.flight, start);
    run(&mut world, 2);
    world.flight.grip = true;
    run(&mut world, 2);
    // Not quite there.
    bring(&mut world, &shot, floppy, mouth.position + Vec3::new(0.02, 0.01, 0.02));
    run(&mut world, 2);
    assert!(at(&world, floppy).is_near(&mouth), "{:?}", at(&world, floppy));
    save(&world, "drive_snapped");
    drop_it(&mut world, &shot);
    run(&mut world, 10);
    let sliding = at(&world, floppy).position.z;
    assert!(sliding < mouth.position.z && sliding > inside.position.z);
    assert_eq!(world.vr.room.things[drive].slot.shut, 0.0);
    run(&mut world, 50);
    assert!(at(&world, floppy).is_near(&inside));
    assert_eq!(world.vr.room.things[drive].slot.shut, 1.0);
    save(&world, "drive_shut");
    // It cannot be taken out by hand.
    assert!(world.vr.room.hit(&place, floppy, 0.0, Ray::new(world.flight.position, -hand.normalize())).is_none());

    let latch = zone.lock.as_ref().unwrap().hit;
    let latch = at(&world, drive).at((latch.min + latch.max) / 2.0);
    world.flight.position = latch + Vec3::new(0.05, 0.15, 0.4);
    look_at(&mut world.flight, latch);
    run(&mut world, 2);
    save(&world, "drive_latch");
    assert_eq!(icon(&mut world), Some(Icon::Eject));
    assert_eq!(world.vr.room.renderer.pointed_part, Some((drive, render::PointedPart::Node("Latch"))));
    assert_eq!(world.vr.room.renderer.pointed, None);
    world.flight.select = true;
    run(&mut world, 2);
    world.flight.select = false;
    run(&mut world, 60);
    assert!(at(&world, floppy).is_near(&mouth));
    assert!(world.vr.room.things[floppy].inside.is_none() && world.vr.room.things[drive].slot.is_open());
    save(&world, "drive_open");
    assert_eq!(icon(&mut world), None);
    world.flight.position = mouth.position + hand;
    look_at(&mut world.flight, mouth.position);
    run(&mut world, 2);
    world.flight.grip = true;
    run(&mut world, 2);
    assert!(held(&world) == Some(floppy));
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_floppy_put_in_upside_down_starts_its_release_with_the_disk_on_that_side() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut app = VrApp::new(vec![
        Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt"),
    ], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    run(&mut world, 5);
    let place = world.vr.room.place.unwrap();
    let release = |title: &'static str, platform: &'static str| EmuFile {
        platforms: Box::new([platform]),
        ..EmuFile::new(title, "nowhere".into())
    };
    for (owner, keyboard, release, side) in [
        ("1541", Keyboard::C64, release("Edge of Disgrace", "C64"), 1),
        ("atari1050", Keyboard::AtariXl, release("Numen", "Atari XL"), 0),
        ("a1200", Keyboard::A1200, release("Desert Dream", "Amiga AGA"), 0),
        ("rq2102", Keyboard::Spectrum, release("Across the Edge", "ZX Spectrum"), 0),
    ] {
        settings.keyboard = keyboard;
        crate::settings::set(settings);
        run(&mut world, 2);
        let image = if side == 1 { "nowhere.dd64" } else { "nowhere" };
        world.vr.room.add_disk(&world.device, &disk(owner, release.clone(), image)).unwrap();
        let floppy = last(&world);
        let drive = world.vr.room.things.find(|thing| thing.object.id == owner).unwrap();
        let zone = world.vr.room.things[drive].object.zone.as_ref().unwrap();
        assert_eq!(Some(zone.takes), world.vr.room.things[floppy].object.kind);
        let at = |world: &World, thing: ThingId| world.vr.room.pose(&place, thing);
        let (mouth, inside) = (zone.pose(&at(&world, drive), 0.0, true), zone.pose(&at(&world, drive), 1.0, true));

        let mut start = at(&world, floppy);
        start.rotation *= Quat::from_rotation_z(std::f32::consts::PI);
        start.position.y += 0.004;
        world.vr.room.things[floppy].pose = Some(start);
        let hand = Vec3::new(0.0, 0.3, 0.4);
        world.flight.position = start.position + hand;
        look_at(&mut world.flight, start.position);
        run(&mut world, 2);
        world.flight.grip = true;
        run(&mut world, 2);
        bring(&mut world, &shot, floppy, mouth.position + Vec3::new(0.02, 0.01, 0.02));
        run(&mut world, 2);
        assert!(at(&world, floppy).is_near(&mouth), "{owner}: {:?}", at(&world, floppy));
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            let image = shot.read(&world.device);
            image.save(Path::new(&dir).join(format!("flipped_{owner}.png"))).unwrap();
        }
        drop_it(&mut world, &shot);
        world.app.player.ui.playing = None;
        for _ in 0..60 {
            run(&mut world, 1);
            if world.vr.room.things[drive].slot.shut == 1.0 {
                break;
            }
            assert!(world.app.player.ui.playing.is_none());
        }
        if owner != "rq2102" {
            assert!(at(&world, floppy).is_near(&inside), "{owner}");
        }
        let playing = world.app.player.ui.playing.as_ref().map(|file| file.game_info.title);
        assert_eq!((playing, world.app.player.side), (Some(release.game_info.title), side));
    }
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_floppy_in_the_second_drive_starts_nothing() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::A1200;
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
    run(&mut world, 5);
    let release = EmuFile {
        platforms: Box::new(["Amiga AGA"]),
        ..EmuFile::new("Second Reality", "nowhere".into())
    };
    world.vr.room.add_disk(&world.device, &disk("a1010", release, "nowhere")).unwrap();
    let floppy = last(&world);
    let drive = world.vr.room.things.find(|thing| thing.object.id == "a1010").unwrap();
    assert!(world.vr.room.is_there(drive));
    world.vr.room.insert(drive, floppy, false);
    run(&mut world, 60);
    assert_eq!(world.vr.room.things[drive].slot.shut, 1.0);
    assert!(world.app.player.ui.playing.is_none());
    assert_eq!(world.app.player.second.as_deref(), Some(Path::new("nowhere")));
    let place = world.vr.room.place.unwrap();
    let at = world.vr.room.pose(&place, drive).position;
    world.flight.position = at + Vec3::new(-0.1, 0.25, 0.45);
    look_at(&mut world.flight, at);
    run(&mut world, 3);
    if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
        let image = shot.read(&world.device);
        image.save(Path::new(&dir).join("second_drive.png")).unwrap();
    }
    world.vr.room.things[drive].slot.toggle();
    run(&mut world, 60);
    assert_eq!(world.app.player.second, None);
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn created_floppies_are_there_at_the_next_start() {
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let download = dir.path().join("download");
    std::fs::create_dir(&download).unwrap();
    for side in 1..=5 {
        std::fs::write(download.join(format!("side{side}.d64")), vec![0; 174848]).unwrap();
    }
    let mut release = EmuFile {
        platforms: Box::new(["C64"]),
        ..EmuFile::new("Edge of Disgrace", download)
    };
    release.game_info.group = "Booze Design";
    let made = |world: &World| world.vr.room.things.values().iter().filter(|thing| thing.object.is_made()).count();
    let mut ids = Vec::new();
    for start in 0..2 {
        let (device, shot) = device().expect("no GPU");
        let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
        let mut world = World::new(&mut app, device, FORMAT).unwrap();
        assert_eq!(made(&world), start * 3);
        if start == 0 {
            ask(&mut world, UiRequest::Create(release.clone()));
        }
        for _ in 0..200 {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
            if made(&world) > 0 {
                break;
            }
        }
        assert_eq!(made(&world), 3);
        // Once more only brings them back.
        ask(&mut world, UiRequest::Create(release.clone()));
        let place = world.vr.room.place.unwrap();
        let things = world.vr.room.things.values_mut().iter_mut().filter(|thing| thing.object.is_made());
        ids.push(things.map(|thing| thing.object.id.clone()).collect::<Vec<_>>());
        for _ in 0..10 {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
        assert_eq!(made(&world), 3);
        let made: Vec<_> = world.vr.room.things.ids().rev().take(3).collect();
        let at = world.vr.room.pose(&place, made[2]).position;
        for (i, thing) in made.into_iter().rev().enumerate() {
            let position = at + Vec3::new(0.0, 0.0, 0.05 * i as f32);
            world.vr.room.things[thing].pose = Some(Pose { position, ..Pose::IDENTITY });
        }
        world.flight.position = at + Vec3::new(0.0, 0.3, 0.25);
        look_at(&mut world.flight, at + Vec3::new(0.0, 0.0, 0.05));
        for _ in 0..3 {
            world.frame(&shot.view, PERIOD).unwrap();
        }
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            let image = shot.read(&world.device);
            image.save(Path::new(&dir).join(format!("created_{start}.png"))).unwrap();
        }
    }
    assert_eq!(ids[0], ids[1]);
}

/// Needs a GPU. `MINIMARC_IMPORT` is a directory with files to pick, and `MINIMARC_SHOTS` one for a picture.
#[test]
#[ignore]
fn picked_files_become_floppies_on_the_desk() {
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let (device, shot) = device().expect("no GPU");
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let from = crate::roms::import_dir();
    let made = |world: &World| world.vr.room.things.ids().filter(|&i| world.vr.room.things[i].media.is_some()).collect::<Vec<_>>();
    let mut counts = Vec::new();
    for _ in 0..2 {
        std::fs::create_dir_all(&from).unwrap();
        match std::env::var_os("MINIMARC_IMPORT") {
            Some(files) => {
                for file in crate::files::visible(Path::new(&files)) {
                    std::fs::copy(&file, from.join(file.file_name().unwrap())).unwrap();
                }
            }
            None => ["A", "B"].iter().for_each(|disk| {
                std::fs::write(from.join(format!("Project-X (Team 17) {disk}.adf")), disk).unwrap();
            }),
        }
        world.app.player.imported = true;
        for _ in 0..1000 {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
            if crate::files::visible(&from).is_empty() {
                break;
            }
        }
        for _ in 0..30 {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
        counts.push(made(&world).len());
    }
    assert!(counts[0] >= 2 && counts[0] == counts[1], "{counts:?}");
    let Some(shots) = std::env::var_os("MINIMARC_SHOTS") else { return };
    let place = world.vr.room.place.unwrap();
    for (i, thing) in made(&world).into_iter().enumerate() {
        let position = Vec3::new(-0.45 + 0.11 * (i % 7) as f32, scene::DESK + 0.3, -0.3 + 0.11 * (i / 7) as f32);
        let lying = world.vr.room.pose(&place, thing);
        world.vr.room.things[thing].pose = Some(Pose { position, ..lying });
    }
    world.flight.position = place.at(Vec3::new(-0.12, scene::DESK + 0.75, -0.1));
    look_at(&mut world.flight, place.at(Vec3::new(-0.12, scene::DESK + 0.3, -0.25)));
    for _ in 0..3 {
        world.frame(&shot.view, PERIOD).unwrap();
    }
    shot.read(&world.device).save(Path::new(&shots).join("imported.png")).unwrap();
}

/// Needs a GPU. `MINIMARC_LOCAL` is a Local folder, whose floppies are shot into `MINIMARC_SHOTS`.
#[test]
#[ignore]
fn the_floppies_of_a_local_folder() {
    let Some(local) = std::env::var_os("MINIMARC_LOCAL") else { return };
    crate::paths::set_local_dir(local.into());
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let is_made = |thing: &ThingId| world.vr.room.things[*thing].media.is_some();
    let floppies: Vec<_> = world.vr.room.things.ids().filter(is_made).collect();
    assert!(!floppies.is_empty());
    for _ in 0..3 {
        world.frame(&shot.view, PERIOD).unwrap();
    }
    let place = world.vr.room.place.unwrap();
    // The two sizes start in stacks of their own.
    let lines = ["Edge of Disgrace"].map(String::from);
    let paper = LabelType::Blank;
    for _ in 0..3 {
        let made = Made::new(made::Kind::Floppy525, [0; 3], paper, [0; 3], crate::FONT, &lines).unwrap();
        world.vr.room.add(&world.device, &made).unwrap();
        let thing = last(&world);
        world.vr.room.reset(thing);
        let at = world.vr.room.pose(&place, thing).position;
        let small = floppies.iter().filter(|&&i| world.vr.room.things[i].object.model == made::Kind::Floppy35.model());
        assert!(small.copied().all(|i| (world.vr.room.pose(&place, i).position - at).with_y(0.0).length() > 0.13));
    }
    world.flight.position = place.at(Vec3::new(-0.5, 0.0, -0.2));
    look_at(&mut world.flight, place.at(Vec3::new(-0.45, scene::DESK, -0.6)));
    for _ in 0..3 {
        world.frame(&shot.view, PERIOD).unwrap();
        std::thread::sleep(PERIOD);
    }
    if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
        shot.read(&world.device).save(Path::new(&dir).join("local_stacks.png")).unwrap();
    }
    for (i, &thing) in floppies.iter().enumerate() {
        world.vr.room.things[thing].pose = Some(Pose {
            position: Vec3::new(-0.65 + 0.1 * i as f32, scene::DESK, -0.5),
            ..world.vr.room.things[thing].object.start()
        });
    }
    let last = *floppies.last().unwrap();
    let at = world.vr.room.pose(&place, last).at(world.vr.room.things[last].object.bounds().middle());
    world.flight.position = at + Vec3::new(-0.05, 0.16, 0.08);
    look_at(&mut world.flight, at - Vec3::X * 0.05);
    for _ in 0..3 {
        world.frame(&shot.view, PERIOD).unwrap();
        std::thread::sleep(PERIOD);
    }
    if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
        shot.read(&world.device).save(Path::new(&dir).join("local.png")).unwrap();
    }
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_disk_box_is_opened_and_browsed_and_its_floppies_go_to_the_desk_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local");
    let write = |path: &str| {
        let path = local.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "data").unwrap();
    };
    // The first has 37, one release of them on three.
    for i in 1..=34 {
        write(&format!("Shelf/Alpha/Game {i}.adf"));
    }
    for i in 1..=3 {
        write(&format!("Shelf/Alpha/Set{i}.adf"));
    }
    for name in ["One", "Two", "Three"] {
        write(&format!("Shelf/Beta/{name}.adf"));
    }
    write("Shelf/Alpha/Set2.jpg");
    write("Shelf/Alpha/Set2.toml");
    std::fs::write(local.join("Shelf/Alpha/Set2.toml"), "").unwrap();
    write("Desk/Loose.adf");
    // It is in a box too.
    write("Desk/One.adf");
    std::fs::write(local.join("Shelf/Alpha/container.toml"), "label = \"Games A-M\"").unwrap();
    crate::paths::set_local_dir(local.clone());
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::A1200;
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
            shot.read(&world.device).save(Path::new(&dir).join(format!("box_{name}.png"))).unwrap();
        }
    };
    let grip = |world: &mut World| {
        run(world, 1);
        world.flight.grip = true;
        run(world, 2);
        world.flight.grip = false;
        run(world, 30);
    };
    let aim = |world: &mut World, name: &str| {
        world.flight.grip = true;
        run(world, 40);
        save(world, name);
        world.flight.grip = false;
        run(world, 40);
        assert!(held(world).is_none(), "{name}");
    };
    let click = |world: &mut World| {
        run(world, 1);
        world.flight.select = true;
        run(world, 2);
        world.flight.select = false;
        run(world, 40);
    };
    for side in 0..2 {
        world.vr.room.renderer.set_hand(&world.device, side, hands::Mesh::plain(side));
    }
    run(&mut world, 5);
    let place = world.vr.room.place.unwrap();
    let boxes: Vec<_> = world.vr.room.things.ids().filter(|&i| world.vr.room.is_box(i)).collect();
    let [own, other] = boxes[..] else { panic!("{boxes:?}") };
    assert_eq!((world.vr.room.waiting(own), world.vr.room.waiting(other)), (37, 3));
    let all = |world: &World| -> Vec<ThingId> { world.vr.room.things.ids().filter(|&i| world.vr.room.things[i].media.is_some()).collect() };
    assert_eq!(all(&world).len(), 2);
    let title = |world: &World, i: ThingId| world.vr.room.things[i].media.as_ref().unwrap().file.game_info.title;
    let at = |world: &World, i: ThingId| world.vr.room.pose(&place, i);
    let middle = |world: &World, i: ThingId| at(world, i).at(world.vr.room.things[i].object.bounds().middle());
    let inside = |world: &World, owner: ThingId| -> Vec<ThingId> {
        let mut all: Vec<_> = world.vr.room.things.ids().filter(|&i| world.vr.room.holder_of(i) == Some(owner)).collect();
        // From the front.
        all.sort_by(|&a, &b| world.vr.room.things[b].stand.position.z.total_cmp(&world.vr.room.things[a].stand.position.z));
        all
    };

    let home = at(&world, own);
    let to = middle(&world, own);
    world.flight.position = to + home.rotation * Vec3::new(0.0, 0.15, 0.7);
    look_at(&mut world.flight, to);
    run(&mut world, 3);
    save(&world, "shelf");
    // The trigger does nothing there.
    click(&mut world);
    assert!(!world.vr.room.is_open_box(own));
    grip(&mut world);
    assert_eq!(held(&world), Some(own));
    let started = Instant::now();
    while world.vr.room.waiting(own) > 0 && started.elapsed() < Duration::from_secs(40) {
        run(&mut world, 1);
    }
    assert_eq!(inside(&world, own).len(), 37);
    save(&world, "hand");
    world.flight.position = Vec3::new(-0.2, 0.3, 0.0);
    look_at(&mut world.flight, Vec3::new(-0.35, scene::DESK, -0.6));
    aim(&mut world, "aimed");
    assert!((at(&world, own).position.y - scene::DESK).abs() < 1e-3);

    // Shut, it is the box that is pointed at.
    let front = |world: &mut World| {
        let to = at(world, own).at(Vec3::new(0.0, 0.08, 0.0));
        world.flight.position = to + Vec3::new(0.05, 0.3, 0.3);
        look_at(&mut world.flight, to);
    };
    front(&mut world);
    run(&mut world, 3);
    save(&world, "shut");
    assert_eq!(world.vr.room.renderer.pointed, Some(own));
    assert_eq!(icon(&mut world), Some(Icon::Open));
    click(&mut world);
    assert!(world.vr.room.is_open_box(own));
    run(&mut world, 2);
    save(&world, "open");

    // They are there with the other computers too.
    for keyboard in Keyboard::ALL.into_iter().chain([Keyboard::A1200]) {
        settings.keyboard = keyboard;
        crate::settings::set(settings);
        run(&mut world, 2);
        assert!(world.vr.room.is_there(own) && world.vr.room.is_there(other), "{keyboard:?}");
        assert!(inside(&world, own).iter().all(|&i| world.vr.room.is_there(i)), "{keyboard:?}");
        if keyboard == Keyboard::AtariSt {
            save(&world, "open_st");
        }
    }

    // The trigger goes to what it points at, and the stick on from there.
    let order = inside(&world, own);
    assert_eq!((title(&world, order[1]), title(&world, order[2])), ("Game 2", "Game 3"));
    let top = |world: &World, i: ThingId| at(world, i).at(Vec3::new(0.02, 0.003, 0.046));
    let to = top(&world, order[10]);
    look_at(&mut world.flight, to);
    run(&mut world, 1);
    let pointed = world.vr.room.renderer.pointed.unwrap();
    assert!(order[8..13].contains(&pointed), "{pointed:?}");
    save(&world, "browse");
    assert_eq!(icon(&mut world), Some(Icon::Browse));
    world.flight.select = true;
    run(&mut world, 30);
    assert_eq!(world.vr.room.shown_in_box(own), Some(pointed));
    save(&world, "browsed");
    let first = order.iter().position(|&i| i == pointed).unwrap();
    for _ in 0..25 {
        world.flight.stick = Vec2::Y * PERIOD.as_secs_f32();
        run(&mut world, 1);
    }
    run(&mut world, 20);
    let shown = world.vr.room.shown_in_box(own).unwrap();
    let now = order.iter().position(|&i| i == shown).unwrap();
    assert!(now > first + 2, "{first} {now}");
    assert_eq!(world.vr.room.renderer.pointed, Some(shown));
    save(&world, "stick");
    for (i, &thing) in order.iter().enumerate() {
        let leans = (world.vr.room.things[thing].stand.rotation * Vec3::Y).y < 0.0;
        assert_eq!(leans, i < now, "{i}");
    }
    // Without the trigger it goes on too, and stays at that one until the hand points elsewhere.
    world.flight.select = false;
    run(&mut world, 3);
    for _ in 0..25 {
        world.flight.stick = Vec2::NEG_Y * PERIOD.as_secs_f32();
        run(&mut world, 1);
    }
    run(&mut world, 20);
    let back = world.vr.room.shown_in_box(own).unwrap();
    assert!(order.iter().position(|&i| i == back).unwrap() + 2 < now);
    assert_eq!(world.vr.room.renderer.pointed, Some(back));
    grip(&mut world);
    assert_eq!(held(&world), Some(back));
    // Let go over the box after going on, it comes before the one that is shown.
    world.vr.room.show_in_box(own, order[20]);
    run(&mut world, 40);
    let over = at(&world, own).at(Vec3::new(0.0, 0.13, 0.02));
    bring(&mut world, &shot, back, over);
    run(&mut world, 5);
    save(&world, "gap");
    drop_it(&mut world, &shot);
    run(&mut world, 50);
    let added = inside(&world, own);
    let place_of = |i: ThingId| added.iter().position(|&own| own == i).unwrap();
    assert_eq!((added.len(), place_of(back) + 1), (37, place_of(order[20])));
    assert_eq!(world.vr.room.shown_in_box(own), Some(back));
    save(&world, "gap_filled");
    let order = added;
    world.flight.position = at(&world, own).at(Vec3::new(0.05, 0.38, 0.3));
    world.vr.room.show_in_box(own, shown);
    run(&mut world, 40);
    let (from, to) = (world.flight.position, top(&world, shown));
    world.flight.position = to + Vec3::new(0.0, 0.14, 0.16);
    look_at(&mut world.flight, to - Vec3::Y * 0.02);
    run(&mut world, 2);
    save(&world, "close");
    world.flight.select = false;
    run(&mut world, 3);
    save(&world, "close_free");
    world.flight.position = from;
    look_at(&mut world.flight, to);
    world.vr.room.show_in_box(own, shown);
    run(&mut world, 2);
    world.vr.controls.browse = Some(own);
    world.flight.select = true;
    // The grip takes the one that is shown.
    world.flight.grip = true;
    run(&mut world, 2);
    (world.flight.grip, world.flight.select) = (false, false);
    run(&mut world, 30);
    assert_eq!((held(&world), inside(&world, own).len()), (Some(shown), 36));
    save(&world, "taken");
    // Let go in the air, it goes back.
    world.flight.position = Vec3::new(0.0, 0.3, 1.2);
    run(&mut world, 5);
    drop_it(&mut world, &shot);
    run(&mut world, 40);
    assert_eq!(inside(&world, own), order);

    // One of three goes to the desk, with its files and without the others.
    let set: Vec<_> = order.iter().copied().filter(|&i| title(&world, i).starts_with("Set")).collect();
    assert_eq!(set.len(), 3);
    let one = set[1];
    let take = |world: &mut World, thing: ThingId| {
        world.vr.room.show_in_box(own, thing);
        run(world, 40);
        let to = top(world, thing);
        world.flight.position = to + Vec3::new(0.0, 0.3, 0.25);
        look_at(&mut world.flight, to);
        grip(world);
        assert_eq!(held(world), Some(thing));
    };
    take(&mut world, one);
    world.flight.position = Vec3::new(0.4, 0.2, 0.0);
    look_at(&mut world.flight, Vec3::new(0.4, scene::DESK, -0.6));
    aim(&mut world, "to_desk");
    let (was, desk) = (local.join("Shelf/Alpha"), local.join("Desk"));
    let has = |dir: &Path| ["Set2.adf", "Set2.jpg", "Set2.toml"].map(|name| dir.join(name).exists());
    assert_eq!((has(&was), has(&desk)), ([false; 3], [true; 3]));
    assert_eq!(inside(&world, own).len(), 36);
    assert!(at(&world, one).position.y < scene::DESK + 0.02);
    assert_eq!(world.vr.room.things[one].media.as_ref().unwrap().image, desk.join("Set2.adf"));
    // The emulator gets them all, wherever they are.
    let (file, image) = world.vr.room.inserted(one).unwrap();
    assert_eq!(image, desk.join("Set2.adf"));
    assert_eq!(disks::images(&file), [was.join("Set1.adf"), image, was.join("Set3.adf")]);
    front(&mut world);
    run(&mut world, 3);
    save(&world, "desk");

    // And back in, by letting go over it. While it runs its files stay.
    let mut playing = world.vr.room.things[one].media.as_ref().unwrap().file.clone();
    world.app.player.ui.playing = Some(playing.clone());
    let to = middle(&world, one);
    world.flight.position = to + Vec3::new(0.0, 0.4, 0.2);
    look_at(&mut world.flight, to);
    grip(&mut world);
    assert_eq!(held(&world), Some(one));
    let over = at(&world, own).at(Vec3::new(0.0, 0.13, 0.02));
    bring(&mut world, &shot, one, over);
    run(&mut world, 5);
    save(&world, "over");
    drop_it(&mut world, &shot);
    run(&mut world, 50);
    assert_eq!(inside(&world, own), order);
    assert_eq!((has(&was), has(&desk)), ([false; 3], [true; 3]));
    playing.path = FileSource::Path("other".into());
    world.app.player.ui.playing = Some(playing);
    run(&mut world, 3);
    assert_eq!((has(&was), has(&desk)), ([true; 3], [false; 3]));
    world.app.player.ui.playing = None;

    // When its files cannot go there it goes back.
    use std::os::unix::fs::PermissionsExt;
    let allow = |mode| std::fs::set_permissions(&desk, std::fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    take(&mut world, one);
    world.flight.position = Vec3::new(0.4, 0.2, 0.0);
    look_at(&mut world.flight, Vec3::new(0.4, scene::DESK, -0.6));
    aim(&mut world, "refused");
    allow(0o700);
    assert_eq!(inside(&world, own), order);
    assert_eq!(has(&was), [true; 3]);

    // From a drive it goes back too, and when all is put where it starts.
    let drive = world.vr.room.index(Role::Keys);
    for summons in [false, true] {
        let thing = order[4];
        world.vr.room.take_out(&place, thing);
        world.vr.room.insert(drive, thing, false);
        run(&mut world, 60);
        assert_eq!((world.vr.room.things[drive].slot.locked(), inside(&world, own).len()), (Some(thing), 36));
        world.vr.room.things[drive].slot.toggle();
        run(&mut world, 60);
        assert!(world.vr.room.things[thing].inside.is_none());
        if summons {
            let at = world.vr.room.things[own].pose;
            world.vr.room.forget_places();
            world.vr.room.things[own].pose = at;
        } else {
            let to = middle(&world, thing);
            world.flight.position = to + Vec3::new(0.1, 0.3, 0.3);
            look_at(&mut world.flight, to);
            grip(&mut world);
            assert_eq!(held(&world), Some(thing));
            world.flight.position = Vec3::new(0.0, 0.3, 1.2);
            run(&mut world, 5);
            drop_it(&mut world, &shot);
        }
        run(&mut world, 40);
        assert_eq!(inside(&world, own), order);
    }

    // Everything goes back to its start: also the box, which shuts.
    let lid = |world: &World| at(world, own).at(Vec3::new(0.0, 0.2, -0.16));
    let to = lid(&world);
    world.flight.position = to + Vec3::new(0.0, 0.1, 0.5);
    look_at(&mut world.flight, to);
    click(&mut world);
    assert!(!world.vr.room.is_open_box(own));
    save(&world, "shut_again");
    click(&mut world);
    front(&mut world);
    click(&mut world);
    assert!(world.vr.room.is_open_box(own));
    let to = at(&world, own).at(Vec3::new(0.0, 0.015, 0.1));
    world.flight.position = to + Vec3::new(0.0, 0.1, 0.45);
    look_at(&mut world.flight, to);
    grip(&mut world);
    assert_eq!(held(&world), Some(own));
    save(&world, "hand_open");
    for (name, step) in [("carried still", 0.0), ("carried", 0.01), ("carried still", 0.0), ("carried", 0.01)] {
        let started = Instant::now();
        for i in 0..60 {
            world.flight.yaw += if i < 30 { step } else { -step };
            world.frame(&shot.view, PERIOD).unwrap();
        }
        println!("{name}: {:?} a frame", started.elapsed() / 60);
    }
    world.flight.position = Vec3::new(-0.3, 0.1, -0.2);
    look_at(&mut world.flight, home.at(Vec3::new(0.0, 0.06, 0.0)));
    aim(&mut world, "to_shelf");
    assert!(world.vr.room.on_shelf(own) && at(&world, own).is_near(&home));
    assert!(!world.vr.room.is_open_box(own) && inside(&world, own).iter().all(|&i| !world.vr.room.is_there(i)));
    save(&world, "shelved");
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_box_of_c64_disks_is_the_bigger_one() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local");
    let write = |path: &str| {
        let path = local.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "data").unwrap();
    };
    for i in 1..=100 {
        write(&format!("Shelf/C64/Game {i}.d64"));
    }
    write("Shelf/C64/Other.adf");
    write("Shelf/Amiga/One.adf");
    write("Desk/Loose.d64");
    write("Desk/Small.adf");
    crate::paths::set_local_dir(local.clone());
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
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
            shot.read(&world.device).save(Path::new(&dir).join(format!("c64_{name}.png"))).unwrap();
        }
    };
    run(&mut world, 5);
    let place = world.vr.room.place.unwrap();
    let named = |world: &World, name: &str| {
        let is_it = |thing: &Thing| thing.rack.as_ref().is_some_and(|rack| rack.dir.ends_with(name));
        world.vr.room.things.find(is_it).unwrap()
    };
    let (own, small) = (named(&world, "C64"), named(&world, "Amiga"));
    let model = |world: &World, i: ThingId| world.vr.room.things[i].object.model.clone();
    assert_eq!((model(&world, own), model(&world, small)), ("diskbox525".to_owned(), "diskbox35".to_owned()));
    assert_eq!((world.vr.room.waiting(own), world.vr.room.waiting(small)), (100, 1));
    let at = world.vr.room.pose(&place, own).position;
    world.flight.position = at + Vec3::new(0.15, 0.15, 0.7);
    look_at(&mut world.flight, at);
    run(&mut world, 3);
    save(&world, "shelf");

    // On the desk.
    let desk = Pose { position: Vec3::new(-0.35, scene::DESK, -0.55), rotation: Quat::IDENTITY, scale: 1.0 };
    world.vr.room.things[own].pose = Some(place.put(&desk));
    world.flight.position = Vec3::new(-0.3, 0.12, 0.05);
    look_at(&mut world.flight, Vec3::new(-0.35, scene::DESK + 0.08, -0.5));
    run(&mut world, 3);
    save(&world, "shut");
    let started = Instant::now();
    while world.vr.room.waiting(own) > 0 && started.elapsed() < Duration::from_secs(30) {
        run(&mut world, 1);
    }
    let inside = |world: &World| world.vr.room.things.ids().filter(|&i| world.vr.room.holder_of(i) == Some(own)).count();
    assert_eq!(inside(&world), 100);
    run(&mut world, 40);
    save(&world, "filled");
    world.vr.room.turn_lid(own);
    run(&mut world, 50);
    assert!(world.vr.room.is_open_box(own));
    save(&world, "open");

    // The stick goes through it without the trigger, and the grip takes the one that is shown.
    let to = world.vr.room.pose(&place, own).at(Vec3::new(0.0, 0.12, 0.03));
    look_at(&mut world.flight, to);
    for _ in 0..200 {
        world.flight.stick = Vec2::Y * PERIOD.as_secs_f32();
        run(&mut world, 1);
        if world.vr.room.shown_in_box(own).is_some_and(|i| world.vr.room.things[i].media.as_ref().unwrap().file.game_info.title == "Game 50") {
            break;
        }
    }
    run(&mut world, 30);
    save(&world, "browsed");
    let shown = world.vr.room.shown_in_box(own).unwrap();
    assert_eq!(world.vr.room.renderer.pointed, Some(shown));
    world.flight.grip = true;
    run(&mut world, 2);
    world.flight.grip = false;
    run(&mut world, 30);
    assert_eq!((held(&world), inside(&world)), (Some(shown), 99));

    // It goes back in, but not into the other box, and nothing of the other size comes in.
    let loose = |world: &World, model: &str| {
        let is_it = |i: &ThingId| world.vr.room.things[*i].object.model == model && world.vr.room.things[*i].inside.is_none() && Some(*i) != held(world);
        world.vr.room.things.ids().find(is_it).unwrap()
    };
    let over = world.vr.room.pose(&place, own).at(Vec3::new(0.0, 0.17, 0.02));
    let above = Pose { position: over, rotation: Quat::IDENTITY, scale: 1.0 };
    assert!(world.vr.room.near_holder(&place, shown, &above).is_some_and(|(owner, _)| owner == own));
    assert!(world.vr.room.near_holder(&place, loose(&world, "floppy35"), &above).is_none());
    bring(&mut world, &shot, shown, over);
    run(&mut world, 5);
    save(&world, "over");
    drop_it(&mut world, &shot);
    run(&mut world, 50);
    assert_eq!((inside(&world), world.vr.room.shown_in_box(own)), (100, Some(shown)));
    let started = Instant::now();
    for _ in 0..60 {
        world.frame(&shot.view, PERIOD).unwrap();
    }
    println!("open and full: {:?} a frame", started.elapsed() / 60);
}

/// Needs a GPU.
#[test]
#[ignore]
fn what_is_in_a_box_stays_there_when_another_floppy_is_gone() {
    use crate::documents::library::{Design, What};
    let dir = tempfile::tempdir().unwrap();
    let desk = dir.path().join("local/Desk");
    std::fs::create_dir_all(&desk).unwrap();
    std::fs::write(desk.join("First.d64"), "data").unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    world.frame(&shot.view, PERIOD).unwrap();
    let place = world.vr.room.place.unwrap();

    let design = Design { what: What::Box525, text: "Games".into(), ..Design::default() };
    ask_page(&mut world, PageRequest::Design(None, design));
    world.frame(&shot.view, PERIOD).unwrap();
    for name in ["Second.d64", "Third.d64"] {
        std::fs::write(desk.join(name), "data").unwrap();
    }
    for disk in disks::all(&desk).iter().filter(|disk| !disk.image.ends_with("First.d64")) {
        world.vr.room.add_disk(&world.device, disk).unwrap();
    }
    let floppy = |world: &World, name: &str| {
        let is_it = |thing: &Thing| thing.media.as_ref().is_some_and(|disk| disk.image.ends_with(name));
        world.vr.room.things.find(is_it).unwrap()
    };
    let games = |world: &World| world.vr.room.things.find(|thing| thing.rack.as_ref().is_some_and(|rack| rack.dir.ends_with("Games"))).unwrap();
    let (own, second, third) = (games(&world), floppy(&world, "Second.d64"), floppy(&world, "Third.d64"));
    let home = world.vr.room.pose(&place, second);
    world.vr.room.put_in(&place, own, second, home, false);
    let home = world.vr.room.take_up(&place, third);
    world.vr.controls.take(&mut world.vr.room, &place, third, 0, &Pose::IDENTITY, home);
    (world.vr.controls.browse, world.vr.controls.cycles) = (Some(own), Some((own, Vec3::NEG_Z)));

    let first = floppy(&world, "First.d64");
    assert!(first < own);
    let home = world.vr.room.take_up(&place, first);
    let under = Pose { position: place.at(Vec3::new(2.0, scene::DESK - 1.0, 0.0)), ..Pose::IDENTITY };
    world.vr.room.things[first].pose = Some(under);
    let count = world.vr.room.things.len();
    world.vr.controls.release(&mut world.vr.room, &place, first, None, None, home);
    assert_eq!(world.vr.room.things.len(), count - 1);
    let own = games(&world);
    assert_eq!(world.vr.room.holder_of(floppy(&world, "Second.d64")), Some(own));
    assert_eq!(world.vr.controls.browse, Some(own));
    assert_eq!(world.vr.controls.cycles.map(|(owner, _)| owner), Some(own));
    assert_eq!(held(&world), Some(floppy(&world, "Third.d64")));
    world.frame(&shot.view, PERIOD).unwrap();
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_on_a_floppy_changes_it() {
    use crate::documents::library::{Design, What};
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local");
    let (desk, games) = (local.join("Desk"), local.join("Shelf/Games"));
    for dir in [&desk, &games] {
        std::fs::create_dir_all(dir).unwrap();
    }
    for path in [desk.join("Big.d64"), desk.join("Small.adf"), games.join("In1.adf"), games.join("In2.adf")] {
        std::fs::write(path, "data").unwrap();
    }
    crate::paths::set_local_dir(local);
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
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
            shot.read(&world.device).save(Path::new(&dir).join(format!("change_{name}.png"))).unwrap();
        }
    };
    let floppy = |world: &World, name: &str| {
        let is_it = |thing: &Thing| thing.media.as_ref().is_some_and(|disk| disk.image.ends_with(name));
        world.vr.room.things.find(is_it).unwrap()
    };
    let press_a = |world: &mut World| {
        world.flight.a = true;
        run(world, 1);
        world.flight.a = false;
        run(world, 1);
    };
    run(&mut world, 5);
    let place = world.vr.room.place.unwrap();
    for name in ["Big.d64", "Small.adf"] {
        let own = floppy(&world, name);
        let to = world.vr.room.pose(&place, own).at(world.vr.room.things[own].object.bounds().middle());
        world.flight.position = to + Vec3::new(0.0, 0.2, 0.12);
        look_at(&mut world.flight, to);
        run(&mut world, 2);
        save(&world, &format!("{name}_before"));
        press_a(&mut world);
        assert!(world.app.pages.close_create(&mut world.app.player.ui), "{name}");
        let was = Made::design(world.vr.room.things[own].media.as_ref().unwrap());
        assert!(matches!(was.what, What::Medium(_)));
        let color = if name == "Small.adf" { [170, 35, 35] } else { was.color };
        let design = Design { color, text: "My Own\nText".into(), label_type: LabelType::Blank, font: 2, ..was };
        ask_page(&mut world, PageRequest::Design(Some(desk.join(name)), design.clone()));
        run(&mut world, 3);
        save(&world, name);
        assert_eq!(Made::design(disks::all(&desk).iter().find(|disk| disk.image.ends_with(name)).unwrap()), design);
        assert_eq!(Made::design(world.vr.room.things[own].media.as_ref().unwrap()), design);
    }

    // In an open box it is the floppy that is shown, also while the stick goes through that.
    let own = world.vr.room.things.find(|thing| thing.rack.is_some()).unwrap();
    let pose = Pose { position: place.at(Vec3::new(0.35, scene::DESK, -0.4)), ..Pose::IDENTITY };
    world.vr.room.things[own].pose = Some(pose);
    world.vr.room.turn_lid(own);
    run(&mut world, 80);
    let inside = floppy(&world, "In1.adf");
    let to = world.vr.room.pose(&place, inside).at(Vec3::new(0.02, 0.003, 0.046));
    world.flight.position = to + Vec3::new(0.0, 0.3, 0.25);
    look_at(&mut world.flight, to);
    run(&mut world, 1);
    press_a(&mut world);
    assert!(world.app.pages.close_create(&mut world.app.player.ui));
    world.app.player.redraw();
    run(&mut world, 1);
    world.vr.controls.cycles = Some((own, (to - world.flight.position).normalize()));
    press_a(&mut world);
    assert!(world.vr.controls.cycles.is_some() && world.app.pages.close_create(&mut world.app.player.ui));
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for a picture of it.
#[test]
#[ignore]
fn things_stack_by_size() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Place::Desk.dir(dir.path());
    std::fs::create_dir_all(&desk).unwrap();
    for (name, size) in [("large", (595, 842)), ("small", (420, 595))] {
        std::fs::write(desk.join(format!("{name}.pdf")), crate::documents::tests::pdf(20, size, "")).unwrap();
    }
    crate::paths::set_local_dir(dir.path().into());
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let papers = |world: &World| -> Vec<_> {
        let things = &world.vr.room.things;
        things.ids().filter(|&i| things[i].paper.is_some()).collect()
    };
    let started = Instant::now();
    while papers(&world).len() < 2 && started.elapsed() < Duration::from_secs(60) {
        world.frame(&shot.view, PERIOD).unwrap();
        std::thread::sleep(PERIOD);
    }
    let [book, other] = papers(&world)[..] else { panic!("no documents") };
    let mut add = |kind: made::Kind| {
        let lines = ["Edge of Disgrace"].map(String::from);
        let made = Made::new(kind, [0; 3], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
        world.vr.room.add(&world.device, &made).unwrap();
        last(&world)
    };
    let [large, small, tape] = [made::Kind::Floppy525, made::Kind::Floppy35, made::Kind::Cassette].map(&mut add);
    let room = &mut world.vr.room;
    let place = room.place.unwrap();
    let [mouse, stick] = [Role::Mouse, Role::Joystick].map(|role| room.index(role));

    let spot = Vec3::new(-0.45, scene::DESK + 0.2, -0.65);
    let drop = |room: &mut Room, thing: ThingId| {
        room.lift(&place, thing);
        room.things[thing].pose = Some(place.put(&Pose { position: spot, ..Pose::IDENTITY }));
        room.let_go(thing, false);
    };
    // What lies there, from the lowest up, each on the one before.
    let stack = |room: &Room| -> Vec<ThingId> {
        let center = room.footprint(&place, book).center;
        let stack = room.stack(&place, center, None, room.index(Role::Screen));
        let mut height = scene::DESK;
        for (i, at) in &stack {
            let bounds = room.things[*i].object.bounds();
            let thick = room.thickness(*i, at);
            assert!((at.at(bounds.middle()).y - thick / 2.0 - height).abs() < 2e-4);
            height += thick;
        }
        stack.into_iter().map(|(i, _)| i).collect()
    };
    drop(room, book);
    drop(room, mouse);
    assert_eq!(stack(room), [book, mouse]);
    // Nothing goes on the mouse.
    for thing in [other, large, small, stick] {
        drop(room, thing);
        assert_eq!(stack(room), [book, mouse]);
    }
    room.reset(mouse);
    for thing in [other, large, small, tape] {
        drop(room, thing);
    }
    let all = [book, other, large, small, tape];
    assert_eq!(stack(room), all);
    for thing in [mouse, stick] {
        drop(room, thing);
        assert_eq!(stack(room), all);
    }
    room.tidy();
    assert_eq!(stack(room), all);
    // A larger one does not get back in, but goes on what is as large.
    drop(room, large);
    assert_eq!(stack(room), [book, other, small, tape]);
    drop(room, small);
    assert_eq!(stack(room), [book, other, tape, small]);
    // One that comes after those on it gets under them.
    room.lift(&place, other);
    let under = room.rest(&place, book);
    room.things[other].pose = Some(under);
    room.slip_in(other);
    let now = stack(room);
    assert!(now.len() == 4 && now[2..] == [tape, small], "{now:?}");

    room.advance_falls(1.0);
    world.flight.position = place.at(Vec3::new(-0.45, 0.0, -0.2));
    look_at(&mut world.flight, place.at(spot.with_y(scene::DESK)));
    for _ in 0..3 {
        world.frame(&shot.view, PERIOD).unwrap();
        std::thread::sleep(PERIOD);
    }
    if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
        shot.read(&world.device).save(Path::new(&dir).join("stack_sizes.png")).unwrap();
    }
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for a picture of it.
#[test]
#[ignore]
fn boxes_stack_with_books_on_them() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path();
    for (name, count) in [("Shelf/Large", 2), ("Shelf/Small", 1)] {
        let own = local.join(name);
        std::fs::create_dir_all(&own).unwrap();
        for i in 0..count {
            let (file, size) = if count == 2 { (format!("L{i}.d64"), 174_848) } else { (format!("S{i}.adf"), 901_120) };
            std::fs::write(own.join(file), vec![0; size]).unwrap();
        }
    }
    for (name, kind) in [("Lid", "lid"), ("Book", "book"), ("Flap", "simple")] {
        let own = local.join("BookCase").join(name);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("container.toml"), format!("type = \"{kind}\"\nsize = [180, 230, 35]")).unwrap();
    }
    let desk = Place::Desk.dir(local);
    std::fs::create_dir_all(&desk).unwrap();
    std::fs::write(desk.join("book.pdf"), crate::documents::tests::pdf(20, (420, 595), "")).unwrap();
    crate::paths::set_local_dir(local.into());
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::A1200;
    crate::settings::set(settings);
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let all = |world: &World, is_it: &dyn Fn(&Room, ThingId) -> bool| -> Vec<ThingId> {
        world.vr.room.things.ids().filter(|&i| is_it(&world.vr.room, i)).collect()
    };
    let is_game = |room: &Room, i: ThingId| room.packed(i).is_some();
    let is_paper = |room: &Room, i: ThingId| room.things[i].paper.is_some();
    let started = Instant::now();
    while (all(&world, &is_game).len() < 3 || all(&world, &is_paper).is_empty()) && started.elapsed() < Duration::from_secs(60) {
        run(&mut world, 1);
    }
    let high = |world: &World, i: ThingId| {
        let bounds = world.vr.room.things[i].object.bounds();
        bounds.max.y - bounds.min.y
    };
    let boxes = all(&world, &|room, i| room.is_box(i));
    let [a, b] = boxes[..] else { panic!("{boxes:?}") };
    let (large, small) = if high(&world, a) > high(&world, b) { (a, b) } else { (b, a) };
    let of = |world: &World, name: &str| {
        all(world, &is_game).into_iter().find(|&i| world.vr.room.things[i].rack.as_ref().unwrap().dir.ends_with(name)).unwrap()
    };
    let [lid, cover, flap] = ["Lid", "Book", "Flap"].map(|name| of(&world, name));
    let book = all(&world, &is_paper)[0];
    let disk = {
        let lines = ["Edge of Disgrace"].map(String::from);
        let made = Made::new(made::Kind::Floppy35, [0; 3], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
        world.vr.room.add(&world.device, &made).unwrap();
        last(&world)
    };
    let place = world.vr.room.place.unwrap();
    let spot = Vec3::new(-0.5, scene::DESK + 0.5, -0.65);
    let drop = |world: &mut World, thing: ThingId| {
        let room = &mut world.vr.room;
        room.lift(&place, thing);
        room.things[thing].drawer = None;
        room.things[thing].pose = Some(place.put(&Pose { position: spot, ..Pose::IDENTITY }));
        room.let_go(thing, false);
        run(world, 40);
    };
    // What lies there from the lowest up, each on the one before.
    let stack = |world: &World| -> Vec<ThingId> {
        let room = &world.vr.room;
        let center = room.footprint(&place, large).center;
        let stack = room.stack(&place, center, None, room.index(Role::Screen));
        let mut height = scene::DESK;
        for (i, at) in &stack {
            let foot = at.at(room.things[*i].object.bounds().middle()).y - room.thickness(*i, at) / 2.0;
            assert!((foot - height).abs() < 2e-4, "{foot} {height}");
            height += room.thickness(*i, at);
        }
        stack.into_iter().map(|(i, _)| i).collect()
    };
    for thing in [large, lid, small, cover, book, disk] {
        drop(&mut world, thing);
    }
    let order = [large, lid, small, cover, book, disk];
    assert_eq!(stack(&world), order);
    // No box goes on a book.
    drop(&mut world, flap);
    assert_eq!(stack(&world), order);
    world.vr.room.tidy();
    assert_eq!(stack(&world), order);
    world.flight.position = place.at(Vec3::new(-0.45, 0.1, 0.1));
    look_at(&mut world.flight, place.at(spot.with_y(scene::DESK + 0.2)));
    run(&mut world, 3);
    if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
        shot.read(&world.device).save(Path::new(&dir).join("stack_boxes.png")).unwrap();
    }

    // One opens only with nothing on it, and has nothing put on it then.
    for own in [large, lid, small, cover] {
        assert_eq!(world.vr.room.opened_by(own), None);
    }
    for thing in [disk, book] {
        world.vr.room.lift(&place, thing);
        world.vr.room.things[thing].pose = Some(place.put(&Pose { position: Vec3::new(0.5, scene::DESK, -0.5), ..Pose::IDENTITY }));
    }
    assert_eq!(stack(&world), order[..4]);
    assert_eq!(world.vr.room.opened_by(cover), Some(cover));
    assert_eq!(world.vr.room.opened_by(small), None);
    world.vr.room.turn_lid(cover);
    run(&mut world, 80);
    // Its cover has no table beside it.
    assert_eq!(world.vr.room.packed(cover).unwrap().way, crate::game_box::UPRIGHT);
    drop(&mut world, book);
    assert_eq!(stack(&world), order[..4]);
    world.vr.room.turn_lid(cover);
    run(&mut world, 80);
    drop(&mut world, flap);
    assert_eq!(stack(&world), [large, lid, small, cover, flap]);
    drop(&mut world, book);
    assert_eq!(stack(&world), [large, lid, small, cover, flap]);

    // Without one from the middle the others come down.
    world.vr.room.lift(&place, lid);
    world.vr.room.things[lid].pose = None;
    assert_eq!(stack(&world), [large, small, cover, flap]);
}
