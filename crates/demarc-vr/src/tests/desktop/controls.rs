//! The hands and the crosshair, and what they carry.

use super::*;

#[test]
fn the_keys_fly_and_the_mouse_looks() {
    let mut flight = Flight::default();
    flight.held.insert(KeyCode::KeyW);
    flight.actions(1.0);
    assert!(flight.position.distance(Vec3::NEG_Z * FLY_SPEED) < 1e-5);
    // A quarter turn to the right.
    flight.look(std::f32::consts::FRAC_PI_2 / LOOK_SPEED, 0.0);
    flight.actions(1.0);
    assert!(
        flight
            .position
            .distance(Vec3::new(FLY_SPEED, 0.0, -FLY_SPEED))
            < 1e-5
    );
    flight.look(0.0, 1e6);
    assert_eq!(flight.pitch, -MAX_PITCH);
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn the_crosshair_clicks_in_the_ui_and_carries_the_monitor() {
    let (device, shot) = device().expect("no GPU");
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
        let image = shot.read(&world.device);
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            image
                .save(Path::new(&dir).join(format!("{name}.png")))
                .unwrap();
        }
        image
    };
    run(&mut world, 1);
    show_phone(&mut world);
    run(&mut world, 25);
    save(&world, "start");

    let ui = |world: &World| {
        let place = world.vr.room.place.unwrap();
        world
            .vr
            .room
            .panel(&place, Screen::Ui)
            .at(Vec2::new(0.3, 0.25))
    };
    let at = ui(&world);
    look_at(&mut world.flight, at);
    run(&mut world, 5);
    let before = save(&world, "aimed");
    world.flight.select = true;
    run(&mut world, 3);
    world.flight.select = false;
    run(&mut world, 30);
    assert!(save(&world, "clicked") != before);

    world.app.player.picked = true;
    world.app.player.load(EmuFile {
        path: database::emu_file::FileSource::Path(
            Path::new(env!("DEMARC_ROOT")).join("testdata/c64/quantum.prg"),
        ),
        ..Default::default()
    });
    for _ in 0..50 {
        run(&mut world, 10);
        if world.vr.room.picture {
            break;
        }
    }
    assert!(world.vr.room.picture);
    look_at(&mut world.flight, scene::SCREEN_CENTER);
    run(&mut world, 100);
    save(&world, "playing");
    assert!(world.app.player.ui.is_open() && world.app.player.ui.scroll_pos() == 0.0);

    // A click on the monitor takes the keyboard, and leaves the key bar.
    let click = |world: &mut World| {
        world.flight.select = true;
        run(world, 3);
        world.flight.select = false;
        run(world, 3);
    };
    assert!(world.app.player.ui.takes_input());
    let bar = world.app.player.ui.key_bar_height();
    click(&mut world);
    assert!(bar > 0.0 && world.app.player.ui.key_bar_height() == bar);
    assert!(!world.app.player.ui.takes_input());
    let phone = world.vr.room.pose_of(&world.vr.room.place.unwrap(), Role::Ui);
    let head = std::mem::replace(&mut world.flight.position, phone.at(Vec3::Y * 0.2));
    look_at(&mut world.flight, phone.position);
    run(&mut world, 3);
    save(&world, "key_bar");
    let bar = Vec2::new(0.45, 0.98);
    let pos = world.vr.room.pixel(Screen::Ui, bar);
    let button = world.app.player.ui.key_at(pos.0, pos.1).expect("no key bar");
    let at = world
        .vr
        .room
        .panel(&world.vr.room.place.unwrap(), Screen::Ui)
        .at(bar);
    look_at(&mut world.flight, at);
    run(&mut world, 2);
    world.flight.select = true;
    run(&mut world, 3);
    assert_eq!(world.app.touch.gesture.held(), Some(button));
    // Let go beside it.
    look_at(&mut world.flight, phone.position);
    run(&mut world, 3);
    world.flight.select = false;
    run(&mut world, 3);
    assert!(!world.app.player.ui.takes_input());
    click(&mut world);
    assert!(world.app.player.ui.takes_input());
    world.flight.position = phone.at(Vec3::new(0.12, -0.2, -0.06));
    look_at(&mut world.flight, phone.position);
    run(&mut world, 3);
    save(&world, "phone_back");
    world.flight.position = head;
    look_at(&mut world.flight, scene::SCREEN_CENTER);
    run(&mut world, 3);

    let before = world.vr.room.place.unwrap().position;
    world.flight.grip = true;
    run(&mut world, 2);
    world.flight.look(-200.0, 0.0);
    world.flight.stick.y = 1.0;
    run(&mut world, 2);
    world.flight.grip = false;
    run(&mut world, 2);
    assert!(world.vr.controls.grab.is_some());
    drop_it(&mut world, &shot);
    run(&mut world, 2);
    let after = world.vr.room.place.unwrap().position;
    save(&world, "carried");
    assert!(after.distance(before) > 0.2);
    assert!(world.vr.controls.grab.is_none());

    // The phone turns with the hand, and leaves the monitor where it is.
    let place = world.vr.room.place.unwrap();
    // It went alone.
    let keyboard = world.vr.room.pose_of(&place, Role::Keys);
    assert!(keyboard.position.distance(before) < 1e-5);
    let before = world.vr.room.pose_of(&place, Role::Ui);
    look_at(&mut world.flight, before.position);
    run(&mut world, 2);
    world.flight.grip = true;
    run(&mut world, 2);
    look_at(&mut world.flight, place.at(scene::SCREEN_CENTER));
    world.flight.pitch += 0.15;
    run(&mut world, 2);
    drop_it(&mut world, &shot);
    run(&mut world, 2);
    let after = world.vr.room.pose_of(&place, Role::Ui);
    save(&world, "phone");
    assert!(after.position.distance(before.position) > 0.1);
    let slant = |pose: &Pose| (pose.rotation * Vec3::Z).y;
    assert!((slant(&after) - slant(&before)).abs() > 0.05);
    assert_eq!(world.vr.room.place.unwrap(), place);

    // Behind the monitor it is hidden.
    let behind = place.at(scene::SCREEN_CENTER + Vec3::new(0.15, 0.1, -0.7));
    *left(&mut world, Role::Ui) = Some(Pose {
        position: behind,
        ..after
    });
    run(&mut world, 2);
    save(&world, "behind");
    *left(&mut world, Role::Ui) = None;

    world.flight.position = Vec3::new(0.0, 0.3, 0.6);
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    world.resize(SIZE).unwrap();
    look_at(&mut world.flight, scene::SCREEN_CENTER);
    run(&mut world, 5);
    save(&world, "room");
    let place = world.vr.room.place.unwrap();
    world.flight.position = place.at(Vec3::new(0.0, -0.05, -0.25));
    look_at(&mut world.flight, place.at(Vec3::new(0.0, -0.37, -0.6)));
    run(&mut world, 5);
    save(&world, "keyboard");

    // The trigger slides the mouse on the table, and the emulator's with it.
    let mouse = |world: &World| world.vr.room.pose_of(&world.vr.room.place.unwrap(), Role::Mouse);
    let before = mouse(&world);
    world.flight.position = before.position + Vec3::new(-0.1, 0.25, 0.3);
    look_at(&mut world.flight, before.at(Vec3::Y * 0.015));
    run(&mut world, 2);
    save(&world, "mouse");
    world.app.player.input.mouse_rest = (0.0, 0.0);
    world.flight.select = true;
    run(&mut world, 2);
    world.flight.look(100.0, 30.0);
    run(&mut world, 2);
    let slid = mouse(&world);
    assert!(slid.position.x > before.position.x + 0.02);
    assert_eq!(slid.position.y, before.position.y);
    assert_eq!(slid.rotation, before.rotation);
    assert!(world.app.player.input.mouse_rest != (0.0, 0.0));
    // Its buttons work while it is held, and the right one is not Back then.
    world.flight.held.extend(CLICK_KEYS);
    world.flight.back = true;
    world.app.player.ui.emulator_keys = true;
    run(&mut world, 2);
    assert_eq!(world.app.clicks, [true; 2]);
    assert!(world.app.player.ui.emulator_keys);
    save(&world, "mouse_down");
    world.flight.select = false;
    run(&mut world, 2);
    assert_eq!(world.app.clicks, [false; 2]);
    world.flight.held.clear();
    world.flight.look(-50.0, 0.0);
    run(&mut world, 2);
    assert_eq!(mouse(&world), slid);
    save(&world, "mouse_slid");
    // The grip carries it, and leaves the emulator's alone.
    world.flight.position = slid.position + Vec3::new(0.3, 0.3, 0.3);
    look_at(&mut world.flight, slid.at(Vec3::Y * 0.015));
    world.app.player.input.mouse_rest = (0.0, 0.0);
    world.flight.grip = true;
    run(&mut world, 2);
    world.flight.look(200.0, -300.0);
    run(&mut world, 2);
    drop_it(&mut world, &shot);
    assert!(mouse(&world).position.y > slid.position.y + 0.01);
    run(&mut world, 25);
    assert!((mouse(&world).position.y - slid.position.y).abs() < 1e-4);
    assert!(world.vr.controls.grab.is_none() && world.app.player.input.mouse_rest == (0.0, 0.0));
    save(&world, "mouse_carried");
    *left(&mut world, Role::Mouse) = None;

    // Held, the joystick has the controller's stick, and the trigger and A are its fire button.
    let joystick_index = world.vr.room.index(Role::Joystick);
    let joystick = world.vr.room.pose_of(&place, Role::Joystick);
    world.flight.position = joystick.position + Vec3::new(-0.1, 0.25, 0.3);
    look_at(&mut world.flight, joystick.at(Vec3::Y * 0.02));
    world.flight.grip = true;
    run(&mut world, 2);
    assert!(holds(&world, Role::Joystick));
    world.flight.select = true;
    for _ in 0..8 {
        // Enough for a slow frame too.
        world.flight.stick = Vec2::new(2.6, 2.6) * PERIOD.as_secs_f32();
        run(&mut world, 1);
    }
    assert_eq!(world.app.pad, [true, false, false, true, true]);
    world.flight.select = false;
    run(&mut world, 1);
    assert_eq!(world.app.pad, [false; 5]);
    world.flight.held.insert(KeyCode::KeyZ);
    run(&mut world, 1);
    assert_eq!(world.app.pad, [false, false, false, false, true]);
    world.flight.held.clear();
    // It stays in the hand until the next grip, which drops it.
    world.flight.grip = false;
    run(&mut world, 25);
    assert!(holds(&world, Role::Joystick));
    let held = world.vr.room.pose_of(&place, Role::Joystick);
    assert!(held.position.distance(world.flight.head().at(PALM)) < 0.2);
    save(&world, "joystick");
    let free = Vec3::new(-0.35, scene::DESK + 0.2, -0.55);
    bring(&mut world, &shot, joystick_index, free);
    run(&mut world, 2);
    drop_it(&mut world, &shot);
    assert_eq!(world.app.pad, [false; 5]);
    assert!(!holds(&world, Role::Joystick));
    run(&mut world, 25);
    let dropped = world.vr.room.pose_of(&place, Role::Joystick);
    assert!(dropped.position.with_y(0.0).distance(free.with_y(0.0)) < 0.05, "{dropped:?}");
    assert!((dropped.position.y - scene::DESK).abs() < 1e-4);
    *left(&mut world, Role::Joystick) = None;

    // The trigger plays it where it is, with A to fire, and does not turn the view.
    world.flight.position = joystick.position + Vec3::new(-0.1, 0.25, 0.3);
    look_at(&mut world.flight, joystick.at(Vec3::Y * 0.02));
    let yaw = world.flight.yaw;
    let push = Vec2::X * 2.6 * PERIOD.as_secs_f32();
    run(&mut world, 2);
    world.flight.select = true;
    run(&mut world, 1);
    assert!(world.vr.controls.plays);
    assert_eq!(world.app.pad, [false; 5]);
    world.flight.held.insert(KeyCode::KeyZ);
    world.flight.stick = push;
    run(&mut world, 1);
    assert_eq!(world.app.pad, [false, false, false, true, true]);
    assert_eq!(world.flight.yaw, yaw);
    assert!(world.vr.controls.grab.is_none() && !world.vr.controls.is_carrying());
    assert!(world.vr.room.pose_of(&place, Role::Joystick).is_near(&joystick));
    world.flight.held.clear();
    world.flight.select = false;
    run(&mut world, 1);
    assert_eq!(world.app.pad, [false; 5]);
    // With nothing held the stick turns the view, once for each push.
    for _ in 0..3 {
        world.flight.stick = push;
        run(&mut world, 1);
    }
    assert!((yaw - world.flight.yaw - VIEW_TURN).abs() < 1e-5);
    run(&mut world, 1);
    world.flight.stick = -push;
    run(&mut world, 1);
    assert!((world.flight.yaw - yaw).abs() < 1e-5);
    world.flight.position = place.at(Vec3::new(0.0, -0.05, -0.25));

    // The keyboard too, and its light follows.
    let wait = |world: &mut World| {
        for _ in 0..500 {
            run(world, 1);
            if world.vr.room.renderer.is_lit() {
                return;
            }
        }
        panic!("no new light");
    };
    let carry = |world: &mut World| {
        let home = Pose::IDENTITY;
        world.flight.position = Vec3::new(0.0, 0.1, -0.1);
        look_at(
            &mut world.flight,
            foot(Role::Keys) + Vec3::new(0.0, 0.03, 0.09),
        );
        world.flight.grip = true;
        run(world, 2);
        assert!(holds(world, Role::Keys));
        // There is no room to turn it.
        world.flight.position += Vec3::new(-0.05, 0.05, 0.0);
        run(world, 2);
        drop_it(world, &shot);
        run(world, 20);
        let keyboard = world.vr.room.pose_of(&home, Role::Keys);
        assert!(keyboard.position.distance(home.position) > 0.04);
        // On the table still.
        assert!((keyboard.at(foot(Role::Keys)).y - foot(Role::Keys).y).abs() < 1e-5);
        assert_eq!(world.vr.room.place, Some(home));
        wait(world);
        world.flight.position = Vec3::new(0.0, 0.1, -0.1);
        look_at(&mut world.flight, keyboard.at(foot(Role::Keys)));
        run(world, 2);
    };
    carry(&mut world);
    save(&world, "keyboard_moved");
    // A key where it is now.
    let press = |world: &mut World, code, name: &str| {
        let keys = world.vr.room.renderer.keys();
        let i = keys.iter().position(|key| key.code == code).unwrap();
        let at = keys[i].pose.at(Vec3::Y * 0.007);
        let at = world.vr.room.pose_of(&Pose::IDENTITY, Role::Keys).at(at);
        look_at(&mut world.flight, at);
        run(world, 2);
        world.flight.select = true;
        run(world, 15);
        assert_eq!(world.vr.controls.keys, [Some(i), None]);
        save(world, name);
        i
    };
    press(&mut world, libretro::RETROK_h, "moved_key");
    assert!(world.app.player.input.keys_down.contains_key(&libretro::RETROK_h));

    // Another keyboard comes to the same place, and nothing stays down.
    let mut settings = crate::settings::get();
    settings.keyboard = Keyboard::A1200;
    crate::settings::set(settings);
    run(&mut world, 2);
    assert_eq!(world.vr.controls.keys, [None; 2]);
    world.flight.select = false;
    run(&mut world, 10);
    assert!(world.app.player.input.keys_down.is_empty());
    wait(&mut world);
    *left(&mut world, Role::Keys) = None;
    wait(&mut world);
    world.flight.position = Vec3::new(0.0, 0.3, 0.6);
    look_at(&mut world.flight, scene::SCREEN_CENTER);
    run(&mut world, 2);
    save(&world, "a1200_room");
    world.flight.position = Vec3::new(0.0, 0.0, -0.2);
    look_at(&mut world.flight, foot(Role::Keys));
    run(&mut world, 2);
    save(&world, "a1200");
    press(&mut world, libretro::RETROK_CAPSLOCK, "a1200_caps");
    world.flight.select = false;
    run(&mut world, 10);
    let up = press(&mut world, libretro::RETROK_UP, "a1200_up");
    assert_eq!(world.vr.room.renderer.depth(up), 0.004);
    world.flight.select = false;
    run(&mut world, 10);
    world.app.player.input.shift_lock = false;
    carry(&mut world);
    save(&world, "a1200_moved");
    *left(&mut world, Role::Keys) = None;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    run(&mut world, 2);
    world.flight.position = place.at(Vec3::new(0.0, -0.05, -0.25));

    // The monitor is carried like the keyboard, and what it shows goes along.
    let home = Pose::IDENTITY;
    let screen = |world: &World| world.vr.room.panel(&home, Screen::Emulator).center;
    let before = screen(&world);
    world.flight.position = Vec3::new(0.0, 0.1, 0.0);
    look_at(&mut world.flight, before);
    world.flight.grip = true;
    run(&mut world, 2);
    assert!(holds(&world, Role::Screen));
    world.flight.position.x -= 0.15;
    run(&mut world, 2);
    drop_it(&mut world, &shot);
    run(&mut world, 20);
    let monitor = world.vr.room.pose_of(&home, Role::Screen);
    assert!(screen(&world).distance(before) > 0.1 && world.vr.room.place == Some(home));
    assert!((monitor.at(foot(Role::Screen)).y - foot(Role::Screen).y).abs() < 1e-5);
    assert_eq!(world.vr.room.pose_of(&home, Role::Keys), home);
    wait(&mut world);
    world.flight.position = Vec3::new(0.0, 0.2, 0.1);
    look_at(&mut world.flight, foot(Role::Keys));
    run(&mut world, 2);
    save(&world, "monitor_moved");

    // A click on the lamp turns it off, and one more on.
    world.vr.room.lights[2] = false;
    look_at(&mut world.flight, Vec3::new(-0.317, 0.08, -0.847));
    run(&mut world, 2);
    let on = save(&world, "lamp_on");
    click(&mut world);
    assert!(!world.vr.room.lamp && world.vr.room.renderer.is_lit());
    let off = save(&world, "lamp_off");
    let sum = |image: &image::RgbaImage| image.pixels().map(|p| p[0] as u64).sum::<u64>();
    assert!(sum(&off) * 11 < sum(&on) * 10, "{} {}", sum(&off), sum(&on));
    click(&mut world);
    assert!(world.vr.room.lamp);
    world.vr.room.lights[2] = true;
    // A click on the light in the window turns it off, and one more on.
    look_at(&mut world.flight, Vec3::new(-1.35, 0.42, -1.04));
    run(&mut world, 2);
    click(&mut world);
    assert_eq!(world.vr.room.lights, [true, false, false]);
    save(&world, "night_light_off");
    click(&mut world);
    assert!(world.vr.room.lights[2]);
    // A click on the bed seats one there with the wall lamp on, and one on the desk takes one back.
    world.flight.position += DESK_EYES;
    let before = world.flight.position;
    look_at(&mut world.flight, Vec3::new(-1.6, -0.64, 1.2));
    run(&mut world, 2);
    click(&mut world);
    run(&mut world, 2);
    let eyes = world.vr.room.shapes.reading.as_ref().unwrap().eyes;
    assert!(world.vr.room.seated && world.vr.room.lights[1]);
    assert!(world.flight.position.distance(eyes) < 0.3, "{}", world.flight.position);
    save(&world, "reading");
    look_at(&mut world.flight, Vec3::new(-0.6, -0.8, -0.5));
    run(&mut world, 2);
    save(&world, "desk_from_reading");
    click(&mut world);
    run(&mut world, 2);
    assert!(!world.vr.room.seated);
    assert!(world.flight.position.distance(before) < 1e-3, "{}", world.flight.position);
    world.vr.room.lights[1] = false;
    *left(&mut world, Role::Screen) = None;
    run(&mut world, 2);
    wait(&mut world);
    world.flight.position = place.at(Vec3::new(0.0, -0.05, -0.25));

    // Its keys go down, one for each hand.
    let key = |world: &World, code| {
        let keys = world.vr.room.renderer.keys();
        let i = keys.iter().position(|key| key.code == code).unwrap();
        (i, keys[i].pose.at(Vec3::Y * 0.012))
    };
    let (space, at) = key(&world, libretro::RETROK_SPACE);
    look_at(&mut world.flight, at);
    run(&mut world, 2);
    let keyboard = world.vr.room.index(Role::Keys);
    let part = render::PointedPart::Key(space);
    assert_eq!(world.vr.room.renderer.pointed_part, Some((keyboard, part)));
    assert_eq!(world.vr.room.renderer.pointed, None);
    save(&world, "key_pointed");
    world.flight.select = true;
    run(&mut world, 15);
    assert_eq!(world.vr.controls.keys, [Some(space), None]);
    assert!(world.app.player.input.keys_down.contains_key(&libretro::RETROK_SPACE));
    assert!(world.app.player.ui.emulator_keys);
    assert_eq!(world.vr.room.renderer.depth(space), 0.004);
    save(&world, "key_down");
    // It stays with the hand that pressed it.
    let (lock, at) = key(&world, libretro::RETROK_CAPSLOCK);
    look_at(&mut world.flight, at);
    run(&mut world, 2);
    assert_eq!(world.vr.controls.keys, [Some(space), None]);
    world.flight.select = false;
    run(&mut world, 30);
    assert!(world.app.player.input.keys_down.is_empty());
    assert_eq!(world.vr.room.renderer.depth(space), 0.0);
    // Shift lock stays halfway.
    click(&mut world);
    run(&mut world, 30);
    assert_eq!(world.vr.room.renderer.depth(lock), 0.004 / 2.0);
    // Typed ones move too.
    world.app.key(KeyCode::KeyG, None, true);
    run(&mut world, 15);
    let (g, _) = key(&world, libretro::RETROK_g);
    assert_eq!(world.vr.room.renderer.depth(g), 0.004);
    save(&world, "typed");
    world.app.key(KeyCode::KeyG, None, false);
    assert!(!world.vr.room.mixed);
}

