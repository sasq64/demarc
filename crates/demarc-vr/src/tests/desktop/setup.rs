//! Which machine, monitor and place it is.

use super::*;

#[test]
fn a_resized_thing_comes_back_in_its_real_size() {
    let pose = Pose {
        scale: 1.5,
        ..Pose::IDENTITY
    };
    let read = |file: String| read_place(file.as_bytes(), Vec3::ZERO);
    assert_eq!(read(written_place(Some(pose))), Some(Pose::IDENTITY));
    let old = serde_json::json!(pose.to_saved()).to_string();
    assert_eq!(read(old), Some(Pose::IDENTITY));
    assert_eq!(read(written_place(None)), None);
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn the_spectrum_comes_without_the_drive_and_the_mouse() {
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
            let image = shot.read(&world.device);
            image.save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    };
    run(&mut world, 5);
    let find = |world: &World, id: &str| {
        world.vr.room.things.find(|thing| thing.object.id == id).unwrap()
    };
    let (drive, mouse) = (find(&world, "1541"), find(&world, "mouse"));
    let lines = ["Edge of Disgrace", "Booze Design"].map(String::from);
    let made = Made::new(made::Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
    world.vr.room.add(&world.device, &made).unwrap();
    let floppy = last(&world);
    world.vr.room.insert(drive, floppy, false);
    run(&mut world, 60);
    let there = |world: &World| [drive, mouse, floppy].map(|thing| world.vr.room.is_there(thing));
    let made_for = |platform: &'static str| {
        let file = EmuFile {
            platforms: Box::new([platform]),
            game_info: database::emu_file::GameInfo { title: "Shock Megademo", group: "ESI", ..Default::default() },
            ..Default::default()
        };
        disk(platform, file, "nowhere")
    };
    let mut media = Vec::new();
    for platform in ["C64", "ZX Spectrum", "Atari XL", "MS-Dos"] {
        world.vr.room.add_disk(&world.device, &made_for(platform)).unwrap();
        media.push(last(&world));
    }
    let shown = |world: &World| -> Vec<_> {
        media.iter().map(|&thing| world.vr.room.is_there(thing)).collect()
    };
    let on_desk = |world: &mut World, thing: ThingId, name: &str| {
        let at = world.vr.room.pose(&world.vr.room.place.unwrap(), thing).position;
        assert!((at.y - scene::DESK).abs() < 0.04, "{at}");
        world.flight.position = at + Vec3::new(0.0, 0.2, 0.14);
        look_at(&mut world.flight, at);
        run(world, 2);
        save(world, name);
    };
    let views = |world: &mut World, name: &str| {
        for (view, from, to) in [
            ("seat", Vec3::ZERO, Vec3::new(0.0, -0.3, -0.8)),
            ("keys", Vec3::new(0.0, -0.15, -0.4), Vec3::new(0.0, -0.44, -0.64)),
            ("side", Vec3::new(0.35, -0.25, -0.35), Vec3::new(0.0, -0.44, -0.64)),
        ] {
            world.flight.position = from;
            look_at(&mut world.flight, to);
            run(world, 2);
            save(world, &format!("{name}_{view}"));
        }
    };
    assert_eq!(there(&world), [true; 3]);
    assert_eq!(shown(&world), [true; 4]);
    views(&mut world, "with_c64");
    on_desk(&mut world, media[0], "media_c64");

    settings.keyboard = Keyboard::Spectrum;
    crate::settings::set(settings);
    run(&mut world, 60);
    assert_eq!(there(&world), [false; 3]);
    assert_eq!(shown(&world), [true; 4]);
    on_desk(&mut world, media[1], "media_spectrum");
    let place = world.vr.room.place.unwrap();
    for thing in [drive, mouse] {
        let at = world.vr.room.pose(&place, thing).position;
        assert!(world.vr.room.hit(&place, thing, 0.0, Ray::new(at + Vec3::Y, Vec3::NEG_Y)).is_none());
    }
    views(&mut world, "with_spectrum");
    let keys = world.vr.room.renderer.keys();
    let q = keys.iter().position(|key| key.code == libretro::RETROK_q).unwrap();
    let at = world.vr.room.pose_of(&place, Role::Keys).at(keys[q].pose.position);
    look_at(&mut world.flight, at);
    run(&mut world, 2);
    world.flight.select = true;
    run(&mut world, 30);
    assert_eq!(world.vr.room.renderer.depth(q), 0.0025);
    save(&world, "with_spectrum_pressed");
    world.flight.select = false;
    run(&mut world, 10);

    settings.keyboard = Keyboard::AtariXl;
    crate::settings::set(settings);
    run(&mut world, 60);
    assert_eq!(there(&world), [false; 3]);
    assert_eq!(shown(&world), [true; 4]);
    on_desk(&mut world, media[2], "media_atari");
    views(&mut world, "with_atari");
    let keys = world.vr.room.renderer.keys();
    let start = keys.iter().position(|key| key.code == libretro::RETROK_F4).unwrap();
    let at = world.vr.room.pose_of(&place, Role::Keys).at(keys[start].pose.position);
    look_at(&mut world.flight, at);
    run(&mut world, 2);
    world.flight.select = true;
    run(&mut world, 30);
    assert_eq!(world.vr.room.renderer.depth(start), 0.0015);
    save(&world, "with_atari_pressed");
    world.flight.select = false;
    run(&mut world, 10);

    settings.keyboard = Keyboard::A1200;
    crate::settings::set(settings);
    run(&mut world, 5);
    assert_eq!(there(&world), [false, true, false]);
    assert_eq!(shown(&world), [true; 4]);
    on_desk(&mut world, media[3], "media_a1200");
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    run(&mut world, 5);
    assert_eq!(there(&world), [true; 3]);
}

