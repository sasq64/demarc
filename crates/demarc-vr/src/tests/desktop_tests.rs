use database::emu_file::FileSource;
use super::*;
use crate::player::vr::pages::SshRequest;
use std::path::Path;

use crate::documents::library::LabelType;
use crate::ui::UiRequest;

const SIZE: (u32, u32) = (960, 600);
const PERIOD: Duration = Duration::from_millis(20);

/// Have the UI ask for something in the next frame.
fn ask_page(world: &mut World, request: PageRequest) {
    world.app.pages.requests.push(request);
    world.app.player.redraw();
}

fn ask(world: &mut World, request: UiRequest) {
    world.app.player.ui.request(request);
    world.app.player.redraw();
}

struct Shot {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

fn device() -> Option<(Device, Shot)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
    let (device, queue) = open_device(&adapter).ok()?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SIZE.0,
            height: SIZE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let device = Device {
        device,
        queue,
        size: SIZE,
    };
    Some((device, Shot { texture, view }))
}

impl Shot {
    fn read(&self, device: &Device) -> image::RgbaImage {
        read(&self.texture, device)
    }
}

fn read(texture: &wgpu::Texture, device: &Device) -> image::RgbaImage {
    let size = (SIZE.0 * SIZE.1 * 4) as u64;
    let buffer = device.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE.0 * 4),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    device.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| ());
    device
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    let data = buffer.slice(..).get_mapped_range().unwrap().to_vec();
    image::RgbaImage::from_raw(SIZE.0, SIZE.1, data).unwrap()
}

/// Where a thing was left.
fn left<'a>(world: &'a mut World, role: Role) -> &'a mut Option<Pose> {
    let i = world.vr.room.index(role);
    &mut world.vr.room.things[i].pose
}

fn holds(world: &World, role: Role) -> bool {
    held(world) == Some(world.vr.room.index(role))
}

/// What the desktop's hand has, in it or at a distance.
fn held(world: &World) -> Option<ThingId> {
    let carried = world.vr.controls.carried[0].as_ref().map(|carried| carried.thing);
    carried.or(world.vr.controls.grab.as_ref().map(|own| own.thing))
}

/// The thing that came last.
fn last(world: &World) -> ThingId {
    world.vr.room.things.ids().next_back().unwrap()
}

/// What the keyboard or the monitor stands on, where it starts.
fn foot(role: Role) -> Vec3 {
    let objects = objects::chosen(Monitor::Commodore, Keyboard::C64);
    let object = objects.iter().find(|object| object.role == role);
    object.unwrap().foot(Quat::IDENTITY)
}

/// What the beam's icon would be, from the eyes.
fn icon(world: &mut World) -> Option<Icon> {
    let (mut controls, mut input) = (Controls::default(), Input::new());
    let actions = world.flight.actions(0.0);
    let pointers = world.app.controls(&mut world.vr.room, &mut controls, &mut input, &actions);
    pointers.iter().find_map(|pointer| pointer.icon)
}

fn look_at(flight: &mut Flight, point: Vec3) {
    let to = point - flight.position;
    flight.yaw = (-to.x).atan2(-to.z);
    flight.pitch = to.y.atan2(to.x.hypot(to.z));
}

/// Have the hand drop what it has, whether the grip still holds that or it stuck.
fn drop_it(world: &mut World, shot: &Shot) {
    for grip in [false, true, false] {
        if grip && held(world).is_none() {
            return;
        }
        world.flight.grip = grip;
        world.frame(&shot.view, PERIOD).unwrap();
        std::thread::sleep(PERIOD);
    }
}