/// Needs a GPU.
#[test]
#[ignore]
fn a_finger_touches_the_phone_and_the_keys_only() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    let mut app = VrApp::new(vec![
        Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt"),
    ], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    for _ in 0..5 {
        world.frame(&shot.view, PERIOD).unwrap();
    }
    show_phone(&mut world);
    world.frame(&shot.view, PERIOD).unwrap();
    let place = world.vr.room.place.unwrap();
    let step = |world: &mut World, tip: Option<Vec3>| {
        let hand = Hand {
            tip,
            ..Default::default()
        };
        let actions = Actions {
            hands: [hand, Hand::default()],
            seconds: 0.02,
            ..Default::default()
        };
        let World {
            app,
            vr: VrSession { room, controls, input, .. },
            ..
        } = world;
        assert!(app.controls(room, controls, input, &actions).is_empty());
        controls.finger.as_ref().map(|finger| finger.pos)
    };
    let phone = world.vr.room.panel(&place, Screen::Ui);
    let over = |x: f32, y: f32, height: f32| {
        Some(phone.at(Vec2::new(x, y)) + phone.rotation * Vec3::Z * height)
    };

    // From behind, and from beside, it is no touch.
    assert_eq!(step(&mut world, over(0.5, 0.5, -0.01)), None);
    assert_eq!(step(&mut world, over(1.2, 0.5, 0.01)), None);
    assert_eq!(step(&mut world, over(1.2, 0.5, -0.01)), None);
    assert_eq!(step(&mut world, over(0.5, 0.5, -0.01)), None);
    // A tap stays where it came down.
    assert_eq!(step(&mut world, over(0.5, 0.5, 0.01)), None);
    let down = step(&mut world, over(0.5, 0.5, -0.01));
    assert!(down.is_some());
    // Also when it goes in at a slant, and it is over on the way back.
    assert_eq!(step(&mut world, over(0.65, 0.55, -0.02)), down);
    assert_eq!(step(&mut world, over(0.66, 0.55, -0.015)), down);
    assert_eq!(step(&mut world, over(0.65, 0.55, -0.01)), None);
    assert_eq!(step(&mut world, over(0.65, 0.55, -0.02)), None);
    // It is where the glass was, not where the finger was seen next.
    step(&mut world, over(0.4, 0.5, 0.01));
    let slanted = step(&mut world, over(0.6, 0.5, -0.01)).unwrap();
    assert!((slanted.0 - down.unwrap().0).abs() < 1.0);
    // A swipe starts from there, and goes along to the edge.
    assert_eq!(step(&mut world, over(0.5, 0.7, -0.02)), Some(slanted));
    let swiped = step(&mut world, over(0.5, 0.8, -0.02)).unwrap();
    assert!((swiped.1 - down.unwrap().1 - 0.1 * UI_PIXELS.1 as f64).abs() < 1.0);
    assert_eq!(step(&mut world, over(0.5, 1.1, -0.02)), None);
    assert_eq!(step(&mut world, over(0.5, 0.8, -0.02)), None);
    step(&mut world, over(0.5, 0.5, 0.01));
    assert!(step(&mut world, over(0.5, 0.5, -0.01)).is_some());
    assert_eq!(step(&mut world, over(0.5, 0.5, 0.02)), None);
    // Out of sight it lets go.
    assert!(step(&mut world, over(0.5, 0.5, -0.01)).is_some());
    assert_eq!(step(&mut world, None), None);
    assert_eq!(step(&mut world, over(0.5, 0.5, -0.01)), None);
    step(&mut world, None);

    let (key, top) = {
        let keys = world.vr.room.renderer.keys();
        let key = keys
            .iter()
            .position(|key| key.code == libretro::RETROK_h)
            .unwrap();
        let pose = keys[key].pose;
        let height = keys[key].height(pose.position);
        let top = pose.position - pose.rotation * Vec3::Y * height;
        (key, move |height: f32| {
            Some(place.at(top + pose.rotation * Vec3::Y * height))
        })
    };
    step(&mut world, top(-0.002));
    assert_eq!(world.vr.controls.keys, [None; 2]);
    step(&mut world, top(0.01));
    step(&mut world, top(-0.002));
    assert_eq!(world.vr.controls.keys, [Some(key), None]);
    step(&mut world, top(LIFT / 2.0));
    assert_eq!(world.vr.controls.keys, [Some(key), None]);
    step(&mut world, top(0.01));
    assert_eq!(world.vr.controls.keys, [None; 2]);
    step(&mut world, top(-0.002));
    step(&mut world, None);
    assert_eq!(world.vr.controls.keys, [None; 2]);
    // A hand shows in front of the phone, and not behind it.
    let corners = [(-1.0, -1.0), (1.0, -1.0), (0.0, 1.0)];
    let vertices = corners.map(|(x, y)| hands::Vertex {
        position: Vec3::new(x, y, 0.0) * 0.03,
        normal: Vec3::Z,
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    });
    let mesh = hands::Mesh {
        rest: [Pose::IDENTITY; hands::JOINTS],
        vertices: vertices.into(),
        indices: vec![0, 1, 2],
    };
    world.vr.room.renderer.set_hand(&world.device, 0, mesh);
    world.flight.position = phone.at(Vec2::splat(0.5)) + phone.rotation * Vec3::Z * 0.3;
    look_at(&mut world.flight, phone.center);
    let shoot = |world: &mut World, height: Option<f32>| {
        let joint = height.map(|height| Pose {
            position: over(0.5, 0.5, height).unwrap(),
            rotation: phone.rotation,
            scale: 1.0,
        });
        let joints = [joint.map(|joint| [joint; hands::JOINTS]), None];
        let head = world.flight.head();
        let aspect = SIZE.0 as f32 / SIZE.1 as f32;
        let eye = render::View {
            position: head.position,
            rotation: head.rotation,
            tan: [-TAN_UP * aspect, TAN_UP * aspect, TAN_UP, -TAN_UP],
        };
        let poses = world.vr.room.poses(&place);
        let World { vr: VrSession { room, .. }, device, .. } = world;
        room.renderer.move_hands(&device.queue, &place, joints);
        room.renderer.draw(device, &[eye], &place, &poses, false, true).unwrap();
        let image = read(room.renderer.targets().next().unwrap().image.texture(), device);
        *image.get_pixel(SIZE.0 / 2 + 15, SIZE.1 / 2 + 25)
    };
    let without = shoot(&mut world, None);
    assert_ne!(shoot(&mut world, Some(0.02)), without);
    assert_eq!(shoot(&mut world, Some(-0.03)), without);

    let room = &world.vr.room;
    assert!(room.things.values().iter().all(|thing| thing.pose.is_none() || thing.object.role == Role::Ui));
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn what_is_let_go_falls_stacks_goes_back_or_is_gone() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local");
    crate::paths::set_local_dir(local.clone());
    let download = dir.path().join("eod");
    std::fs::create_dir(&download).unwrap();
    let images = [1, 2, 3, 4, 5, 6].map(|side| download.join(format!("side{side}.d64")));
    images.iter().for_each(|path| std::fs::write(path, vec![0; 174848]).unwrap());
    let release = EmuFile {
        platforms: Box::new(["C64"]),
        ..EmuFile::new("Edge of Disgrace", download.clone())
    };
    let made = crate::disks::save(&release, &download, &images).unwrap();
    let all = || crate::disks::all(&Place::Desk.dir(&local));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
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
            image.save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
        image
    };
    run(&mut world, 10);
    let place = world.vr.room.place.unwrap();
    let at = |world: &World, thing: ThingId| world.vr.room.pose(&place, thing);
    let find = |world: &World, id: &str| {
        let ids: Vec<_> = world.vr.room.things.values().iter().map(|thing| thing.object.id.as_str()).collect();
        world.vr.room.things.find(|thing| thing.object.id == id).unwrap_or_else(|| panic!("no {id}: {ids:?}"))
    };
    let floppy = |world: &World, first: usize| find(world, &format!("made-{}", made[first / 2].name));
    let hand = Vec3::new(0.0, 0.3, 0.4);
    let grip = |world: &mut World, thing: ThingId| {
        let middle = at(world, thing).at(world.vr.room.things[thing].object.bounds().middle());
        world.flight.position = middle + hand;
        look_at(&mut world.flight, middle);
        run(world, 2);
        assert_eq!(world.vr.room.renderer.pointed, Some(thing));
        world.flight.grip = true;
        run(world, 2);
        assert_eq!(held(world), Some(thing));
        assert_eq!(world.vr.room.renderer.pointed, None);
        middle
    };
    let carry = |world: &mut World, thing: ThingId, to: Vec3| {
        grip(world, thing);
        bring(world, &shot, thing, to);
        run(world, 2);
        drop_it(world, &shot);
    };
    let thick = 0.0016;
    let height = |world: &World, thing: ThingId| at(world, thing).position.y - scene::DESK;
    let near = |a: f32, b: f32| (a - b).abs() < 2e-4;

    // They start in a stack.
    let [a, b, c] = [0, 2, 4].map(|first| floppy(&world, first));
    for (i, thing) in [a, b, c].into_iter().enumerate() {
        assert!(near(height(&world, thing), i as f32 * thick), "{}", height(&world, thing));
    }

    // Close to the keyboard, one still goes on another whichever way it is turned.
    let was = [a, b].map(|thing| world.vr.room.things[thing].pose);
    let under = Vec3::new(-0.275, scene::DESK, -0.6);
    world.vr.room.things[a].pose = Some(Pose { position: under, ..Pose::IDENTITY });
    for angle in 0..24 {
        let turned = Pose {
            position: under + Vec3::new(-0.01, 0.1, 0.01),
            rotation: Quat::from_rotation_y((angle as f32 * 15.0).to_radians()),
            scale: 1.0,
        };
        let (center, at) = world.vr.room.spot(&place, b, &turned).unwrap();
        assert!(center.distance(Vec2::new(under.x, under.z)) < 1e-3, "{angle}: {center}");
        assert!(near(at.position.y, scene::DESK + thick), "{angle}: {at:?}");
    }
    for (thing, pose) in [a, b].into_iter().zip(was) {
        world.vr.room.things[thing].pose = pose;
    }

    // And over the edge, with its middle still on the desk.
    let edge = world.vr.room.shapes.table().max.z;
    let over = Pose { position: Vec3::new(-0.45, scene::DESK + 0.1, edge - 0.005), ..Pose::IDENTITY };
    let (center, _) = world.vr.room.spot(&place, b, &over).unwrap();
    assert!((center.y - (edge + 0.05 - 0.13335 / 2.0)).abs() < 2e-3, "{center} {edge}");

    // What is pointed at lights up.
    world.flight.position = at(&world, c).position + hand;
    let position = world.flight.position;
    let top = at(&world, c).position;
    look_at(&mut world.flight, top);
    run(&mut world, 3);
    assert_eq!(world.vr.room.renderer.pointed, Some(c));
    let lit = save(&world, "drop_pointed");
    // The same view without it.
    world.vr.room.renderer.pointed = None;
    let sum = |image: &image::RgbaImage| image.pixels().map(|p| p[2] as u64).sum::<u64>();
    let eye = render::View {
        position,
        rotation: Quat::from_euler(glam::EulerRot::YXZ, world.flight.yaw, world.flight.pitch, 0.0),
        tan: [-TAN_UP * 1.6, TAN_UP * 1.6, TAN_UP, -TAN_UP],
    };
    let poses = world.vr.room.poses(&place);
    let bright = |world: &mut World, pointed: Option<ThingId>| {
        let World { vr: VrSession { room, .. }, device, .. } = world;
        room.renderer.pointed = pointed;
        room.renderer.draw(device, std::slice::from_ref(&eye), &place, &poses, false, true).unwrap();
        sum(&read(room.renderer.targets().next().unwrap().image.texture(), device))
    };
    let (dark, light) = (bright(&mut world, None), bright(&mut world, Some(c)));
    assert!(light > dark + dark / 100 && sum(&lit) > 0, "{dark} {light}");

    // Off the stack, it falls to the desk.
    let free = Vec3::new(-0.15, scene::DESK + 0.15, -0.555);
    let home = at(&world, a).position;
    // The ray only gets to the top one, so this one goes without a hand.
    world.vr.room.lift(&place, b);
    let position = Vec3::new(-0.25, scene::DESK + 0.2, -0.75);
    world.vr.room.things[b].pose = Some(Pose { position, ..Pose::IDENTITY });
    world.vr.room.let_go(b, true);
    world.flight.position = position + hand;
    look_at(&mut world.flight, position);
    run(&mut world, 2);
    let falling = height(&world, b);
    assert!(falling > 0.02, "{falling}");
    save(&world, "drop_falling");
    run(&mut world, 25);
    assert!(near(height(&world, b), 0.0) && near(height(&world, c), thick));
    // On the stack again, not quite over it.
    carry(&mut world, b, home + Vec3::new(0.04, 0.1, -0.03));
    run(&mut world, 25);
    let on = at(&world, b).position;
    assert!(near(on.x, home.x) && near(on.z, home.z) && near(on.y, home.y + 2.0 * thick), "{on}");
    save(&world, "drop_stacked");

    // A joystick on the keyboard goes beside it, upright, and one beside the desk to where it was.
    let stick = find(&world, "tac2");
    let aim = |world: &mut World, thing: ThingId, to: Vec3| {
        grip(world, thing);
        run(world, 20);
        world.flight.grip = false;
        run(world, 1);
        world.flight.grip = true;
        run(world, 5);
        assert!(world.vr.room.renderer.ghosts.is_empty());
        world.flight.position = to + hand;
        look_at(&mut world.flight, to);
        run(world, 30);
    };
    aim(&mut world, stick, free);
    save(&world, "aim_joystick");
    let ghost = world.vr.room.renderer.ghosts[0];
    assert_eq!(ghost.0, stick);
    // Its stick turns that.
    world.flight.select = true;
    world.flight.stick.x = 0.2;
    run(&mut world, 1);
    assert_eq!(world.app.pad, [false; 5]);
    let turned = world.vr.room.renderer.ghosts[0].1;
    assert!(turned.rotation.angle_between(ghost.1.rotation) > 0.1);
    world.flight.select = false;
    world.flight.grip = false;
    run(&mut world, 25);
    assert!(held(&world).is_none() && world.vr.room.renderer.ghosts.is_empty());
    assert!(at(&world, stick).is_near(&turned));
    let lies = at(&world, stick);
    let middle = lies.position;
    assert!(near(lies.position.y, scene::DESK) && (lies.rotation * Vec3::Y).y > 0.9999);
    let print = |world: &World, thing: ThingId| world.vr.room.footprint(&place, thing);
    for i in world.vr.room.things.ids().collect::<Vec<_>>() {
        if i != stick && world.vr.room.is_solid(i) {
            assert!(!print(&world, stick).overlaps(&print(&world, i)), "{}", world.vr.room.things[i].object.id);
        }
    }
    save(&world, "drop_beside");
    // Aimed at nothing it stays in the hand, and the next grip has it go back.
    aim(&mut world, stick, middle + Vec3::new(0.0, 0.0, 1.0));
    assert!(world.vr.room.renderer.ghosts.is_empty());
    world.flight.grip = false;
    run(&mut world, 2);
    assert!(world.vr.controls.carried[0].is_some());
    drop_it(&mut world, &shot);
    run(&mut world, 25);
    assert!(at(&world, stick).is_near(&lies), "{:?}", at(&world, stick));

    // So does a floppy let go beside the desk, or before it is in the hand.
    let count = world.vr.room.things.len();
    let lay = at(&world, b);
    carry(&mut world, b, home + Vec3::new(0.0, 0.2, 1.0));
    run(&mut world, 25);
    assert!(at(&world, b).is_near(&lay), "{:?}", at(&world, b));
    grip(&mut world, b);
    drop_it(&mut world, &shot);
    run(&mut world, 25);
    assert!(at(&world, b).is_near(&lay), "{:?}", at(&world, b));
    // Far under it, one is gone, now and at the next start.
    let under = Vec3::new(home.x, scene::DESK - 0.4, home.z + 1.0);
    carry(&mut world, b, under);
    assert_eq!(world.vr.room.things.len(), count - 1);
    run(&mut world, 5);
    save(&world, "drop_gone");
    assert_eq!(all().iter().map(|disk| disk.number.unwrap()).collect::<Vec<_>>(), [1, 3]);

    // The drive still has the right one.
    let drive = find(&world, "1541");
    let c = floppy(&world, 4);
    let zone = world.vr.room.things[drive].object.zone.as_ref().unwrap();
    let mouth = zone.pose(&at(&world, drive), 0.0, false).position;
    // Aimed at anywhere.
    let middle = at(&world, drive).at(world.vr.room.things[drive].object.bounds().middle());
    grip(&mut world, c);
    run(&mut world, 20);
    world.flight.position = middle + hand;
    look_at(&mut world.flight, middle);
    world.flight.stick.y = 1.0;
    run(&mut world, 30);
    save(&world, "aim_drive");
    let reach = world.vr.controls.carried[0].as_ref().unwrap().reach;
    assert!(reach.out && reach.target.unwrap().zone == Some((drive, false)));
    assert!(world.vr.room.renderer.ghosts.is_empty());
    world.flight.grip = false;
    run(&mut world, 1);
    let a = floppy(&world, 0);
    run(&mut world, 60);
    assert_eq!(world.vr.room.things[drive].slot.locked(), Some(c));
    carry(&mut world, a, under);
    let c = floppy(&world, 4);
    assert_eq!(world.vr.room.things[drive].slot.locked(), Some(c));
    assert_eq!(world.vr.room.things[c].inside, Some(drive));
    // The left hand takes the joystick from the right one, then that has it back.
    grip(&mut world, stick);
    run(&mut world, 20);
    world.flight.grip = false;
    run(&mut world, 1);
    let step = |world: &mut World, hands: [(Vec3, bool); 2], frames: u32| {
        for _ in 0..frames {
            let mut actions = world.flight.actions(0.02);
            for (hand, (at, grip)) in actions.hands.iter_mut().zip(hands) {
                *hand = Hand {
                    aim: Some(Pose { position: at, ..Pose::IDENTITY }),
                    palm: Some(at),
                    grip,
                    tracked: true,
                    ..Hand::default()
                };
            }
            let World { app, vr: VrSession { room, controls, input, .. }, .. } = world;
            app.controls(room, controls, input, &actions);
        }
    };
    let right = Vec3::new(0.1, 0.0, 0.3);
    let far = Vec3::new(-1.0, 0.5, 0.8);
    let near_it = right + Vec3::new(-0.13, 0.0, 0.05);
    step(&mut world, [(right, false), (far, false)], 20);
    // Not from afar.
    step(&mut world, [(right, false), (far, true)], 2);
    assert!(world.vr.controls.carried[0].is_some());
    step(&mut world, [(right, false), (near_it, false)], 2);
    step(&mut world, [(right, false), (near_it, true)], 20);
    assert!(world.vr.controls.carried[0].is_none());
    assert_eq!(world.vr.controls.carried[1].as_ref().map(|carried| carried.thing), Some(stick));
    assert!(world.vr.room.things[stick].fall.is_none());
    let held = at(&world, stick).position;
    assert!(held.x > near_it.x && held.distance(near_it) < 0.12, "{held}");
    step(&mut world, [(near_it + Vec3::X * 0.12, false), (near_it, false)], 2);
    step(&mut world, [(near_it + Vec3::X * 0.12, true), (near_it, false)], 20);
    assert!(world.vr.controls.carried[0].is_some() && world.vr.controls.carried[1].is_none());
    step(&mut world, [(right, false), (far, false)], 2);

    let place_at = |to: Vec3| {
        let from = to + hand;
        let mut fly = Flight { position: from, ..Default::default() };
        look_at(&mut fly, to);
        fly.head()
    };
    let two = |world: &mut World, left: Hand, stick: Vec2, aims: bool, frames: u32| {
        for _ in 0..frames {
            let mut actions = world.flight.actions(0.02);
            let aim = Pose { position: right, rotation: Quat::from_rotation_x(-0.45), scale: 1.0 };
            actions.hands[0] = Hand {
                aim: Some(aim),
                palm: Some(right),
                tracked: true,
                grip: aims,
                stick,
                ..Hand::default()
            };
            actions.hands[1] = left;
            let World { app, vr: VrSession { room, controls, input, .. }, .. } = &mut *world;
            app.controls(room, controls, input, &actions);
        }
    };
    let left = |aim: Pose| Hand { aim: Some(aim), palm: Some(aim.position), tracked: true, ..Hand::default() };
    show_phone(&mut world);
    let phone = world.vr.room.panel(&place, Screen::Ui);
    let front = Pose {
        position: phone.center + phone.rotation * Vec3::Z * 0.2,
        rotation: phone.rotation,
        scale: 1.0,
    };
    // The left hand is on the stick meanwhile, and plays too.
    two(&mut world, left(front), Vec2::ZERO, false, 25);
    assert!(world.vr.controls.active == 0 && world.vr.room.renderer.pointed.is_none());
    assert_eq!(world.vr.controls.grips[1], Some((hands::Grip::Stick, 1.0)));
    two(&mut world, Hand { select: true, stick: Vec2::X, ..left(front) }, Vec2::Y, false, 1);
    assert!(world.vr.controls.held.is_none() && world.vr.controls.turn == 0.0);
    assert_eq!(world.app.pad, [true, false, false, true, true]);
    assert!(!world.vr.controls.space);
    two(&mut world, Hand { clicks: [true, false], ..left(front) }, Vec2::ZERO, false, 1);
    assert_eq!(world.app.pad, [false, false, false, false, true]);
    two(&mut world, Hand { clicks: [false, true], ..left(front) }, Vec2::ZERO, false, 1);
    assert!(world.vr.controls.space && world.app.pad == [false; 5]);
    two(&mut world, left(front), Vec2::ZERO, false, 1);
    assert!(!world.vr.controls.space);
    // Its stick turns what the right one aims.
    two(&mut world, left(front), Vec2::ZERO, true, 30);
    let ghost = world.vr.room.renderer.ghosts[0].1;
    two(&mut world, Hand { stick: Vec2::X, ..left(front) }, Vec2::ZERO, true, 10);
    let turned = world.vr.room.renderer.ghosts[0].1;
    assert!((turned.rotation.angle_between(ghost.rotation) - 0.3).abs() < 0.02);
    assert_eq!(world.vr.controls.turn, 0.0);
    // Or it would be put there now.
    world.vr.controls.carried[0].as_mut().unwrap().reach.target = None;
    world.vr.controls.put_back(&mut world.vr.room);
    run(&mut world, 25);
    // With a floppy in the right hand the left one works all else: the phone, the monitor, another floppy.
    let second = |world: &mut World| {
        let lines = ["Second"].map(String::from);
        let paper = LabelType::Blank;
        let made = Made::new(made::Kind::Floppy35, [0; 3], paper, [0; 3], crate::FONT, &lines).unwrap();
        world.vr.room.add(&world.device, &made).unwrap();
        last(&world)
    };
    let (a, own) = (second(&mut world), second(&mut world));
    grip(&mut world, own);
    world.flight.grip = false;
    two(&mut world, left(front), Vec2::ZERO, false, 2);
    assert_eq!(world.vr.controls.active, 1);
    two(&mut world, Hand { select: true, ..left(front) }, Vec2::ZERO, false, 1);
    assert!(world.vr.controls.held == Some(Screen::Ui));
    two(&mut world, left(front), Vec2::ZERO, false, 1);
    assert!(world.vr.controls.held.is_none());
    // It carries at a distance, and has a thing of its own.
    let screen = world.vr.room.index(Role::Screen);
    let monitor = place_at(at(&world, screen).at(world.vr.room.things[screen].object.bounds().middle()));
    two(&mut world, left(monitor), Vec2::ZERO, false, 2);
    assert!(world.vr.controls.carried[0].is_some());
    two(&mut world, Hand { grip: true, ..left(monitor) }, Vec2::ZERO, false, 2);
    assert_eq!(world.vr.controls.grab.as_ref().map(|own| own.thing), Some(screen));
    two(&mut world, left(monitor), Vec2::ZERO, false, 2);
    // Also when the controller goes idle.
    two(&mut world, Hand::default(), Vec2::ZERO, false, 5);
    two(&mut world, left(monitor), Vec2::ZERO, false, 2);
    assert!(world.vr.controls.grab.is_some());
    two(&mut world, Hand { grip: true, ..left(monitor) }, Vec2::ZERO, false, 2);
    two(&mut world, left(monitor), Vec2::ZERO, false, 30);
    assert!(world.vr.controls.grab.is_none());
    let disk = place_at(at(&world, a).at(world.vr.room.things[a].object.bounds().middle()));
    two(&mut world, left(disk), Vec2::ZERO, false, 2);
    two(&mut world, Hand { grip: true, ..left(disk) }, Vec2::ZERO, false, 5);
    let both = |world: &World| world.vr.controls.carried.each_ref().map(|c| c.as_ref().map(|c| c.thing));
    assert_eq!(both(&world), [Some(own), Some(a)]);
    // It stays where it is while the controller is idle, also when that was with the grip held.
    two(&mut world, left(disk), Vec2::ZERO, false, 20);
    let pushed = |x: f32, y: f32| Hand { grip: true, stick: Vec2::new(x, y), ..left(disk) };
    let there = at(&world, a);
    for hand in [Hand::default(), pushed(0.0, 0.0), Hand::default()] {
        two(&mut world, hand, Vec2::ZERO, false, 2);
        assert_eq!(both(&world), [Some(own), Some(a)]);
        assert!(at(&world, a).is_near(&there));
    }
    two(&mut world, left(disk), Vec2::ZERO, false, 2);
    assert_eq!(both(&world), [Some(own), Some(a)]);
    // Its stick sends it out, and turns it then.
    let aims = |world: &World| world.vr.controls.carried[1].as_ref().unwrap().aims;
    let turned = world.vr.controls.carried[1].as_ref().unwrap().turn;
    assert!(!aims(&world));
    two(&mut world, pushed(0.0, 0.9), Vec2::ZERO, false, 2);
    two(&mut world, pushed(0.9, 0.0), Vec2::ZERO, false, 5);
    assert!(aims(&world) && world.vr.controls.carried[1].as_ref().unwrap().turn > turned + 0.1);
    two(&mut world, pushed(0.0, -0.9), Vec2::ZERO, false, 2);
    assert!(!aims(&world));
    two(&mut world, left(disk), Vec2::ZERO, false, 1);
    assert_eq!(both(&world), [Some(own), None]);
    world.vr.controls.put_back(&mut world.vr.room);
    run(&mut world, 25);

    // The hand that puts something down is the one that points then, and not the idle one.
    grip(&mut world, own);
    world.flight.grip = false;
    two(&mut world, left(monitor), Vec2::ZERO, false, 20);
    assert!(world.vr.controls.carried[0].is_some() && world.vr.controls.active == 1);
    two(&mut world, left(monitor), Vec2::ZERO, true, 2);
    two(&mut world, left(monitor), Vec2::ZERO, false, 5);
    assert!(world.vr.controls.carried[0].is_none() && world.vr.controls.active == 0);
    // The first grip of the other one gets it the beam, and the next takes what that is on.
    two(&mut world, Hand { grip: true, ..left(monitor) }, Vec2::ZERO, false, 2);
    assert!(world.vr.controls.active == 1 && world.vr.controls.grab.is_none());
    assert_eq!(world.vr.room.renderer.pointed, Some(screen));
    two(&mut world, left(monitor), Vec2::ZERO, false, 2);
    two(&mut world, Hand { grip: true, ..left(monitor) }, Vec2::ZERO, false, 2);
    assert_eq!(world.vr.controls.grab.as_ref().map(|own| own.thing), Some(screen));
    world.vr.controls.put_back(&mut world.vr.room);
    run(&mut world, 60);

    // Let out, by the free hand, it stays at the mouth, until the drive is taken away.
    grip(&mut world, own);
    let lock = zone.lock.as_ref().unwrap().hit;
    let latch = at(&world, drive).at((lock.min + lock.max) / 2.0);
    let mut fly = Flight { position: latch + Vec3::new(0.05, 0.15, 0.4), ..Default::default() };
    look_at(&mut fly, latch);
    fly.select = true;
    let mut actions = world.flight.actions(0.02);
    actions.hands[1] = fly.actions(0.02).hands[0];
    let World { app, vr: VrSession { room, controls, input, .. }, .. } = &mut world;
    app.controls(room, controls, input, &actions);
    world.vr.controls.put_back(&mut world.vr.room);
    world.flight.grip = false;
    run(&mut world, 60);
    assert!(at(&world, c).position.distance(mouth) < 1e-3);
    world.vr.room.destroy(own);
    world.vr.room.destroy(a);
    run(&mut world, 1);
    grip(&mut world, drive);
    drop_it(&mut world, &shot);
    run(&mut world, 25);
    assert!(near(height(&world, c), 0.0), "{}", height(&world, c));

    // Create has all of them again, and the last one takes the files along.
    ask(&mut world, UiRequest::Create(release));
    run(&mut world, 60);
    for (i, first) in [0, 2, 4].into_iter().enumerate() {
        assert!(height(&world, floppy(&world, first)) < 3.0 * thick, "{i}");
    }
    for (i, first) in [0, 2, 4].into_iter().enumerate() {
        assert_eq!(all().len(), 3 - i);
        let thing = floppy(&world, first);
        world.vr.room.destroy(thing);
    }
    assert!(all().is_empty());
    run(&mut world, 3);
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_hand_closes_around_what_is_in_it() {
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
    run(&mut world, 3);
    let place = world.vr.room.place.unwrap();
    let mut things = vec![("joystick", world.vr.room.index(Role::Joystick))];
    for (name, kind) in [("floppy525", made::Kind::Floppy525), ("floppy35", made::Kind::Floppy35)] {
        let lines = ["Edge of Disgrace"].map(String::from);
        let made = Made::new(kind, [40; 3], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
        world.vr.room.add(&world.device, &made).unwrap();
        let thing = last(&world);
        world.vr.room.things[thing].pose = Some(Pose {
            position: Vec3::new(-0.6 + 0.2 * things.len() as f32, scene::DESK, -0.5),
            ..world.vr.room.things[thing].object.start()
        });
        things.push((name, thing));
    }
    let free = |world: &World| world.vr.controls.joints[0].unwrap();
    for side in 0..2 {
        world.vr.room.renderer.set_hand(&world.device, side, hands::Mesh::plain(side));
    }
    for (name, thing) in things {
        let at = world.vr.room.pose(&place, thing).at(world.vr.room.things[thing].object.bounds().middle());
        world.flight.position = at + Vec3::new(0.0, 0.3, 0.4);
        look_at(&mut world.flight, at);
        run(&mut world, 2);
        world.flight.grip = true;
        run(&mut world, 25);
        assert_eq!(held(&world), Some(thing), "{name}");
        assert!(world.vr.controls.grips[0].is_some_and(|(_, part)| part == 1.0));
        // Up in the air, seen from all sides by the same hand.
        let hand = Pose { position: Vec3::new(0.2, 0.0, 0.2), ..Pose::IDENTITY };
        let grab = world.vr.controls.carried[0].as_ref().unwrap().grab;
        world.vr.room.things[thing].pose = Some(grab.follow(&hand));
        let (grip, _) = world.vr.controls.grips[0].unwrap();
        for side in 0..2 {
            let shape = *world.vr.room.renderer.hand_shape(side).unwrap();
            let joints = grip.joints(&shape, side);
            let mut held = grab;
            if side == 1 {
                let object = world.vr.room.things[thing].object;
                held = grip.grab(object, &world.vr.room.pose(&place, thing), 1);
            }
            let held = held.follow(&hand);
            world.vr.room.things[thing].pose = Some(held);
            let mut drawn = [None; 2];
            drawn[side] = Some(joints.map(|joint| hand.put(&joint)));
            let poses = world.vr.room.poses(&place);
            let World { vr: VrSession { room, .. }, device, .. } = &mut world;
            room.renderer.move_hands(&device.queue, &place, drawn);
            for (view, from) in [
                ("eye", Vec3::new(-0.05, 0.28, 0.28)),
                ("left", Vec3::new(-0.38, 0.08, 0.0)),
                ("right", Vec3::new(0.38, 0.08, 0.0)),
                ("under", Vec3::new(0.05, -0.33, 0.15)),
            ] {
                let mut fly = Flight { position: hand.position + from, ..Default::default() };
                look_at(&mut fly, hand.position + Vec3::new(0.0, 0.02, -0.05));
                let eye = render::View {
                    position: fly.position,
                    rotation: fly.head().rotation,
                    tan: [-0.56, 0.56, 0.35, -0.35],
                };
                room.renderer.draw(device, &[eye], &place, &poses, false, true).unwrap();
                let image = read(room.renderer.targets().next().unwrap().image.texture(), device);
                if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                    image.save(Path::new(&dir).join(format!("hand_{name}_{side}_{view}.png"))).unwrap();
                }
            }
        }
        drop_it(&mut world, &shot);
        run(&mut world, 25);
        assert!(world.vr.controls.grips[0].is_none());
        assert!(free(&world).iter().all(|joint| joint.position.is_finite()));
    }
}