/// Needs a GPU. Each computer and monitor from its sides, in `MINIMARC_SHOTS`.
#[test]
#[ignore]
fn the_setup_picker_shows_a_thing_and_takes_it() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = true;
    settings.keyboard = Keyboard::C64;
    settings.monitor = Monitor::Commodore;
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
    let click = |world: &mut World, x: f32, y: f32| {
        let at = world.vr.room.void.as_ref().unwrap().buttons().at(Vec2::new(x, y));
        look_at(&mut world.flight, at);
        run(world, 2);
        world.flight.select = true;
        run(world, 3);
        world.flight.select = false;
        run(world, 4);
    };
    let (next, ok) = ((0.915, 0.25), (0.5, 0.7));
    run(&mut world, 5);
    world.app.player.ui.setup = Some(Setup::Keyboard(Keyboard::C64));
    run(&mut world, 4);
    for keyboard in Keyboard::ALL {
        let void = world.vr.room.void.as_ref().unwrap();
        assert!(void.shown == Setup::Keyboard(keyboard) && crate::settings::get().keyboard == Keyboard::C64);
        assert_eq!(world.vr.room.screens(&Pose::IDENTITY).len(), 1);
        for turn in [0.0, 0.125, 0.5, 0.75] {
            world.vr.room.void.as_mut().unwrap().turn = turn;
            let at = if keyboard == Keyboard::Pc { Vec3::new(0.0, -0.6, -0.9) } else { Vec3::new(0.0, -0.38, -0.5) };
            look_at(&mut world.flight, at);
            run(&mut world, 1);
            if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                let name = format!("setup_{}_{}.png", keyboard.id(), (turn * 360.0) as u32);
                shot.read(&world.device).save(Path::new(&dir).join(name)).unwrap();
            }
        }
        // The legends from near by.
        world.vr.room.void.as_mut().unwrap().turn = 0.0;
        world.flight.position = Vec3::new(-0.08, -0.13, -0.22);
        look_at(&mut world.flight, Vec3::new(-0.08, -0.33, -0.5));
        run(&mut world, 1);
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            let name = format!("setup_{}_near.png", keyboard.id());
            shot.read(&world.device).save(Path::new(&dir).join(name)).unwrap();
        }
        world.flight.position = Vec3::ZERO;
        if keyboard != Keyboard::Pc {
            click(&mut world, next.0, next.1);
        }
    }
    click(&mut world, ok.0, ok.1);
    assert!(world.vr.room.void.is_none() && world.app.player.ui.setup.is_none());
    assert_eq!(world.vr.room.keyboard_model, Keyboard::Pc);

    world.app.player.ui.setup = Some(Setup::Monitor(Monitor::Commodore));
    run(&mut world, 4);
    for monitor in Monitor::ALL {
        let void = world.vr.room.void.as_ref().unwrap();
        assert!(void.shown == Setup::Monitor(monitor));
        assert!(crate::settings::get().monitor == Monitor::Commodore);
        for turn in [0.0, 0.125, 0.5, 0.75] {
            world.vr.room.void.as_mut().unwrap().turn = turn;
            look_at(&mut world.flight, Vec3::new(0.0, -0.35, -0.9));
            run(&mut world, 1);
            if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                let name = format!("setup_{}_{}.png", monitor.id(), (turn * 360.0) as u32);
                shot.read(&world.device).save(Path::new(&dir).join(name)).unwrap();
            }
        }
        if monitor != Monitor::Sc1224 {
            click(&mut world, next.0, next.1);
        }
    }
    click(&mut world, ok.0, ok.1);
    assert!(world.vr.room.void.is_none() && world.app.player.ui.setup.is_none());
    assert_eq!(world.vr.room.monitor_model, Monitor::Sc1224);
    assert_eq!(world.vr.room.keyboard_model, Keyboard::Pc);

    // Back changes nothing.
    world.app.player.ui.setup = Some(Setup::Keyboard(Keyboard::C64));
    run(&mut world, 2);
    world.flight.back = true;
    run(&mut world, 3);
    assert!(world.vr.room.void.is_none());
    assert_eq!(world.vr.room.keyboard_model, Keyboard::Pc);
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn the_monitor_stands_on_the_desktop_and_goes_with_it() {
    let mut settings = crate::settings::get();
    (settings.mixed_reality, settings.keyboard) = (false, Keyboard::Pc);
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let (device, shot) = device().expect("no GPU");
    let mut app = VrApp::new(vec![], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("pc_{name}.png"))).unwrap();
        }
    };
    let at = |world: &World, i: ThingId| world.vr.room.pose(&world.vr.room.place.unwrap(), i);
    // How high the monitor's foot is over the desk's top, as the scene has that.
    let height = |world: &World| {
        let place = world.vr.room.place.unwrap();
        let object = world.vr.room.things[world.vr.room.index(Role::Screen)].object;
        let foot = world.vr.room.pose_of(&place, Role::Screen).at(object.foot(Quat::IDENTITY));
        place.find(foot).y - scene::DESK
    };
    run(&mut world, 20);
    let screen = world.vr.room.index(Role::Screen);
    let own = world.vr.room.things.find(|thing| thing.object.id == "ps2_55sx").unwrap();
    assert_eq!(world.vr.room.things[screen].on, Some(own));
    assert!((height(&world) - 0.102).abs() < 1e-4, "{}", height(&world));
    look_at(&mut world.flight, Vec3::new(0.0, -0.25, -0.7));
    run(&mut world, 30);
    save(&world, "start");

    // Carried, it has the monitor with it.
    let offset = |world: &World| at(world, screen).within(&at(world, own));
    let before = (offset(&world), at(&world, own));
    let take = |world: &mut World, point: Vec3| {
        look_at(&mut world.flight, point);
        run(world, 2);
        world.flight.grip = true;
        run(world, 2);
    };
    let front = at(&world, own).at(Vec3::new(-0.15, 0.05, 0.1985));
    take(&mut world, front);
    assert_eq!(held(&world), Some(own));
    world.flight.yaw += 0.25;
    run(&mut world, 2);
    assert!(offset(&world).is_near(&before.0));
    save(&world, "carried");
    drop_it(&mut world, &shot);
    run(&mut world, 40);
    assert!(at(&world, own).position.distance(before.1.position) > 0.1);
    assert!(offset(&world).is_near(&before.0) && (height(&world) - 0.102).abs() < 1e-4);
    save(&world, "moved");

    // The monitor alone comes off, onto the desk, and goes back on.
    let left = at(&world, own);
    let middle = at(&world, screen).at(scene::SCREEN_CENTER);
    take(&mut world, middle);
    assert_eq!(held(&world), Some(screen));
    assert_eq!(world.vr.room.things[screen].on, None);
    world.flight.yaw = -0.6;
    run(&mut world, 2);
    drop_it(&mut world, &shot);
    run(&mut world, 40);
    save(&world, "beside");
    assert!(height(&world).abs() < 1e-3, "{}", height(&world));
    assert!(world.vr.room.things[screen].on.is_none() && at(&world, own).is_near(&left));
    let middle = at(&world, screen).at(scene::SCREEN_CENTER);
    take(&mut world, middle);
    assert_eq!(held(&world), Some(screen));
    let bounds = world.vr.room.things[screen].object.bounds().middle();
    let to = left.at(Vec3::new(0.02, 0.35, 0.0));
    world.flight.position += to - at(&world, screen).at(bounds);
    run(&mut world, 3);
    drop_it(&mut world, &shot);
    run(&mut world, 40);
    save(&world, "back");
    assert_eq!(world.vr.room.things[screen].on, Some(own));
    assert!((height(&world) - 0.102).abs() < 1e-4);
    world.flight.position = Vec3::ZERO;

    // Another model stands there too, and without the desktop it is on the desk.
    settings.monitor = Monitor::C1950;
    crate::settings::set(settings);
    run(&mut world, 3);
    assert_eq!(world.vr.room.things[screen].on, Some(own));
    assert!((height(&world) - 0.102).abs() < 1e-3, "{}", height(&world));
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    run(&mut world, 3);
    assert!(world.vr.room.things[screen].on.is_none() && height(&world).abs() < 1e-3);

    // In the real room too, where nothing else goes with it.
    (settings.keyboard, settings.mixed_reality) = (Keyboard::Pc, true);
    crate::settings::set(settings);
    world.vr.room.forget_places();
    run(&mut world, 3);
    settings.monitor = Monitor::Commodore;
    crate::settings::set(settings);
    run(&mut world, 3);
    assert_eq!(world.vr.room.things[screen].on, Some(own));
    let before = offset(&world);
    let keys = world.vr.room.index(Role::Keys);
    let keyboard = at(&world, keys);
    let (front, desktop) = (at(&world, own).at(Vec3::new(-0.15, 0.05, 0.1985)), at(&world, own));
    take(&mut world, front);
    assert_eq!(held(&world), Some(own));
    world.flight.yaw += 0.3;
    run(&mut world, 2);
    drop_it(&mut world, &shot);
    run(&mut world, 40);
    save(&world, "mixed");
    assert!(at(&world, own).position.distance(desktop.position) > 0.1);
    assert!(offset(&world).is_near(&before) && at(&world, keys).is_near(&keyboard));
    // The scene follows, with the desktop's foot as high as the desk.
    assert!((world.vr.room.place.unwrap().find(at(&world, own).position).y - scene::DESK).abs() < 1e-3);
    let (middle, desktop) = (at(&world, screen).at(scene::SCREEN_CENTER), at(&world, own));
    let was = at(&world, screen);
    take(&mut world, middle);
    assert_eq!(held(&world), Some(screen));
    run(&mut world, 2);
    // It does not jump in the hand.
    assert!(at(&world, screen).position.distance(was.position) < 0.01);
    world.flight.yaw -= 0.8;
    run(&mut world, 2);
    drop_it(&mut world, &shot);
    run(&mut world, 5);
    assert!(world.vr.room.things[screen].on.is_none() && at(&world, own).is_near(&desktop));
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_on_the_desk_makes_a_box_or_a_holder_and_on_one_changes_it() {
    use crate::documents::library::{Design, TextDirection, What};
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local");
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
        let picture = shot.read(&world.device);
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            picture.save(Path::new(&dir).join(format!("create_{name}.png"))).unwrap();
        }
        picture
    };
    let press_a = |world: &mut World| {
        world.flight.a = true;
        run(world, 1);
        world.flight.a = false;
        run(world, 1);
    };
    let named = |world: &World, name: &str| {
        let is_it = |thing: &Thing| thing.rack.as_ref().is_some_and(|rack| rack.dir.ends_with(name));
        world.vr.room.things.find(is_it).unwrap()
    };
    run(&mut world, 5);
    let place = world.vr.room.place.unwrap();
    let count = world.vr.room.things.len();

    // The keyboard is nothing to change.
    world.flight.position = place.at(Vec3::new(-0.3, 0.12, 0.05));
    look_at(&mut world.flight, world.vr.room.pose_of(&place, Role::Keys).position);
    press_a(&mut world);
    assert!(!world.app.pages.has_create());

    let spot = Vec3::new(-0.35, scene::DESK, -0.5);
    look_at(&mut world.flight, place.at(spot));
    press_a(&mut world);
    assert!(world.app.pages.has_create() && world.vr.room.create_at.distance(spot) < 0.01);
    run(&mut world, 2);
    save(&world, "dialog_from_there");
    let panel = world.vr.room.dialog().unwrap();
    look_at(&mut world.flight, panel.center);
    run(&mut world, 2);
    save(&world, "dialog");
    // What is behind it is not pointed at, and the field gets the keys.
    assert!(world.vr.room.renderer.pointed.is_none() && icon(&mut world).is_none());
    click_dialog(&mut world, &shot, Vec2::new(0.5, 0.605));
    assert!(world.app.pages.is_typing() && world.app.player.ui.soft_keyboard);
    let World { vr, app, .. } = &mut world;
    vr.input.press(app, None, &Key::Character("x".into()), Some('x'), Default::default(), true, false);
    run(&mut world, 2);
    save(&world, "dialog_typed");
    click_dialog(&mut world, &shot, Vec2::new(0.1, 0.955));
    assert!(!world.app.pages.has_create() && !world.app.player.ui.soft_keyboard);
    run(&mut world, 3);
    let typed = named(&world, "Shelf/x");
    world.vr.room.remove(typed);
    std::fs::remove_dir_all(local.join("Shelf/x")).unwrap();
    look_at(&mut world.flight, place.at(spot));
    press_a(&mut world);
    let design = Design {
        what: What::Box525,
        color: [170, 35, 35],
        label_type: LabelType::Vertical,
        label_color: [45, 85, 180],
        text_direction: TextDirection::Down,
        text: "Games".into(),
        font: 1,
    };
    assert!(world.app.pages.close_create(&mut world.app.player.ui));
    ask_page(&mut world, PageRequest::Design(None, design.clone()));
    run(&mut world, 3);
    assert_eq!(world.vr.room.things.len(), count + 1);
    let own = named(&world, "Shelf/Games");
    assert_eq!(world.vr.room.things[own].object.model, "diskbox525");
    let at = world.vr.room.pose(&place, own).within(&place);
    let middle = at.at(world.vr.room.things[own].object.bounds().middle());
    // Beside what lies there.
    assert!(middle.with_y(spot.y).distance(spot) < 0.15 && (at.position.y - scene::DESK).abs() < 1e-4, "{at:?}");
    assert!(world.vr.room.is_solid(own));
    let red = save(&world, "box");

    // On it, the dialog has what it is.
    assert!(world.vr.room.dialog().is_none());
    look_at(&mut world.flight, place.at(middle));
    run(&mut world, 1);
    assert_eq!(world.vr.room.renderer.pointed, Some(own));
    press_a(&mut world);
    assert!(world.app.pages.has_create());
    let dir = local.join("Shelf/Games");
    assert_eq!(world.vr.room.design_of(own), Some((dir.clone(), design.clone())));
    run(&mut world, 2);
    let panel = world.vr.room.dialog().unwrap();
    look_at(&mut world.flight, panel.center);
    run(&mut world, 2);
    save(&world, "dialog_change");
    assert!(world.app.pages.close_create(&mut world.app.player.ui));
    let changed = Design { color: [40, 70, 150], text: "Other".into(), label_type: LabelType::Horizontal, ..design };
    ask_page(&mut world, PageRequest::Design(Some(dir.clone()), changed.clone()));
    run(&mut world, 3);
    assert_eq!(world.vr.room.things.len(), count + 1);
    assert_eq!(world.vr.room.design_of(own), Some((dir, changed.clone())));
    let blue = save(&world, "changed");
    let differ = red.pixels().zip(blue.pixels()).filter(|(a, b)| a != b).count();
    assert!(differ > 2000, "{differ}");
    world.flight.position = place.at(middle + Vec3::new(-0.1, 0.25, 0.45));
    look_at(&mut world.flight, place.at(middle - Vec3::X * 0.2));
    run(&mut world, 2);
    save(&world, "box_close");

    // A holder beside it, which is there at the next start too.
    let floor = Vec3::new(0.0, scene::DESK - 0.72, 0.3);
    for (id, x) in [("csdb", 0.0), ("retroreplay", 0.2)] {
        let cartridge = world.vr.room.things.find(|thing| thing.object.id == id).unwrap();
        world.vr.room.things[cartridge].pose = Some(Pose { position: floor + Vec3::X * x, ..Pose::IDENTITY });
    }
    let spot = Vec3::new(0.45, scene::DESK, -0.5);
    world.flight.position = place.at(Vec3::new(0.3, 0.2, 0.1));
    look_at(&mut world.flight, place.at(spot));
    press_a(&mut world);
    assert!(world.app.pages.close_create(&mut world.app.player.ui));
    ask_page(&mut world, PageRequest::Design(None, Design { what: What::Holder, text: "Zzap 1986".into(), ..changed }));
    run(&mut world, 3);
    let holder = named(&world, "BookCase/Zzap 1986");
    assert!(world.vr.room.things[holder].object.is_holder() && world.vr.room.things[holder].pose.is_some());
    save(&world, "holder");
    world.flight.position = place.at(spot + Vec3::new(-0.1, 0.3, 0.5));
    look_at(&mut world.flight, place.at(spot + Vec3::new(-0.15, 0.15, 0.0)));
    run(&mut world, 2);
    save(&world, "holder_close");
    assert!(std::fs::read_to_string(local.join("BookCase/Zzap 1986/container.toml")).unwrap().contains("horizontal"));
}

