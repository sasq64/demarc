//! What is drawn, and how it is lit.

use super::*;

/// As the last one, of the drawn room, with how long it takes.
#[test]
#[ignore]
fn the_drawn_room_from_all_sides() {
    let (device, _) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    let objects = objects::chosen(settings.monitor, settings.keyboard);
    let started = Instant::now();
    let mut renderer = Renderer::new(&device, Location::Room, false, objects.clone()).unwrap();
    println!("loaded in {:?}", started.elapsed());
    let place = Pose::IDENTITY;
    let poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
    let views = [
        ("seat", Vec3::ZERO, Vec3::new(0.0, -0.3, -0.8)),
        ("bookcase", Vec3::ZERO, Vec3::new(-2.0, -0.1, -0.7)),
        ("tape", Vec3::ZERO, Vec3::new(0.44, -0.35, -1.0)),
        (
            "lamp",
            Vec3::new(0.2, 0.0, -0.4),
            Vec3::new(-0.4, -0.3, -1.0),
        ),
        (
            "desk",
            Vec3::new(0.1, 0.35, -0.1),
            Vec3::new(0.0, -0.45, -0.8),
        ),
        (
            "window",
            Vec3::new(-0.8, 0.2, 0.2),
            Vec3::new(-1.35, 0.25, -1.24),
        ),
        ("bed", Vec3::new(0.4, 0.4, -0.8), Vec3::new(-1.8, -0.7, 1.4)),
        (
            "door",
            Vec3::new(-1.0, 0.2, -0.6),
            Vec3::new(0.2, -0.2, 2.36),
        ),
        (
            "above",
            Vec3::new(0.6, 1.0, 2.2),
            Vec3::new(-0.7, -0.6, -0.6),
        ),
        ("left", Vec3::new(0.3, 0.3, 0.6), Vec3::new(-2.2, 0.3, 0.6)),
        ("right", Vec3::new(-1.2, 0.3, 0.3), Vec3::new(0.8, 0.3, 0.3)),
        ("rug", Vec3::new(0.2, 0.3, 0.2), Vec3::new(-1.0, -0.5, 1.7)),
    ];
    let blue = Vec3::new(0.2, 0.3, 0.9);
    let lights = [
        ("dark", Vec3::ZERO, 1.0, [true; 3]),
        ("lit", blue, 1.0, [true; 3]),
        ("night", Vec3::ZERO, 0.0, [true, false, false]),
        ("night_lit", blue, 0.0, [true, false, false]),
        ("reading", Vec3::ZERO, 0.0, [false, true, true]),
    ];
    for (light, patch, level, others) in lights {
        renderer.set_light(&[patch; 12], level);
        renderer.lights = others;
        for (name, from, to) in views {
            let mut flight = Flight {
                position: from,
                ..Default::default()
            };
            look_at(&mut flight, to);
            let up = TAN_UP;
            let side = up * SIZE.0 as f32 / SIZE.1 as f32;
            let view = render::View {
                position: from,
                rotation: Quat::from_euler(glam::EulerRot::YXZ, flight.yaw, flight.pitch, 0.0),
                tan: [-side, side, up, -up],
            };
            let started = Instant::now();
            const FRAMES: u32 = 50;
            for _ in 0..FRAMES {
                renderer
                    .draw(
                        &device,
                        std::slice::from_ref(&view),
                        &place,
                        &poses,
                        false,
                        true,
                    )
                    .unwrap();
            }
            let cpu = started.elapsed() / FRAMES;
            device
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            println!(
                "{name}: {cpu:?} of the CPU, {:?} in all",
                started.elapsed() / FRAMES
            );
            let target = renderer.targets().next().unwrap();
            let image = read(target.image.texture(), &device);
            if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                image
                    .save(Path::new(&dir).join(format!("room_{name}_{light}.png")))
                    .unwrap();
            }
            // It fills the view.
            assert!(
                image.pixels().filter(|p| p.0[..3] != [0; 3]).count() > 400_000,
                "{name}"
            );
        }
    }
}