/// Fly so that `thing`, which is in the hand, gets to `to`, once it has arrived there.
fn bring(world: &mut World, shot: &Shot, thing: ThingId, to: Vec3) {
    for _ in 0..20 {
        world.frame(&shot.view, PERIOD).unwrap();
        std::thread::sleep(PERIOD);
    }
    assert!(world.vr.controls.carried[0].is_some() && world.vr.room.things[thing].fall.is_none());
    let hand = world.flight.head().at(PALM);
    let grab = world.vr.controls.carried[0].as_ref().unwrap().grab;
    let held = grab.follow(&Pose { position: hand, ..world.flight.head() });
    let middle = held.at(world.vr.room.things[thing].object.bounds().middle());
    world.flight.position += to - middle;
}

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
    let head = std::mem::replace(&mut world.flight.position, phone.at(Vec3::Z * 0.2));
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
    world.flight.position = phone.at(Vec3::new(0.12, 0.06, -0.2));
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
    assert!(room.things.values().iter().all(|thing| thing.pose.is_none()));
}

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
    for (keyboard, lamps) in [
        (Keyboard::C64, &["LED_Power"][..]),
        (Keyboard::A1200, &["LED_Power", "LED_Floppy", "LED_HardDisk"]),
        (Keyboard::Pc, &["LED_Power", "LED_Disk"]),
    ] {
        let objects = objects::chosen(Monitor::Commodore, keyboard);
        let mut renderer = Renderer::new(&device, Location::Room, false, objects.clone()).unwrap();
        renderer.set_light(&[Vec3::ZERO; 12], 1.0);
        let mut poses: Vec<_> = objects.iter().map(|object| object.start()).collect();
        if keyboard == Keyboard::Pc {
            poses[objects.iter().position(|object| object.role == Role::Screen).unwrap()].position.y += 0.102;
        }
        let id = if keyboard == Keyboard::Pc { "ps2_55sx" } else { keyboard.id() };
        let own = objects.iter().position(|object| object.id == id).unwrap();
        let mesh = crate::player::vr::pack::Mesh::new(objects[own]).unwrap();
        for (i, lamp) in lamps.iter().enumerate() {
            let part = mesh.parts.iter().find(|part| part.name == *lamp).unwrap().range();
            let at = mesh.positions[part.clone()].iter().sum::<Vec3>() / part.len() as f32;
            let at = poses[own].at(at);
            let mut flight = Flight { position: at + if keyboard == Keyboard::Pc { Vec3::new(0.0, 0.05, 0.15) } else { Vec3::new(0.0, 0.12, 0.05) }, ..Default::default() };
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
        let around = crate::player::vr::shelf::around(&own, &world.vr.room.things[thing].object.bounds());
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
    let shapes = crate::player::vr::room::shapes(Location::Room);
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
        crate::player::vr::shelf::around(&at, &bounds).min.y - top.max.y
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

fn disk(name: &str, file: EmuFile, image: &str) -> Disk {
    Disk {
        name: name.into(),
        base: name.into(),
        image: image.into(),
        file: EmuFile { path: FileSource::Path(image.into()), ..file },
        look: 0x0301_0200,
        label: None,
        number: None,
        id: String::new(),
        count: 1,
    }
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
        assert_eq!(zone.takes, world.vr.room.things[floppy].object.model);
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
    world.flight.stick.x = -NOTCH;
    run(&mut world, 40);
    assert_eq!(at(&world), first);

    // The stick up looks for a page further on, faster than it turns them, and down for one before.
    let leaves = world.vr.room.things[thing].paper.as_ref().unwrap().book.leaves();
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
        let seat = world.vr.room.change_seat();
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
    assert_eq!(at(&world), None);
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

    // The phone slides instead, and stays where it is let go.
    let phone = world.vr.room.index(Role::Ui);
    let aim = take(&mut world, phone, 20);
    let near = at(&world, phone).position.distance(aim.position);
    does(&mut world, aim, true, Vec2::Y, 20);
    let away = at(&world, phone);
    assert!(away.position.distance(aim.position) > near * 1.2 && ghosts(&world).is_empty());
    does(&mut world, aim, false, Vec2::ZERO, 20);
    assert!(held(&world).is_none() && at(&world, phone).is_near(&away));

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
        world.flight.held.insert(KeyCode::KeyZ);
        run(world, 1);
        world.flight.held.remove(&KeyCode::KeyZ);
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
    look_at(&mut world.flight, place.at(middle));
    run(&mut world, 1);
    assert_eq!(world.vr.room.renderer.pointed, Some(own));
    press_a(&mut world);
    assert!(world.app.pages.has_create());
    let dir = local.join("Shelf/Games");
    assert_eq!(world.vr.room.design_of(own), Some((dir.clone(), design.clone())));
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

/// Needs a GPU. The door of the room goes to the party, and each exit there back.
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
        crate::player::vr::room::shapes(location).doors.iter().map(|door| door.middle()).collect::<Vec<_>>()
    };
    let exits = doors(Location::Tower);
    let [door] = doors(Location::Room)[..] else { panic!("one door") };
    assert_eq!(exits.len(), 6);
    for (i, exit) in exits.into_iter().enumerate() {
        world.flight.position = door + Vec3::new(0.0, 0.3, -1.8);
        look_at(&mut world.flight, door);
        run(&mut world, 2);
        save(&world, "room");
        assert_eq!(icon(&mut world), Some(Icon::GoTo));
        click(&mut world);
        assert_eq!(world.vr.room.location, Location::Tower);
        world.flight.position = Vec3::Y * 0.6;
        look_at(&mut world.flight, exit);
        run(&mut world, 2);
        save(&world, &format!("exit{i}"));
        assert_eq!(icon(&mut world), Some(Icon::GoTo), "{i}");
        click(&mut world);
        assert_eq!(world.vr.room.location, Location::Room, "{i}");
    }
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