/// Needs a GPU. A click on the monitor or the keyboard's case opens the setup picker, one on or between
/// the keys does not.
#[test]
#[ignore]
fn a_click_on_the_monitor_or_the_keyboard_changes_it() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    (settings.mixed_reality, settings.location) = (false, Location::Room);
    (settings.monitor, settings.keyboard) = (Monitor::Commodore, Keyboard::C64);
    crate::settings::set(settings);
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(Vec::new(), None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
        }
    };
    let click = |world: &mut World| {
        world.flight.select = true;
        run(world, 3);
        world.flight.select = false;
        run(world, 3);
    };
    run(&mut world, 5);
    let place = world.vr.room.place.unwrap();
    for keyboard in Keyboard::ALL {
        settings.keyboard = keyboard;
        crate::settings::set(settings);
        run(&mut world, 5);
        let keys = world.vr.room.index(Role::Keys);
        let pose = world.vr.room.pose(&place, keys);
        let bounds = world.vr.room.things[keys].object.bounds();
        let key = |code| {
            let keys = world.vr.room.renderer.keys();
            pose.at(keys.iter().find(|key| key.code == code).unwrap().pose.position)
        };
        let (g, h) = (key(libretro::RETROK_g), key(libretro::RETROK_h));
        // The PC's has its cable at the back.
        let back = if keyboard == Keyboard::Pc { 0.055 } else { 0.012 };
        let case = pose.at(bounds.middle().with_y(bounds.max.y).with_z(bounds.min.z + back));
        let cases = [
            ("key", g, None),
            ("gap", (g + h) / 2.0, None),
            ("case", case, Some((Icon::Keyboard, Setup::Keyboard(keyboard)))),
            ("monitor", place.at(scene::SCREEN_CENTER), Some((Icon::Monitor, Setup::Monitor(Monitor::Commodore)))),
        ];
        for (name, at, wanted) in cases {
            world.flight.position = at + if name == "monitor" { Vec3::Z * 0.5 } else { Vec3::new(0.0, 0.4, 0.05) };
            look_at(&mut world.flight, at);
            run(&mut world, 3);
            if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                let name = format!("change_{}_{name}.png", keyboard.id());
                shot.read(&world.device).save(Path::new(&dir).join(name)).unwrap();
            }
            assert_eq!(icon(&mut world), wanted.map(|(icon, _)| icon), "{keyboard:?} {name}");
            click(&mut world);
            assert_eq!(world.app.player.ui.setup, wanted.map(|(_, setup)| setup), "{keyboard:?} {name}");
            assert_eq!(world.vr.room.void.is_some(), wanted.is_some());
            world.app.player.ui.setup = None;
            run(&mut world, 3);
        }
    }
}

