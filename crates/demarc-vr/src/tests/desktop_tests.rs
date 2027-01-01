use database::emu_file::FileSource;
use super::*;
use crate::pages::SshRequest;
use std::path::Path;

use crate::documents::library::LabelType;
use crate::ui::UiRequest;

#[path = "desktop/books.rs"]
mod books;
#[path = "desktop/cartridge.rs"]
mod cartridge;
#[path = "desktop/controls.rs"]
mod controls;
#[path = "desktop/drawers.rs"]
mod drawers;
#[path = "desktop/floppies.rs"]
mod floppies;
#[path = "desktop/game_boxes.rs"]
mod game_boxes;
#[path = "desktop/notes.rs"]
mod notes;
#[path = "desktop/power.rs"]
mod power;
#[path = "desktop/rendering.rs"]
mod rendering;
#[path = "desktop/setup.rs"]
mod setup;
#[path = "desktop/terminal.rs"]
mod terminal;
#[path = "desktop/trash.rs"]
mod trash;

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

/// Click on the dialog in the room, at a part of its size.
fn click_dialog(world: &mut World, shot: &Shot, uv: Vec2) {
    let at = world.vr.room.dialog().expect("no dialog").at(uv);
    look_at(&mut world.flight, at);
    for select in [false, true, false] {
        world.flight.select = select;
        for _ in 0..3 {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    }
}

/// Where a thing was left.
fn left<'a>(world: &'a mut World, role: Role) -> &'a mut Option<Pose> {
    let i = world.vr.room.index(role);
    &mut world.vr.room.things[i].pose
}

/// Have the phone in the air beside the monitor, turned to the eyes.
fn show_phone(world: &mut World) {
    let position = Vec3::new(0.21, -0.14, -0.34);
    let turn = Panel::facing_eyes(position, Vec2::ONE).rotation;
    let place = world.vr.room.place.unwrap();
    let phone = world.vr.room.index(Role::Ui);
    world.vr.room.things[phone].drawer = None;
    let pose = Pose { position, rotation: turn * render::SCREEN_UP.inverse(), scale: 1.0 };
    world.vr.room.things[phone].pose = Some(place.put(&pose));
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
        print: Default::default(),
    }
}