/// Needs a GPU.
#[test]
#[ignore]
fn the_desks_shadows_follow_their_setting() {
    let (device, _) = device().expect("no GPU");
    let usual = crate::settings::Settings { mixed_reality: false, ..Default::default() };
    crate::settings::set(usual);
    let objects = objects::chosen(usual.monitor, usual.keyboard);
    let mut renderer = Renderer::new(&device, Location::Room, false, objects.clone()).unwrap();
    let poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
    let up = TAN_UP;
    let side = up * SIZE.0 as f32 / SIZE.1 as f32;
    let view = render::View {
        position: Vec3::new(0.1, 0.35, -0.1),
        rotation: Quat::from_rotation_x(-0.85),
        tan: [-side, side, up, -up],
    };
    renderer.set_light(&[Vec3::ZERO; 12], 1.0);
    let mut shoot = |fine_shadows: bool| {
        crate::settings::set(crate::settings::Settings { fine_shadows, ..usual });
        let views = std::slice::from_ref(&view);
        for _ in 0..500 {
            renderer.draw(&device, views, &Pose::IDENTITY, &poses, false, false).unwrap();
            if renderer.is_lit() {
                // What is lit in turns.
                for _ in 0..20 {
                    renderer.draw(&device, views, &Pose::IDENTITY, &poses, false, false).unwrap();
                }
                let image = read(renderer.targets().next().unwrap().image.texture(), &device);
                if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                    image.save(Path::new(&dir).join(format!("shadows_{fine_shadows}.png"))).unwrap();
                }
                return image;
            }
            std::thread::sleep(PERIOD);
        }
        panic!("no new light");
    };
    let fine = shoot(true);
    assert!(shoot(false) != fine);
    assert!(shoot(true) == fine);
}

/// Needs a GPU. The render settings while it runs: the picture changes, and comes back.
#[test]
#[ignore]
fn the_render_settings_change_what_is_drawn() {
    use crate::settings::{MSAA, RESOLUTIONS, Shader};
    let (device, _) = device().expect("no GPU");
    let usual = crate::settings::Settings::default();
    let objects = objects::chosen(usual.monitor, usual.keyboard);
    let mut renderer = Renderer::new(&device, Location::Room, false, objects.clone()).unwrap();
    let poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
    let up = TAN_UP;
    let side = up * SIZE.0 as f32 / SIZE.1 as f32;
    let view = render::View {
        position: Vec3::ZERO,
        rotation: Quat::from_rotation_x(-0.35),
        tan: [-side, side, up, -up],
    };
    let mut shoot = |settings: crate::settings::Settings| {
        crate::settings::set(settings);
        renderer.update_quality(&device).unwrap();
        renderer.set_light(&[Vec3::ZERO; 12], 1.0);
        let view = std::slice::from_ref(&view);
        renderer.draw(&device, view, &Pose::IDENTITY, &poses, false, true).unwrap();
        let target = renderer.targets().next().unwrap();
        (target.size == SIZE).then(|| read(target.image.texture(), &device))
    };
    let first = shoot(usual).expect("not the window's size");
    for msaa in MSAA {
        for shader in Shader::ALL {
            let image = shoot(crate::settings::Settings { msaa, shader, ..usual }).unwrap();
            let same = msaa == usual.msaa && shader != Shader::Cheap;
            assert_eq!(image == first, same, "{msaa} {shader:?}");
            assert!(image.pixels().filter(|p| p.0[..3] != [0; 3]).count() > 400_000);
            if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                image.save(Path::new(&dir).join(format!("quality_{msaa}_{shader:?}.png"))).unwrap();
            }
        }
    }
    for resolution in RESOLUTIONS {
        let image = shoot(crate::settings::Settings { resolution, msaa: 1, ..usual });
        assert_eq!(image.is_some(), resolution == usual.resolution);
    }
    assert!(shoot(usual).unwrap() == first);
}