/// Needs a GPU. The door of the room goes to the rec room, its stair and each exit of the party back.
#[test]
#[ignore]
fn the_doors_go_to_the_party_and_back() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    (settings.mixed_reality, settings.location) = (false, Location::Room);
    crate::settings::set(settings);
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(Vec::new(), None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
        }
    };
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("door_{name}.png"))).unwrap();
        }
    };
    let click = |world: &mut World| {
        world.flight.select = true;
        run(world, 2);
        world.flight.select = false;
        run(world, 3);
    };
    run(&mut world, 5);
    let doors = |location| {
        crate::room::shapes(location).doors.iter().map(|door| door.middle()).collect::<Vec<_>>()
    };
    let exits = doors(Location::Tower);
    let [door] = doors(Location::Room)[..] else { panic!("one door") };
    let [stair] = doors(Location::RecRoom)[..] else { panic!("one stair") };
    assert_eq!(exits.len(), 6);
    world.flight.position = door + Vec3::new(0.0, 0.3, -1.8);
    look_at(&mut world.flight, door);
    run(&mut world, 2);
    save(&world, "room");
    assert_eq!(icon(&mut world), Some(Icon::GoTo));
    click(&mut world);
    assert_eq!(world.vr.room.location, Location::RecRoom);
    world.flight.position = Vec3::ZERO;
    look_at(&mut world.flight, stair);
    run(&mut world, 2);
    save(&world, "stair");
    assert_eq!(icon(&mut world), Some(Icon::GoTo));
    click(&mut world);
    assert_eq!(world.vr.room.location, Location::Room);
    for (i, exit) in exits.into_iter().enumerate() {
        settings.location = Location::Tower;
        crate::settings::set(settings);
        run(&mut world, 3);
        world.flight.position = Vec3::Y * 0.6;
        look_at(&mut world.flight, exit);
        run(&mut world, 2);
        save(&world, &format!("exit{i}"));
        assert_eq!(icon(&mut world), Some(Icon::GoTo), "{i}");
        click(&mut world);
        assert_eq!(world.vr.room.location, Location::Room, "{i}");
    }
}

