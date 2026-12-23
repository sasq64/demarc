use super::*;
use std::path::Path;

const SIZE: (u32, u32) = (960, 600);
const PERIOD: Duration = Duration::from_millis(20);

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
        eye_size: SIZE,
    };
    Some((device, Shot { texture, view }))
}

impl Shot {
    fn read(&self, device: &Device) -> image::RgbaImage {
        let size = (SIZE.0 * SIZE.1 * 4) as u64;
        let buffer = device.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE.0 * 4),
                    rows_per_image: None,
                },
            },
            self.texture.size(),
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
}

fn look_at(flight: &mut Flight, point: Vec3) {
    let to = point - flight.position;
    flight.yaw = (-to.x).atan2(-to.z);
    flight.pitch = to.y.atan2(to.x.hypot(to.z));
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
    let mut app = App::new(vec![
        Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt"),
    ]);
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
        let place = world.room.place.unwrap();
        world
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

    world.app.picked = true;
    world.app.load(EmuFile {
        path: database::emu_file::FileSource::Path(
            Path::new(env!("DEMARC_ROOT")).join("testdata/c64/quantum.prg"),
        ),
        ..Default::default()
    });
    for _ in 0..50 {
        run(&mut world, 10);
        if world.room.picture {
            break;
        }
    }
    assert!(world.room.picture);
    look_at(&mut world.flight, scene::SCREEN_CENTER);
    run(&mut world, 100);
    save(&world, "playing");
    assert!(world.app.ui.is_open() && world.app.ui.scroll_pos() == 0.0);

    // A click on the monitor takes the keyboard, and leaves the key bar.
    let click = |world: &mut World| {
        world.flight.select = true;
        run(world, 3);
        world.flight.select = false;
        run(world, 3);
    };
    assert!(world.app.ui.takes_input());
    let bar = world.app.ui.key_bar_height();
    click(&mut world);
    assert!(bar > 0.0 && world.app.ui.key_bar_height() == bar);
    assert!(!world.app.ui.takes_input());
    let phone = world.room.phone(&world.room.place.unwrap());
    let head = std::mem::replace(&mut world.flight.position, phone.at(Vec3::Z * 0.2));
    look_at(&mut world.flight, phone.position);
    run(&mut world, 3);
    save(&world, "key_bar");
    let bar = Vec2::new(0.45, 0.98);
    let pos = App::xr_pos(Screen::Ui, bar);
    let button = world.app.ui.key_at(pos.0, pos.1).expect("no key bar");
    let at = world
        .room
        .panel(&world.room.place.unwrap(), Screen::Ui)
        .at(bar);
    look_at(&mut world.flight, at);
    run(&mut world, 2);
    world.flight.select = true;
    run(&mut world, 3);
    assert_eq!(world.app.gesture.held(), Some(button));
    // Let go beside it.
    look_at(&mut world.flight, phone.position);
    run(&mut world, 3);
    world.flight.select = false;
    run(&mut world, 3);
    assert!(!world.app.ui.takes_input());
    click(&mut world);
    assert!(world.app.ui.takes_input());
    world.flight.position = phone.at(Vec3::new(0.12, 0.06, -0.2));
    look_at(&mut world.flight, phone.position);
    run(&mut world, 3);
    save(&world, "phone_back");
    world.flight.position = head;
    look_at(&mut world.flight, scene::SCREEN_CENTER);
    run(&mut world, 3);

    let before = world.room.place.unwrap().position;
    world.flight.grip = true;
    run(&mut world, 2);
    world.flight.look(-200.0, 0.0);
    world.flight.stick.y = 1.0;
    run(&mut world, 2);
    world.flight.grip = false;
    run(&mut world, 2);
    let after = world.room.place.unwrap().position;
    save(&world, "carried");
    assert!(after.distance(before) > 0.2);
    assert!(world.controls.grab.is_none());

    // The phone turns with the hand, and leaves the monitor where it is.
    let place = world.room.place.unwrap();
    let before = world.room.phone(&place);
    look_at(&mut world.flight, before.position);
    run(&mut world, 2);
    world.flight.grip = true;
    run(&mut world, 2);
    look_at(&mut world.flight, place.at(scene::SCREEN_CENTER));
    world.flight.pitch += 0.15;
    run(&mut world, 2);
    world.flight.grip = false;
    run(&mut world, 2);
    let after = world.room.phone(&place);
    save(&world, "phone");
    assert!(after.position.distance(before.position) > 0.1);
    let slant = |pose: &Pose| (pose.rotation * Vec3::Z).y;
    assert!((slant(&after) - slant(&before)).abs() > 0.05);
    assert_eq!(world.room.place.unwrap(), place);

    // Behind the monitor it is hidden.
    let behind = place.at(scene::SCREEN_CENTER + Vec3::new(0.15, 0.1, -0.7));
    world.room.phone = Some(Pose {
        position: behind,
        ..after
    });
    run(&mut world, 2);
    save(&world, "behind");
    world.room.phone = None;

    world.flight.position = Vec3::new(0.0, 0.3, 0.6);
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    world.resize(SIZE).unwrap();
    look_at(&mut world.flight, scene::SCREEN_CENTER);
    run(&mut world, 5);
    save(&world, "room");
    let place = world.room.place.unwrap();
    world.flight.position = place.at(Vec3::new(0.0, -0.05, -0.25));
    look_at(&mut world.flight, place.at(Vec3::new(0.0, -0.37, -0.6)));
    run(&mut world, 5);
    save(&world, "keyboard");

    // Its keys go down, one for each hand.
    let key = |world: &World, code| {
        let keys = world.room.renderer.keys();
        let i = keys.iter().position(|key| key.code == code).unwrap();
        (i, keys[i].pose.at(Vec3::Y * 0.012))
    };
    let (space, at) = key(&world, libretro::RETROK_SPACE);
    look_at(&mut world.flight, at);
    run(&mut world, 2);
    world.flight.select = true;
    run(&mut world, 15);
    assert_eq!(world.controls.keys, [Some(space), None]);
    assert!(world.app.keys_down.contains_key(&libretro::RETROK_SPACE));
    assert!(world.app.ui.emulator_keys);
    assert_eq!(world.room.renderer.depth(space), scene::Key::TRAVEL);
    save(&world, "key_down");
    // It stays with the hand that pressed it.
    let (lock, at) = key(&world, libretro::RETROK_CAPSLOCK);
    look_at(&mut world.flight, at);
    run(&mut world, 2);
    assert_eq!(world.controls.keys, [Some(space), None]);
    world.flight.select = false;
    run(&mut world, 30);
    assert!(world.app.keys_down.is_empty());
    assert_eq!(world.room.renderer.depth(space), 0.0);
    // Shift lock stays halfway.
    click(&mut world);
    run(&mut world, 30);
    assert_eq!(world.room.renderer.depth(lock), scene::Key::TRAVEL / 2.0);
    // Typed ones move too.
    world.app.key(KeyCode::KeyG, None, true);
    run(&mut world, 15);
    let (g, _) = key(&world, libretro::RETROK_g);
    assert_eq!(world.room.renderer.depth(g), scene::Key::TRAVEL);
    save(&world, "typed");
    world.app.key(KeyCode::KeyG, None, false);
    assert!(!world.room.mixed);
}

#[test]
fn only_newer_files_keep_a_size() {
    let pose = Pose {
        scale: 1.5,
        ..Pose::IDENTITY
    };
    let read = |file: String| read_place(file.as_bytes(), Vec3::ZERO);
    assert_eq!(read(written_place(Some(pose))), Some(pose));
    let old = serde_json::json!(pose.to_saved()).to_string();
    assert_eq!(read(old), Some(Pose::IDENTITY));
    assert_eq!(read(written_place(None)), None);
}