/// Needs a GPU. How long an eye of a headset takes of what fills it from close by, without the room and with it.
#[test]
#[ignore]
fn how_long_the_things_take() {
    let (mut device, _) = device().expect("no GPU");
    device.size = (2184, 2288);
    for mixed in [true, false] {
        let objects = objects::chosen(Monitor::Commodore, Keyboard::C64);
        let mut renderer = Renderer::new(&device, Location::Room, mixed, objects.clone()).unwrap();
        renderer.set_light(&[Vec3::new(0.2, 0.3, 0.9); 12], 1.0);
        let poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
        for (role, from) in [(Role::Keys, Vec3::new(0.0, 0.25, 0.15)), (Role::Screen, Vec3::new(0.0, 0.05, 0.4))] {
            let own = objects.iter().position(|object| object.role == role).unwrap();
            let at = match role {
                Role::Screen => poses[own].at(scene::SCREEN_CENTER),
                _ => poses[own].at(objects[own].bounds().middle()),
            };
            let mut flight = Flight { position: at + from, ..Default::default() };
            look_at(&mut flight, at);
            let view = render::View {
                position: flight.position,
                rotation: Quat::from_euler(glam::EulerRot::YXZ, flight.yaw, flight.pitch, 0.0),
                tan: [-1.0, 1.0, 1.0, -1.0],
            };
            const FRAMES: u32 = 100;
            let mut times: Vec<_> = (0..12)
                .map(|_| {
                    let started = Instant::now();
                    for _ in 0..FRAMES {
                        let view = std::slice::from_ref(&view);
                        renderer.draw(&device, view, &Pose::IDENTITY, &poses, false, true).unwrap();
                    }
                    device.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                    started.elapsed() / FRAMES
                })
                .collect();
            // The clock goes up during the first ones.
            let times = &mut times[4..];
            times.sort();
            println!("{role:?}, mixed {mixed}: {:?}, from {:?} to {:?}", times[4], times[0], times[7]);
        }
    }
}

/// Needs a GPU. With many floppies in the room each frame lights only a few of them again, and in the end all.
#[test]
#[ignore]
fn a_carried_monitor_lights_the_floppies_in_turns() {
    let (device, _) = device().expect("no GPU");
    let objects = objects::chosen(Monitor::Commodore, Keyboard::C64);
    let mut renderer = Renderer::new(&device, Location::Room, false, objects.clone()).unwrap();
    let mut poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
    let made = Made::new(made::Kind::Floppy525, [0; 3], LabelType::Blank, [0; 3], crate::FONT, &[]).unwrap();
    for i in 0..40 {
        let floppy = made.object(i);
        let id = renderer.new_id();
        renderer.add(&device, id, floppy, &made, true).unwrap();
        poses.push(floppy.start());
    }
    let screen = objects.iter().position(|object| object.role == Role::Screen).unwrap();
    let mut draw = |poses: &[Pose]| {
        let started = Instant::now();
        renderer.draw(&device, &[], &Pose::IDENTITY, poses, false, true).unwrap();
        (started.elapsed(), renderer.stale(poses))
    };
    assert_eq!(draw(&poses).1, 0);
    let mut times = Vec::new();
    for _ in 0..20 {
        poses[screen].position.x += 0.01;
        let (time, stale) = draw(&poses);
        times.push(time);
        assert!(stale > 0, "all were lit at once, in {time:?}");
    }
    times.sort();
    println!("{:?}, at most {:?}", times[10], times[19]);
    assert!((0..40).any(|_| draw(&poses).1 == 0));
}