/// Needs a GPU. In the rec room a click on the sofa or a chair seats one there, the switch on the wall has the
/// room's lights, and the television has the monitor's picture.
#[test]
#[ignore]
fn the_rec_room_has_seats_a_switch_and_a_television() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    (settings.mixed_reality, settings.location) = (false, Location::RecRoom);
    crate::settings::set(settings);
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(Vec::new(), None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
        }
    };
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("rec_{name}.png"))).unwrap();
        }
    };
    let click = |world: &mut World, at: Vec3| {
        look_at(&mut world.flight, at);
        run(world, 2);
        world.flight.select = true;
        run(world, 2);
        world.flight.select = false;
        run(world, 3);
    };
    run(&mut world, 5);
    let shapes = crate::room::shapes(Location::RecRoom);
    let seats: Vec<_> = shapes.seats().collect();
    let desk = world.flight.position;
    assert_eq!(world.vr.room.lights, [true, false, true]);
    save(&world, "desk");

    click(&mut world, seats[0].hit.middle());
    assert!(world.vr.room.seated && !world.vr.room.reads() && !world.vr.room.lights[1]);
    click(&mut world, shapes.lights[2].hit.unwrap().middle());
    assert!(world.vr.room.lights[1]);
    assert!(world.flight.position.distance(seats[0].eyes) < 0.3, "{}", world.flight.position);
    let tv = shapes.tv.as_ref().unwrap();
    look_at(&mut world.flight, tv.middle);
    world.vr.room.picture = true;
    let place = world.vr.room.place.unwrap();
    let screens = world.vr.room.screens(&place);
    let pictures: Vec<_> = screens.iter().filter(|(screen, _)| *screen == Screen::Emulator).collect();
    assert_eq!(pictures.len(), 2);
    let panel = &pictures[0].1;
    assert!(panel.center.distance(place.at(tv.middle)) < 2e-3, "{}", panel.center);
    assert!((panel.size.x / tv.size.x - 1.0).abs() < 0.1 && (panel.rotation * Vec3::Z).x > 0.99);
    run(&mut world, 2);
    save(&world, "tv");

    for (i, seat) in seats.iter().enumerate().skip(1) {
        click(&mut world, seat.hit.middle());
        assert!(world.vr.room.seated && world.vr.room.sit == i, "{i}");
        assert!(world.flight.position.distance(seat.eyes) < 0.3, "{i} {}", world.flight.position);
        save(&world, &format!("chair{i}"));
    }
    click(&mut world, shapes.lights[3].hit.unwrap().middle());
    assert_eq!(world.vr.room.lights, [true, true, false]);
    save(&world, "switched");
    // The desk takes one back from each.
    for i in 0..seats.len() {
        // By way of the sofa: from the desk one chair is before another.
        click(&mut world, seats[0].hit.middle());
        if i > 0 {
            click(&mut world, seats[i].hit.middle());
        }
        assert!(world.vr.room.seated && world.vr.room.sit == i, "{i}");
        // The monitor, over what else is at the desk.
        let back = seats[i].desk.middle().with_y(seats[i].desk.max.y - 0.05);
        click(&mut world, back);
        assert!(!world.vr.room.seated && world.flight.position.distance(desk) < 1e-3, "{i}");
    }
}