/// Needs a GPU.
#[test]
#[ignore]
fn a_gamepad_puts_the_joystick_in_the_hands() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    world.frame(&shot.view, PERIOD).unwrap();
    let place = world.vr.room.place.unwrap();
    let step = |world: &mut World, hands: [Hand; 2], frames: u32| {
        for _ in 0..frames {
            let actions = Actions { hands, head: Some(Pose::IDENTITY), seconds: 0.02, ..Default::default() };
            let World { app, vr: VrSession { room, controls, input, .. }, .. } = &mut *world;
            app.controls(room, controls, input, &actions);
        }
    };
    let palms = [Vec3::new(0.1, -0.3, -0.3), Vec3::new(-0.1, -0.3, -0.3)];
    // The controllers lie on the desk.
    let lying = Pose { position: Vec3::new(0.5, -0.4, -0.6), ..Pose::IDENTITY };
    let bare = palms.map(|palm| Hand {
        aim: Some(lying),
        palm: Some(lying.position),
        tracked: true,
        away: true,
        bare: Some(palm),
        ..Hand::default()
    });
    step(&mut world, bare, 3);
    assert!(!holds(&world, Role::Joystick) && !world.app.player.live);
    world.app.gamepad.button(96, true);
    step(&mut world, bare, 30);
    assert!(holds(&world, Role::Joystick) && world.app.player.live);
    assert_eq!(world.app.joypad, 1);
    let at = |world: &World| world.vr.room.pose_of(&place, Role::Joystick).position;
    let held = at(&world);
    assert!(held.distance(palms[0]) < 0.2, "{held}");
    // It stays while the hands are not seen, and in them until a grip.
    step(&mut world, bare.map(|hand| Hand { bare: None, ..hand }), 5);
    assert!(at(&world).distance(held) < 1e-3);
    world.app.gamepad.button(96, false);
    step(&mut world, bare, 5);
    assert!(holds(&world, Role::Joystick) && world.app.joypad == 0);
    // Not by the one that picks the controller up.
    let taken = |grip| palms.map(|palm| {
        let aim = Some(Pose { position: palm, ..Pose::IDENTITY });
        Hand { aim, palm: Some(palm), tracked: true, grip, ..Hand::default() }
    });
    step(&mut world, taken(true), 3);
    step(&mut world, taken(false), 3);
    assert!(holds(&world, Role::Joystick));
    step(&mut world, taken(true), 3);
    step(&mut world, taken(false), 3);
    assert!(!holds(&world, Role::Joystick) && !world.app.player.live);
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_hand_goes_to_the_mouse_and_back() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    world.vr.room.renderer.set_hand(&world.device, 0, hands::Mesh::plain(0));
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    run(&mut world, 3);
    let place = world.vr.room.place.unwrap();
    let mouse = |world: &World| world.vr.room.pose_of(&place, Role::Mouse);
    let palm = |world: &World| world.vr.controls.joints[0].unwrap()[0].position;
    let start = mouse(&world);
    world.flight.position = start.position + Vec3::new(-0.1, 0.25, 0.3);
    look_at(&mut world.flight, start.at(Vec3::Y * 0.015));
    run(&mut world, 2);
    let free = palm(&world);
    assert!(free.distance(start.position) > 0.15);
    world.flight.select = true;
    run(&mut world, 25);
    world.flight.look(60.0, 20.0);
    run(&mut world, 2);
    let slid = mouse(&world);
    assert!(slid.position.distance(start.position) > 0.01);
    assert!(palm(&world).distance(slid.position) < 0.1);

    let joystick = world.vr.room.pose_of(&place, Role::Joystick);
    let things = [
        ("mouse", hands::Grip::Mouse, slid),
        ("buttons", hands::Grip::Buttons, joystick),
        ("stick", hands::Grip::Stick, joystick),
    ];
    for (side, (name, grip, on)) in (0..2).flat_map(|side| things.map(|thing| (side, thing))) {
        world.vr.room.renderer.set_hand(&world.device, side, hands::Mesh::plain(side));
        let shape = *world.vr.room.renderer.hand_shape(side).unwrap();
        let mut drawn = [None; 2];
        drawn[side] = Some(grip.joints(&shape, side).map(|joint| on.put(&joint)));
        let poses = world.vr.room.poses(&place);
        let World { vr: VrSession { room, .. }, device, .. } = &mut world;
        room.renderer.move_hands(&device.queue, &place, drawn);
        for (view, from) in [
            ("eye", Vec3::new(-0.05, 0.25, 0.25)),
            ("top", Vec3::new(0.0, 0.33, 0.02)),
            ("left", Vec3::new(-0.3, 0.06, 0.0)),
            ("right", Vec3::new(0.3, 0.06, 0.0)),
            ("front", Vec3::new(0.05, 0.12, -0.28)),
        ] {
            let mut fly = Flight { position: on.position + from, ..Default::default() };
            look_at(&mut fly, on.position + Vec3::new(0.0, if name == "stick" { 0.08 } else { 0.02 }, 0.02));
            let eye = render::View {
                position: fly.position,
                rotation: fly.head().rotation,
                tan: [-0.56, 0.56, 0.35, -0.35],
            };
            room.renderer.draw(device, &[eye], &place, &poses, false, true).unwrap();
            let image = read(room.renderer.targets().next().unwrap().image.texture(), device);
            if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                image.save(Path::new(&dir).join(format!("{name}_{side}_{view}.png"))).unwrap();
            }
        }
    }

    world.flight.select = false;
    run(&mut world, 25);
    assert!(world.vr.controls.grips[0].is_none());
    assert!(palm(&world).distance(slid.position) > 0.15);
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn the_grip_moves_things_and_the_stick_projects_them() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("project_{name}.png"))).unwrap();
        }
    };
    world.frame(&shot.view, PERIOD).unwrap();
    let lines = ["Second"].map(String::from);
    let made = Made::new(made::Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
    world.vr.room.add(&world.device, &made).unwrap();
    let floppy = last(&world);
    let place = world.vr.room.place.unwrap();
    let at = |world: &World, thing: ThingId| world.vr.room.pose(&place, thing);
    let middle = |world: &World, thing: ThingId| {
        at(world, thing).at(world.vr.room.things[thing].object.bounds().middle())
    };
    // A hand 40 cm from `to`, pointing at it.
    let towards = |to: Vec3| {
        let mut fly = Flight { position: to + Vec3::new(0.0, 0.3, 0.4), ..Default::default() };
        look_at(&mut fly, to);
        fly.head()
    };
    let with = |aim: Pose| Hand { aim: Some(aim), palm: Some(aim.position), tracked: true, ..Hand::default() };
    let step = |world: &mut World, right: Hand, left: Hand, frames: u32| {
        for _ in 0..frames {
            let actions = Actions { hands: [right, left], ..world.flight.actions(0.02) };
            let World { app, vr: VrSession { room, controls, input, .. }, .. } = &mut *world;
            app.controls(room, controls, input, &actions);
            room.advance_falls(0.02);
        }
    };
    // As above, with the right hand alone.
    let does = |world: &mut World, aim: Pose, grip: bool, stick: Vec2, frames: u32| {
        step(world, Hand { grip, stick, ..with(aim) }, Hand::default(), frames);
    };
    let ghosts = |world: &World| world.vr.room.renderer.ghosts.clone();
    let same = |a: &Pose, b: &Pose| {
        a.position.distance(b.position) < 2e-3 && a.rotation.angle_between(b.rotation) < 0.02
    };
    let take = |world: &mut World, thing: ThingId, frames: u32| {
        let aim = towards(middle(world, thing));
        does(world, aim, false, Vec2::ZERO, 2);
        does(world, aim, true, Vec2::ZERO, frames);
        assert_eq!(held(world), Some(thing));
        aim
    };
    let up = Pose { position: Vec3::new(0.0, 0.3, 0.8), rotation: Quat::from_rotation_x(1.0), scale: 1.0 };
    let free = Vec3::new(-0.15, scene::DESK, -0.555);
    let far = Pose { position: Vec3::new(-0.1, 0.1, 0.5), ..towards(free) };
    let far = {
        let mut fly = Flight { position: far.position, ..Default::default() };
        look_at(&mut fly, free);
        fly.head()
    };

    // Held for long, it is let go with the grip. A click takes it for good, without a ghost, and the
    // end of the next press lets it go.
    let home = at(&world, floppy);
    take(&mut world, floppy, 20);
    does(&mut world, up, false, Vec2::ZERO, 1);
    assert!(held(&world).is_none());
    does(&mut world, up, false, Vec2::ZERO, 40);
    assert!(same(&at(&world, floppy), &home));
    let aim = take(&mut world, floppy, 10);
    assert!(ghosts(&world).is_empty());
    does(&mut world, aim, false, Vec2::ZERO, 40);
    assert_eq!(held(&world), Some(floppy));

    // Beside the desk, a ghost is where one points, or where it was.
    does(&mut world, up, false, Vec2::ZERO, 2);
    assert!(same(&ghosts(&world)[0].1, &home), "{:?} {home:?}", ghosts(&world));
    does(&mut world, far, false, Vec2::ZERO, 2);
    let ghost = ghosts(&world)[0].1;
    assert!(ghost.position.with_y(0.0).distance(free.with_y(0.0)) < 0.2, "{ghost:?}");
    // Its stick turns that.
    does(&mut world, far, false, Vec2::X, 10);
    does(&mut world, far, false, Vec2::ZERO, 1);
    let turned = ghosts(&world)[0].1;
    assert!((turned.rotation.angle_between(ghost.rotation) - 0.3).abs() < 0.02);
    let ghost = turned;
    // The other hand's stick still turns the view.
    let other = Pose { position: Vec3::new(-0.6, 0.3, 0.8), ..up };
    step(&mut world, with(far), Hand { stick: Vec2::X, ..with(other) }, 1);
    assert!(world.vr.controls.turn != 0.0);
    world.vr.controls.turn = 0.0;
    step(&mut world, with(far), with(other), 1);
    // Far under the desk it would be gone, which has none.
    let under = Pose { position: Vec3::new(0.0, scene::DESK - 0.5, 0.8), ..up };
    does(&mut world, under, false, Vec2::ZERO, 2);
    assert!(ghosts(&world).is_empty());
    does(&mut world, far, false, Vec2::ZERO, 2);
    does(&mut world, far, true, Vec2::ZERO, 20);
    assert_eq!(held(&world), Some(floppy));
    does(&mut world, far, false, Vec2::ZERO, 40);
    assert!(held(&world).is_none() && same(&at(&world, floppy), &ghost));
    // None over the desk.
    let aim = take(&mut world, floppy, 20);
    let over = Pose { position: free + Vec3::Y * 0.25, ..aim };
    does(&mut world, over, true, Vec2::ZERO, 20);
    assert!(ghosts(&world).is_empty());

    // The stick sends it out, where it lies still, turns it and brings it back.
    does(&mut world, far, true, Vec2::Y, 1);
    does(&mut world, far, true, Vec2::ZERO, 40);
    let out = at(&world, floppy);
    assert!((out.position.y - scene::DESK).abs() < 1e-3 && ghosts(&world).is_empty());
    does(&mut world, far, true, Vec2::ZERO, 40);
    assert!(at(&world, floppy).is_near(&out));
    does(&mut world, far, true, Vec2::X, 10);
    does(&mut world, far, true, Vec2::ZERO, 2);
    let turned = at(&world, floppy);
    assert!((turned.rotation.angle_between(out.rotation) - 0.3).abs() < 0.02);
    does(&mut world, up, true, Vec2::ZERO, 40);
    assert!(at(&world, floppy).position.distance(up.position) < 0.3);
    does(&mut world, far, true, Vec2::ZERO, 40);
    assert!((at(&world, floppy).position.y - scene::DESK).abs() < 1e-3);
    does(&mut world, far, true, Vec2::NEG_Y, 1);
    does(&mut world, far, true, Vec2::ZERO, 40);
    assert!(at(&world, floppy).position.distance(far.position) < 0.3);
    does(&mut world, far, true, Vec2::Y, 40);
    let out = at(&world, floppy);
    does(&mut world, far, false, Vec2::ZERO, 40);
    assert!(held(&world).is_none() && same(&at(&world, floppy), &out));

    // It takes more to leave a stack and a drive than to get there.
    let goal = |world: &World, to: Vec3, last: Option<Goal>| {
        let from = Vec3::new(to.x, 0.3, to.z + 0.02);
        let held = at(world, floppy);
        world.vr.room.target(&place, floppy, &held, 0.0, Ray::new(from, (to - from).normalize()), last).unwrap()
    };
    let made = Made::new(made::Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], crate::FONT, &lines).unwrap();
    world.vr.room.add(&world.device, &made).unwrap();
    let under = last(&world);
    let below = Pose { position: Vec3::new(-0.52, scene::DESK, -0.6), ..Pose::IDENTITY };
    world.vr.room.things[under].pose = Some(below);
    let beside = |x: f32| below.position + Vec3::X * x;
    let on = goal(&world, beside(0.0), None);
    assert!(on.stack.is_some());
    let edge = (0..40).map(|i| i as f32 * 0.005).find(|&x| goal(&world, beside(x), None).stack.is_none()).unwrap();
    assert!(goal(&world, beside(edge + 0.02), Some(on)).stack.is_some());
    assert!(goal(&world, beside(edge + 0.05), Some(on)).stack.is_none());
    world.vr.room.destroy(under);
    let drive = world.vr.room.things.find(|thing| thing.object.id == "1541").unwrap();
    let side = |x: f32| at(&world, drive).at(Vec3::new(-0.1 - x, 0.0, 0.05)).with_y(scene::DESK);
    let into = world.vr.room.drive_goal(&place, floppy, drive, &at(&world, floppy)).unwrap();
    assert!(goal(&world, side(0.02), None).zone.is_none());
    assert!(goal(&world, side(0.02), Some(into)).zone.is_some());
    assert!(goal(&world, side(0.07), Some(into)).zone.is_none());

    // So does what is held at a distance, and it goes back to where it was taken.
    for role in [Role::Mouse, Role::Screen, Role::Keys] {
        let thing = world.vr.room.index(role);
        let start = at(&world, thing);
        take(&mut world, thing, 20);
        does(&mut world, up, true, Vec2::ZERO, 2);
        world.flight.position = Vec3::new(0.0, 0.1, 0.6);
        look_at(&mut world.flight, scene::SCREEN_CENTER);
        let ghost = ghosts(&world)[0];
        assert!(ghost.0 == thing && same(&ghost.1, &start), "{role:?} {ghost:?} {start:?}");
        does(&mut world, up, false, Vec2::ZERO, 60);
        assert!(held(&world).is_none() && same(&at(&world, thing), &start), "{role:?}");
        take(&mut world, thing, 20);
        does(&mut world, far, true, Vec2::Y, 1);
        does(&mut world, far, true, Vec2::ZERO, 60);
        let out = at(&world, thing);
        assert!(world.vr.controls.grab.as_ref().unwrap().reach.out, "{role:?}");
        assert!((out.position.y - start.position.y).abs() < 2e-3, "{role:?} {out:?} {start:?}");
        does(&mut world, far, false, Vec2::ZERO, 60);
        assert!(held(&world).is_none() && same(&at(&world, thing), &out), "{role:?}");
        world.vr.room.things[thing].pose = Some(start);
        world.vr.room.things[thing].fall = None;
    }

    // The phone comes into the hand, and lies on the desk with its screen up when it is put there.
    show_phone(&mut world);
    let phone = world.vr.room.index(Role::Ui);
    take(&mut world, phone, 40);
    assert!(world.vr.controls.carried[0].is_some());
    does(&mut world, far, true, Vec2::ZERO, 20);
    assert!(at(&world, phone).position.distance(far.position) < 0.3);
    does(&mut world, far, true, Vec2::Y, 1);
    does(&mut world, far, true, Vec2::ZERO, 40);
    let out = at(&world, phone);
    does(&mut world, far, false, Vec2::ZERO, 60);
    let lies = at(&world, phone);
    assert!(held(&world).is_none() && same(&lies, &out));
    assert!((lies.rotation * Vec3::Y).y > 0.999 && (lies.position.y - scene::DESK - 0.0112).abs() < 1e-3);
    world.vr.room.reset(phone);
    assert_eq!(world.vr.room.drawer_of(phone), Some(0));

    // The joystick stays in the hand, and its stick does not send it out.
    let joystick = world.vr.room.index(Role::Joystick);
    take(&mut world, joystick, 40);
    does(&mut world, far, true, Vec2::Y, 5);
    does(&mut world, far, false, Vec2::Y, 5);
    assert!(held(&world) == Some(joystick) && ghosts(&world).is_empty());
    assert!(at(&world, joystick).position.distance(far.position) < 0.3);
    does(&mut world, far, true, Vec2::ZERO, 20);
    let ghost = ghosts(&world)[0].1;
    does(&mut world, far, false, Vec2::ZERO, 60);
    assert!(held(&world).is_none() && same(&at(&world, joystick), &ghost));

    // What is behind the joystick is taken past it, and that itself from a little beside it.
    let base = at(&world, joystick);
    let over = |x: f32, y: f32| base.at(Vec3::new(x, y, 0.0));
    let nearest = |world: &World, point: Vec3| {
        let from = point + base.rotation * Vec3::new(0.0, 0.0, 0.3);
        let hit = world.vr.room.nearest(&place, None, GRIP_MARGIN, Ray::new(from, base.rotation * Vec3::NEG_Z));
        hit.map(|(thing, _)| thing)
    };
    let behind = Pose { position: base.at(Vec3::Z * -0.2), ..base };
    let mouse = world.vr.room.index(Role::Mouse);
    let was = std::mem::replace(&mut world.vr.room.things[mouse].pose, Some(Pose { position: behind.position + Vec3::Y * 0.05, ..behind }));
    assert_eq!(nearest(&world, over(0.0, 0.065)), Some(joystick));
    assert_eq!(nearest(&world, over(0.02, 0.065)), Some(mouse));
    world.vr.room.things[mouse].pose = Some(Pose { position: Vec3::X * 3.0, ..behind });
    assert_eq!(nearest(&world, over(0.02, 0.065)), Some(joystick));
    world.vr.room.things[mouse].pose = was;

    // Pictures of the monitor beside the desk, and of it where it is sent.
    let screen = world.vr.room.index(Role::Screen);
    let screen_middle = middle(&world, screen);
    world.flight.position = screen_middle + Vec3::new(0.0, 0.2, 0.9);
    look_at(&mut world.flight, screen_middle);
    let frames = |world: &mut World, count: u32| {
        for _ in 0..count {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    frames(&mut world, 3);
    world.flight.grip = true;
    frames(&mut world, 20);
    assert_eq!(held(&world), Some(screen));
    world.flight.position += Vec3::Z * 0.6;
    frames(&mut world, 5);
    assert_eq!(ghosts(&world).len(), 1);
    save(&world, "ghost");
    world.flight.stick.y = 1.0;
    frames(&mut world, 25);
    assert!(ghosts(&world).is_empty());
    save(&world, "out");
    world.flight.grip = false;
    frames(&mut world, 40);
    assert!(held(&world).is_none());
    save(&world, "done");
}

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn the_stick_sizes_the_picture_of_each_monitor() {
    let mut settings = crate::settings::get();
    (settings.mixed_reality, settings.monitor) = (false, Monitor::Commodore);
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let (device, shot) = device().expect("no GPU");
    let mut app = VrApp::new(vec![], None);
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
            shot.read(&world.device).save(Path::new(&dir).join(format!("size_{name}.png"))).unwrap();
        }
    };
    let push = |world: &mut World, by: Vec2| {
        world.flight.stick = by;
        run(world, 1);
        run(world, 2);
    };
    world.app.player.picked = true;
    world.app.player.load(EmuFile {
        path: FileSource::Path(Path::new(env!("DEMARC_ROOT")).join("testdata/c64/quantum.prg")),
        ..Default::default()
    });
    for _ in 0..100 {
        run(&mut world, 10);
        if world.vr.room.picture {
            break;
        }
    }
    assert!(world.vr.room.picture);
    let place = world.vr.room.place.unwrap();
    world.flight.position = place.at(scene::SCREEN_CENTER + Vec3::Z * 0.4);
    look_at(&mut world.flight, place.at(scene::SCREEN_CENTER));
    run(&mut world, 200);
    save(&world, "fits");
    assert_eq!(icon(&mut world), Some(Icon::Resize));
    look_at(&mut world.flight, place.at(scene::SCREEN_CENTER + Vec3::Y * (scene::SCREEN_SIZE.y / 2.0 + 0.02)));
    run(&mut world, 2);
    save(&world, "frame");
    assert_eq!(icon(&mut world), Some(Icon::Monitor));
    look_at(&mut world.flight, place.at(scene::SCREEN_CENTER));
    run(&mut world, 2);
    let yaw = world.flight.yaw;

    push(&mut world, Vec2::new(0.8, 0.0));
    push(&mut world, Vec2::new(0.0, 1.2));
    let (x, y) = world.vr.room.picture_stretch();
    assert!((x - 1.2).abs() < 1e-3 && (y - 1.3).abs() < 1e-3, "{x} {y}");
    assert_eq!(world.flight.yaw, yaw);
    save(&world, "cropped");

    // Another monitor has its own.
    settings.monitor = Monitor::Cm14;
    crate::settings::set(settings);
    run(&mut world, 5);
    assert_eq!(world.vr.room.picture_stretch(), (1.0, 1.0));
    push(&mut world, Vec2::new(-0.8, 0.0));
    push(&mut world, Vec2::new(0.0, -0.8));
    save(&world, "borders");
    settings.monitor = Monitor::Commodore;
    crate::settings::set(settings);
    run(&mut world, 5);
    assert_eq!(world.vr.room.picture_stretch(), (x, y));

    world.vr.room.sizes.clear();
    world.vr.room.first_place(world.flight.head());
    assert_eq!(world.vr.room.picture_stretch(), (x, y));
    assert_eq!(world.vr.room.sizes.len(), 2);

    // Beside the monitor the stick turns the view, also when that gets the beam to it.
    world.flight.yaw += 1.2;
    run(&mut world, 2);
    push(&mut world, Vec2::new(0.8, 0.0));
    assert_eq!(world.vr.room.picture_stretch(), (x, y));
}