/// Needs a GPU. Each lamp of the computers from close by, on and off, in `MINIMARC_SHOTS`.
#[test]
#[ignore]
fn the_computers_lamps_go_on_and_off() {
    let (device, _) = device().expect("no GPU");
    for (keyboard, id, lamps) in [
        (Keyboard::C64, "c64", &[("LED_Power", 0)][..]),
        (Keyboard::A1200, "a1200", &[("LED_Power", 0), ("LED_Floppy", 3), ("LED_HardDisk", 2)]),
        (Keyboard::A1200, "a1010", &[("Led_Drive", 4)]),
        (Keyboard::Pc, "ps2_55sx", &[("LED_Power", 0), ("LED_Disk", 1)]),
    ] {
        let objects = objects::chosen(Monitor::Commodore, keyboard);
        let mut renderer = Renderer::new(&device, Location::Room, false, objects.clone()).unwrap();
        renderer.set_light(&[Vec3::ZERO; 12], 1.0);
        let mut poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
        if keyboard == Keyboard::Pc {
            poses[objects.iter().position(|object| object.role == Role::Screen).unwrap()].position.y += 0.102;
        }
        let own = objects.iter().position(|object| object.id == id).unwrap();
        let mesh = crate::pack::Mesh::new(objects[own]).unwrap();
        for &(lamp, i) in lamps {
            let part = mesh.parts.iter().find(|part| part.name == lamp).unwrap().range();
            let at = mesh.positions[part.clone()].iter().sum::<Vec3>() / part.len() as f32;
            let at = poses[own].at(at);
            let mut flight = Flight { position: at + if id == "ps2_55sx" || id == "a1010" { Vec3::new(0.0, 0.05, 0.15) } else { Vec3::new(0.0, 0.12, 0.05) }, ..Default::default() };
            look_at(&mut flight, at);
            let side = TAN_UP * SIZE.0 as f32 / SIZE.1 as f32;
            let view = render::View {
                position: flight.position,
                rotation: Quat::from_euler(glam::EulerRot::YXZ, flight.yaw, flight.pitch, 0.0),
                tan: [-side, side, TAN_UP, -TAN_UP],
            };
            let mut shoot = |on: u16| {
                renderer.light_leds(&device.queue, on);
                let view = std::slice::from_ref(&view);
                renderer.draw(&device, view, &Pose::IDENTITY, &poses, false, true).unwrap();
                let image = read(renderer.targets().next().unwrap().image.texture(), &device);
                if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                    let name = format!("led_{}_{lamp}_{on}.png", objects[own].id);
                    image.save(Path::new(&dir).join(name)).unwrap();
                }
                let middle = image.get_pixel(SIZE.0 / 2, SIZE.1 / 2).0;
                middle[..3].iter().map(|c| *c as u32).max().unwrap()
            };
            let (off, on) = (shoot(!(1 << i)), shoot(1 << i));
            assert!(on > off + 40, "{lamp}: {off} {on}");
            assert_eq!(shoot(0), off);
        }
    }
}

/// Needs a GPU. The rec room from its desk and its seats, in `MINIMARC_SHOTS`: with its lights on, and by its
/// television alone, which lights the sofa then.
#[test]
#[ignore]
fn the_rec_room_from_its_seats() {
    use crate::settings::Location;
    let (device, _) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    (settings.mixed_reality, settings.location) = (false, Location::RecRoom);
    crate::settings::set(settings);
    let objects = objects::chosen_at(Location::RecRoom, settings.monitor, settings.keyboard);
    let mut renderer = Renderer::new(&device, Location::RecRoom, false, objects.clone()).unwrap();
    let poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
    let shapes = crate::room::shapes(Location::RecRoom);
    let tv = shapes.tv.as_ref().unwrap().middle;
    let seats: Vec<_> = shapes.seats().map(|seat| seat.eyes).collect();
    let floor = shapes.lights[2].hit.unwrap().middle();
    let views = [
        ("desk", Vec3::ZERO, Vec3::new(0.0, -0.3, -0.8)),
        ("behind", Vec3::ZERO, Vec3::new(2.0, -0.4, 3.0)),
        ("keys", Vec3::new(0.0, -0.1, -0.3), Vec3::new(0.0, -0.45, -0.62)),
        ("sofa", seats[0], tv),
        ("sofa_left", seats[0], floor),
        ("chair", seats[1], Vec3::new(5.0, -0.5, 0.86)),
        ("corner", Vec3::new(6.4, 0.45, -1.0), Vec3::new(1.0, -0.5, 2.8)),
    ];
    let white = Vec3::new(0.8, 0.8, 0.9);
    // The television's light, the floor lamp and the room's; the desk lamp, and the picture's colour.
    let lights = [("lit", [true, false, true], 1.0, white), ("tv", [true, false, false], 0.0, white),
                  ("dark", [true, false, false], 0.0, Vec3::ZERO), ("floor", [true, true, false], 0.0, Vec3::ZERO), ("room", [true, false, true], 0.0, Vec3::ZERO)];
    let mut sums = std::collections::HashMap::new();
    for (light, on, lamp, patch) in lights {
        renderer.lights = on;
        renderer.set_light(&[patch; 12], lamp);
        for (name, from, to) in views {
            let mut flight = Flight { position: from, ..Default::default() };
            look_at(&mut flight, to);
            let up = TAN_UP;
            let side = up * SIZE.0 as f32 / SIZE.1 as f32;
            let view = render::View {
                position: from,
                rotation: Quat::from_euler(glam::EulerRot::YXZ, flight.yaw, flight.pitch, 0.0),
                tan: [-side, side, up, -up],
            };
            // The bodies' light is baked on a thread.
            for _ in 0..30 {
                renderer.draw(&device, std::slice::from_ref(&view), &Pose::IDENTITY, &poses, false, false).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            device.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let image = read(renderer.targets().next().unwrap().image.texture(), &device);
            if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                image.save(Path::new(&dir).join(format!("recroom_{name}_{light}.png"))).unwrap();
            }
            let sum: u64 = image.pixels().map(|p| p.0[..3].iter().map(|&c| c as u64).sum::<u64>()).sum();
            sums.insert((name, light), sum);
        }
    }
    for (name, ..) in views {
        assert!(sums[&(name, "lit")] > 3 * sums[&(name, "dark")], "{name}");
    }
    assert!(sums[&("sofa", "tv")] > 2 * sums[&("sofa", "dark")]);
    assert!(sums[&("sofa_left", "floor")] > 2 * sums[&("sofa_left", "dark")]);
    // The floor lamp alone lights what is on the desk too.
    assert!(sums[&("keys", "floor")] > 2 * sums[&("keys", "dark")]);
}

