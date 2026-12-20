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

    // The tablet turns with the hand, and leaves the monitor where it is.
    let place = world.room.place.unwrap();
    let before = world.room.tablet(&place);
    look_at(&mut world.flight, before.position);
    run(&mut world, 2);
    world.flight.grip = true;
    run(&mut world, 2);
    look_at(&mut world.flight, place.at(scene::SCREEN_CENTER));
    world.flight.pitch += 0.15;
    run(&mut world, 2);
    world.flight.grip = false;
    run(&mut world, 2);
    let after = world.room.tablet(&place);
    save(&world, "tablet");
    assert!(after.position.distance(before.position) > 0.1);
    let slant = |pose: &Pose| (pose.rotation * Vec3::Z).y;
    assert!((slant(&after) - slant(&before)).abs() > 0.05);
    assert_eq!(world.room.place.unwrap(), place);

    // Behind the monitor it is hidden.
    let behind = place.at(scene::SCREEN_CENTER + Vec3::new(0.15, 0.1, -0.7));
    world.room.tablet = Some(Pose {
        position: behind,
        ..after
    });
    run(&mut world, 2);
    save(&world, "behind");
    world.room.tablet = None;

    world.flight.position = Vec3::new(0.0, 0.3, 0.6);
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    crate::settings::set(settings);
    world.resize(SIZE).unwrap();
    look_at(&mut world.flight, scene::SCREEN_CENTER);
    run(&mut world, 5);
    save(&world, "room");
    assert!(!world.room.mixed);
}