/// Needs a GPU. The mouse, the joystick and the bed have their icons, and the phone has none.
#[test]
#[ignore]
fn the_beam_shows_what_a_click_does() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(Vec::new(), None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    for _ in 0..5 {
        world.frame(&shot.view, PERIOD).unwrap();
    }
    let place = world.vr.room.place.unwrap();
    let middle = |world: &World, role| {
        let i = world.vr.room.index(role);
        world.vr.room.pose(&place, i).at(world.vr.room.things[i].object.bounds().middle())
    };
    let shapes = world.vr.room.shapes;
    let reading = shapes.reading.as_ref().unwrap();
    let night = place.at(shapes.lights[3].hit.as_ref().unwrap().middle());
    world.vr.room.lights = [true, false, true];
    show_phone(&mut world);
    let cases = [
        ("light", night, Some(Icon::LightOff)),
        ("mouse", middle(&world, Role::Mouse), Some(Icon::Mouse)),
        ("joystick", middle(&world, Role::Joystick), Some(Icon::Joystick)),
        ("phone", middle(&world, Role::Ui), None),
        ("bed", place.at(reading.hit.middle()), Some(Icon::GoTo)),
    ];
    for (name, at, wanted) in cases {
        world.flight.position = at + if name == "bed" { Vec3::new(0.0, 0.8, 0.3) } else { Vec3::new(0.0, 0.35, 0.2) };
        look_at(&mut world.flight, at);
        for _ in 0..3 {
            world.frame(&shot.view, PERIOD).unwrap();
        }
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("icon_{name}.png"))).unwrap();
        }
        assert_eq!(icon(&mut world), wanted, "{name}");
        if name == "light" {
            world.vr.room.lights[2] = false;
            assert_eq!(icon(&mut world), Some(Icon::LightOn));
        }
    }
}