/// Needs a GPU. The party's hall from each of its seats, in `MINIMARC_SHOTS`.
#[test]
#[ignore]
fn the_party_from_its_seats() {
    use crate::settings::Location;
    let (device, _) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    for location in [Location::Tower, Location::Floor] {
        settings.location = location;
        crate::settings::set(settings);
        let objects = objects::chosen_at(location, settings.monitor, settings.keyboard);
        let started = Instant::now();
        let mut renderer = Renderer::new(&device, location, false, objects.clone()).unwrap();
        println!("{location:?} loaded in {:?}", started.elapsed());
        let poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
        let screen = poses[objects.iter().position(|o| o.role == Role::Screen).unwrap()];
        let screen = screen.at(scene::SCREEN_CENTER);
        let views = [
            ("screen", Vec3::ZERO, screen),
            ("desk", Vec3::new(0.0, 0.1, 0.1), Vec3::new(0.0, -0.45, -0.7)),
            ("left", Vec3::ZERO, Vec3::new(-3.0, -0.6, -1.0)),
            ("right", Vec3::ZERO, Vec3::new(3.0, -0.6, -1.0)),
            ("behind", Vec3::ZERO, Vec3::new(0.5, -0.5, 3.0)),
            ("above", Vec3::new(1.5, 2.5, 3.0), Vec3::new(0.0, -0.5, -1.0)),
            ("near", screen + Vec3::new(4.0, -2.0, 9.0), screen),
        ];
        let lights = [("dark", Vec3::ZERO), ("lit", Vec3::new(0.9, 0.8, 0.6))];
        for (light, patch) in lights {
            renderer.set_light(&[patch; 12], 1.0);
            for (name, from, to) in views {
                let mut flight = Flight {
                    position: from,
                    ..Default::default()
                };
                look_at(&mut flight, to);
                let up = TAN_UP;
                let side = up * SIZE.0 as f32 / SIZE.1 as f32;
                let view = render::View {
                    position: from,
                    rotation: Quat::from_euler(glam::EulerRot::YXZ, flight.yaw, flight.pitch, 0.0),
                    tan: [-side, side, up, -up],
                };
                let view = std::slice::from_ref(&view);
                let started = Instant::now();
                const FRAMES: u32 = 20;
                for _ in 0..FRAMES {
                    renderer
                        .draw(&device, view, &Pose::IDENTITY, &poses, false, light == "dark")
                        .unwrap();
                }
                let wait = wgpu::PollType::wait_indefinitely();
                device.device.poll(wait).unwrap();
                println!("{name}: {:?} a frame", started.elapsed() / FRAMES);
                let target = renderer.targets().next().unwrap();
                let image = read(target.image.texture(), &device);
                if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
                    let file = format!("party_{location:?}_{name}_{light}.png");
                    image.save(Path::new(&dir).join(file)).unwrap();
                }
                assert!(
                    image.pixels().filter(|p| p.0[..3] != [0; 3]).count() > 300_000,
                    "{name}"
                );
            }
        }
    }
}
