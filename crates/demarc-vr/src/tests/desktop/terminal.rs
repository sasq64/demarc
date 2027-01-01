//! The terminal.

use super::*;

/// Needs a GPU, and in `MINIMARC_SSH` a server, as user@host:port, that takes the key in
/// `$XDG_CONFIG_HOME/demarc/ssh`. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_terminal_on_the_monitor() {
    let Ok(target) = std::env::var("MINIMARC_SSH") else { return };
    let (device, shot) = device().expect("no GPU");
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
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
            shot.read(&world.device).save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    };
    run(&mut world, 25);
    let close_to = |world: &mut World, screen, away: f32| {
        let place = world.vr.room.place.unwrap();
        let panel = world.vr.room.panel(&place, screen);
        world.flight.position = panel.center + panel.rotation * Vec3::Z * away;
        look_at(&mut world.flight, panel.center);
    };
    world.app.pages.open_ssh();
    show_phone(&mut world);
    close_to(&mut world, Screen::Ui, 0.14);
    run(&mut world, 5);
    save(&world, "ssh_page");
    world.app.ssh_request(SshRequest::Connect {
        target: target.parse().unwrap(),
        password: String::new(),
        floats: false,
    });
    run(&mut world, 60);
    save(&world, "ssh_unknown");
    world.app.ssh_request(SshRequest::Trust);
    run(&mut world, 60);
    assert!(world.app.terminal.is_some() && world.app.pages.ssh_open && !world.app.pages.has_ssh());
    for c in "ls --color=always /; tput setaf 3; echo åäö ┌─┐ '~|' ➜ ❯ ✗; printf '\\ue0a0 \\ue0b0 \\uf303 \\uf120'\n".chars() {
        let (code, text) = if c == '\n' { (Some(KeyCode::Enter), None) } else { (None, Some(c)) };
        let key = Key::Unidentified(winit::keyboard::NativeKey::Unidentified);
        let World { app, vr: VrSession { input, .. }, .. } = &mut world;
        input.press(app, code, &key, text, Default::default(), true, false);
    }
    run(&mut world, 40);
    close_to(&mut world, Screen::Emulator, 0.8);
    run(&mut world, 5);
    save(&world, "ssh_far");
    close_to(&mut world, Screen::Emulator, 0.25);
    run(&mut world, 5);
    save(&world, "ssh_near");
    let key = Key::Unidentified(winit::keyboard::NativeKey::Unidentified);
    let World { app, vr: VrSession { input, .. }, .. } = &mut world;
    input.press(app, Some(KeyCode::KeyD), &key, None, egui::Modifiers::CTRL, true, false);
    run(&mut world, 40);
    assert!(world.app.terminal.is_none() && !world.app.pages.ssh_open);
}

/// As `a_terminal_on_the_monitor`.
#[test]
#[ignore]
fn a_terminal_in_a_window_beside_a_demo() {
    let Ok(target) = std::env::var("MINIMARC_SSH") else { return };
    let (device, shot) = device().expect("no GPU");
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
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
            shot.read(&world.device).save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    };
    let press = |world: &mut World, code: KeyCode, text: Option<char>, down: bool| {
        let key = Key::Unidentified(winit::keyboard::NativeKey::Unidentified);
        let World { app, vr: VrSession { input, .. }, .. } = world;
        input.press(app, Some(code), &key, text, Default::default(), down, false);
    };
    run(&mut world, 10);
    world.app.player.load(EmuFile {
        path: FileSource::Path(Path::new(env!("DEMARC_ROOT")).join("testdata/c64/quantum.prg")),
        ..Default::default()
    });
    run(&mut world, 150);
    assert!(world.app.player.core.is_some());
    world.app.player.ui.emulator_keys = true;
    // Still down when the window opens.
    press(&mut world, KeyCode::KeyA, Some('a'), true);
    assert!(!world.app.player.input.pressed.is_empty());
    world.app.ssh_request(SshRequest::Connect {
        target: target.parse().unwrap(),
        password: String::new(),
        floats: true,
    });
    run(&mut world, 40);
    world.app.ssh_request(SshRequest::Trust);
    run(&mut world, 60);
    assert!(world.app.terminal.is_some(), "no terminal");
    assert!(world.app.player.core.is_some(), "no demo");
    assert!(world.app.player.input.pressed.is_empty());

    for c in "ls --color=always -la /\n".chars() {
        let (code, text) = if c == '\n' { (KeyCode::Enter, None) } else { (KeyCode::KeyA, Some(c)) };
        press(&mut world, code, text, true);
        assert!(world.app.player.input.pressed.is_empty(), "the emulator got {c}");
        press(&mut world, code, text, false);
    }
    run(&mut world, 40);
    let panel = world.vr.room.window().unwrap();
    look_at(&mut world.flight, panel.center.lerp(Vec3::new(0.0, -0.1, -0.8), 0.5));
    run(&mut world, 5);
    save(&world, "window_seat");
    world.flight.position = panel.center + panel.rotation * Vec3::Z * 0.4;
    look_at(&mut world.flight, panel.center);
    run(&mut world, 5);
    save(&world, "window_near");

    // A click on the phone has the keys go there, and one on the window back.
    world.app.player.ui.emulator_keys = false;
    world.flight.select = true;
    run(&mut world, 2);
    world.flight.select = false;
    run(&mut world, 2);
    assert!(world.app.player.ui.emulator_keys && !world.app.player.ui.soft_keyboard);
    // The trigger pulled up it asks for the system's keyboard.
    world.flight.select = true;
    run(&mut world, 2);
    look_at(&mut world.flight, panel.at(Vec2::new(0.5, 0.2)));
    run(&mut world, 2);
    world.flight.select = false;
    run(&mut world, 2);
    assert!(world.app.player.ui.soft_keyboard);

    // One grip takes it, and the next one leaves it there.
    let grip = |world: &mut World| {
        world.flight.grip = true;
        run(world, 2);
        world.flight.grip = false;
        run(world, 2);
    };
    grip(&mut world);
    world.flight.position += Vec3::new(-0.3, 0.0, 0.1);
    run(&mut world, 3);
    grip(&mut world);
    let moved = world.vr.room.window().unwrap();
    assert!(moved.center.distance(panel.center) > 0.2);
    let to_head = (world.flight.position - moved.center).normalize();
    assert!((moved.rotation * Vec3::Z).dot(to_head) > 0.99);
    world.flight.position += Vec3::new(0.3, 0.0, 0.0);
    run(&mut world, 3);
    assert_eq!(world.vr.room.window().unwrap().center, moved.center);
    // Held for long, it is let go with the grip.
    look_at(&mut world.flight, moved.center);
    run(&mut world, 2);
    world.flight.grip = true;
    run(&mut world, 20);
    assert!(world.vr.controls.window.is_some());
    world.flight.grip = false;
    run(&mut world, 1);
    assert!(world.vr.controls.window.is_none());

    // Another demo does not close it.
    world.app.player.stop();
    assert!(world.app.terminal.is_some());
    world.app.ssh_request(SshRequest::Disconnect);
    run(&mut world, 3);
    assert!(world.app.terminal.is_none() && world.vr.room.window().is_none());
}
