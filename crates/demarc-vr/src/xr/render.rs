//! Draws the room around the screen, once for each eye.

use std::ops::Range;
use std::thread::JoinHandle;

use wgpu::util::DeviceExt;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};

use super::scene::{self, Baked, Lamp, Placed, Scene};
use super::*;
use crate::documents::{Document, Picture};
use crate::drawing::{draw_line, line_length, with_levels};
use crate::book::{Part, Shape};
use crate::{pack, posters, room};
use crate::settings::Shader;
use objects::{Object, Role};

mod hung;
mod interior;
mod pipelines;
mod shown;
mod uniforms;

use hung::Hung;
use interior::*;
use pipelines::*;
pub(super) use shown::*;
use uniforms::*;

/// How many things are lit again in a frame: a full box that moves, or a monitor among many, has too many.
const LIT_AT_ONCE: usize = 4;
pub(super) const NEAR: f32 = 0.02;
/// How much smaller the phone's hole is than the UI, or what is behind shows
/// between them.
const HOLE_INSET: f32 = 0.001;
/// How much more light comes from above, the left and the front, for the normals' relief.
const FROM: Vec3 = Vec3::new(-0.15, 0.4, 0.15);
/// The setup picker's lights, from the head: one above on the left, off the mirror of the keys, and a weaker one from the right.
const VOID_KEY: Vec3 = Vec3::new(-0.6, 0.5, 0.4);
const VOID_FILL: Vec3 = Vec3::new(1.0, 0.1, 0.1);
const VOID_FILL_COLOR: Vec3 = Vec3::new(0.35, 0.42, 0.55);
/// What light there is besides those.
const VOID_NIGHT: Vec3 = Vec3::splat(0.35);
const VOID_RELIEF: f32 = 0.5;
/// The buttons are further away than the phone, so `HOLE_INSET` is less than a pixel there.
const VOID_INSET: f32 = 0.004;
const PANES: u64 = 2;

/// Where an eye is, and the tangents of how far it sees left, right, up and
/// down.
pub(super) struct View {
    pub(super) position: Vec3,
    pub(super) rotation: Quat,
    pub(super) tan: [f32; 4],
}

struct Eye {
    target: Target,
    /// For the room, then for each of `Renderer::things`.
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

/// The scene, and the light on it.
struct Model {
    scene: Arc<Scene>,
    /// Which of `Renderer::things` its bodies are.
    bodies: Vec<ThingId>,
    baked: Baked,
    /// Its light with things somewhere else.
    baking: Option<JoinHandle<Baked>>,
    desk: Desk,
    /// Apart from the rest, which takes longer.
    baking_desk: Option<JoinHandle<Desk>>,
    /// Where they were last drawn, and whether they were there before that too.
    placed: Placed,
    still: bool,
}

impl Model {
    fn new(location: Location, mixed: bool, things: &Things<Shown>) -> Self {
        let started = Instant::now();
        let bodies = things.iter();
        let bodies = bodies.filter(|(_, thing)| thing.is_body() && thing.there);
        let bodies: Vec<_> = bodies.map(|(i, _)| i).collect();
        let own = bodies.iter().map(|&i| (things[i].object, &things[i].mesh));
        let scene = Scene::new(location, mixed, &own.collect::<Vec<_>>());
        let start = |&i: &ThingId| things[i].object.start();
        let placed = Placed(bodies.iter().map(start).collect());
        let baked = scene.bake(placed.clone(), vec![Lamp::Desk; bodies.len()], scene::cores());
        info!("baked the light in {:?}", started.elapsed());
        let started = Instant::now();
        let desk = Desk::new(&scene, placed.clone(), scene::cores());
        info!("baked the desk in {:?}", started.elapsed());
        Self {
            scene: Arc::new(scene),
            bodies,
            baked,
            baking: None,
            desk,
            baking_desk: None,
            placed,
            still: true,
        }
    }

    /// Have the bodies at `placed`, each lit by its own of the `lamps`, and once they are still the light for that. Whether there
    /// is new light, and whether there is on the desk.
    fn place(&mut self, placed: Placed, lamps: Vec<Lamp>) -> (bool, bool) {
        let baked = self.baking.take_if(|baking| baking.is_finished());
        let lit = baked.is_some();
        if let Some(baked) = baked {
            self.baked = baked.join().expect("baking failed");
        }
        let desk = self.baking_desk.take_if(|baking| baking.is_finished());
        let desk_lit = desk.is_some();
        if let Some(desk) = desk {
            self.desk = desk.join().expect("baking the desk failed");
        }
        self.still = self.placed == placed;
        self.placed = placed;
        // The rest are for the emulator and the display.
        let threads = (scene::cores() / 2).max(1);
        if self.still && self.baking_desk.is_none() && !self.is_desk_lit() {
            let (scene, placed) = (self.scene.clone(), self.placed.clone());
            let threads = if self.baking.is_some() { 1 } else { threads };
            self.baking_desk = Some(std::thread::spawn(move || Desk::new(&scene, placed, threads)));
        }
        let is_lit = self.baked.placed.is_near(&self.placed) && self.baked.lamps == lamps;
        if self.still && self.baking.is_none() && self.baking_desk.is_none() && !is_lit {
            let scene = self.scene.clone();
            let placed = self.placed.clone();
            self.baking = Some(std::thread::spawn(move || scene.bake(placed, lamps, threads)));
        }
        (lit, desk_lit)
    }

    fn is_desk_lit(&self) -> bool {
        let fine = crate::settings::get().fine_shadows;
        self.scene.room.is_none() || self.desk.fine == fine && self.desk.placed.is_near(&self.placed)
    }
}

/// One of the user's hands.
struct Hand {
    mesh: hands::Mesh,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    seen: bool,
}

pub(super) struct Renderer {
    location: Location,
    model: Model,
    /// Unless `mixed`.
    room: Option<Interior>,
    /// `Baked::desk`.
    desk_shade: wgpu::Texture,
    /// As `Room::things`.
    things: Things<Shown>,
    /// Which of them is lit up, as the one pointed at.
    pub(super) pointed: Option<ThingId>,
    /// Or only a part of it.
    pub(super) pointed_part: Option<(ThingId, PointedPart)>,
    /// Which of them also show where they would go, one for each hand at most.
    pub(super) ghosts: Vec<(ThingId, Pose)>,
    /// Text over the documents that are at these places, one for each hand at most.
    pub(super) notes: Vec<(String, Pose)>,
    /// Those last drawn.
    note_pictures: Vec<(String, wgpu::BindGroup)>,
    note_corners: wgpu::Buffer,
    /// The phone's screen.
    hole: wgpu::Buffer,
    /// What floats: the window and the dialog, `PANES` at most. And their corners.
    pub(super) panes: Vec<Panel>,
    pane_corners: wgpu::Buffer,
    /// The buttons of the mouse that are down.
    pressed: [bool; 2],
    /// How far the joystick's stick leans to the right and away, and how far down its buttons are, each of 1.
    stick: Vec3,
    /// What the screen last showed.
    patches: scene::Patches,
    /// The hole for the picture, and the panel in front of it.
    glass: wgpu::Buffer,
    pipelines: Pipelines,
    quality: Quality,
    layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    room_layout: wgpu::BindGroupLayout,
    /// Those of each file in use.
    textures: Vec<(&'static str, wgpu::BindGroup)>,
    hands: [Option<Hand>; 2],
    /// What the setup picker has shown, with their textures, and how many of the last it shows now.
    shown: Vec<(Shown, wgpu::BindGroup)>,
    showing: usize,
    /// The box under them.
    stand: wgpu::Buffer,
    dirt_light: Vec3,
    /// The first thing to be lit again of those that take turns.
    turn: usize,
    /// How strong the room's own light is, 1 being the usual.
    level: f32,
    /// Which of `Shapes::lights` after the lamp's are on.
    pub(super) lights: [bool; 3],
    /// One sits where the wall lamp is what a document in the hand is lit by.
    pub(super) seated: bool,
    mixed: bool,
    eyes: [Eye; 2],
    /// None without MSAA.
    color: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
}

/// Begin to draw what an eye sees on `target`.
fn begin_eye<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    color: Option<&wgpu::TextureView>,
    depth: &wgpu::TextureView,
    target: &wgpu::TextureView,
    background: wgpu::Color,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("scene"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color.unwrap_or(target),
            depth_slice: None,
            resolve_target: color.map(|_| target),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(background),
                store: if color.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn draw_hands(
    pass: &mut wgpu::RenderPass,
    pipelines: &[wgpu::RenderPipeline; 2],
    hands: &[Option<Hand>; 2],
) {
    for pipeline in pipelines {
        pass.set_pipeline(pipeline);
        for hand in hands.iter().flatten().filter(|hand| hand.seen) {
            pass.set_vertex_buffer(0, hand.vertices.slice(..));
            pass.set_index_buffer(hand.indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..hand.mesh.indices.len() as u32, 0, 0..1);
        }
    }
}

impl Renderer {
    pub(super) fn new(xr: &Device, location: Location, mixed: bool, objects: Vec<&'static Object>) -> Result<Self> {
        let device = &xr.device;
        let quality = Quality::wanted(xr);
        let quad = |z: f32, margin: f32| {
            let half = scene::SCREEN_SIZE * 0.5 + margin;
            [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, y)| {
                let at = Vec2::new(x, y) * half;
                let p = scene::SCREEN_CENTER + at.extend(z);
                [p.x, p.y, p.z, at.x, at.y]
            })
        };
        let glass = [
            quad(0.0, 0.0),
            quad(scene::GLASS_DEPTH, scene::GLASS_MARGIN),
        ];
        let dirt = dirt_texture(xr)?;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dirt"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..Default::default()
        });
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("room"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..Default::default()
        });

        let desk_shade = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("desk"),
            size: DESK_SHADE,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let desk_view = desk_shade.create_view(&Default::default());

        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("textures"),
            entries: &[texture_entry(0), texture_entry(1)],
        });
        let room_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("room"),
            entries: &[texture_entry(0), texture_entry(1), texture_entry(2)],
        });
        let sampler_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(UNIFORMS),
                    },
                    count: None,
                },
                texture_entry(1),
                sampler_entry(2),
                sampler_entry(3),
                texture_entry(4),
            ],
        });
        let eye_size = xr.eye_size(quality.resolution);
        let eye = || -> Result<Eye> {
            let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("eye"),
                size: STRIDE * (objects.len() as u64 + 5 + SPARE),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("eye"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniforms,
                            offset: 0,
                            size: wgpu::BufferSize::new(UNIFORMS),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&dirt),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&repeat),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&desk_view),
                    },
                ],
            });
            Ok(Eye {
                target: Target::new(xr, eye_size)?,
                uniforms,
                bind_group,
            })
        };

        let things = objects.iter().map(|object| Shown::new(device, object));
        let mut things = things.collect::<Result<Things<_>>>()?;
        let computer = objects.iter().find(|object| object.role == Role::Keys);
        let computer = computer.context("no keyboard")?.id.as_str();
        for thing in things.values_mut() {
            thing.there = thing.object.is_there(location, mixed, computer);
        }
        let eyes = [eye()?, eye()?];
        let pipelines = Pipelines::new(xr, &quality, [&layout, &texture_layout, &room_layout]);
        let mut renderer = Self {
            location,
            model: Model::new(location, mixed, &things),
            room: None,
            desk_shade,
            things,
            hole: buffer(device, &hole(scene::PHONE_SCREEN, SCREEN_UP), wgpu::BufferUsages::VERTEX),
            panes: Vec::new(),
            pane_corners: changing(device, PANES * 4 * 20),
            pointed: None,
            pointed_part: None,
            ghosts: Vec::new(),
            notes: Vec::new(),
            note_pictures: Vec::new(),
            note_corners: changing(device, 2 * 4 * 20),
            pressed: [false; 2],
            stick: Vec3::ZERO,
            patches: Default::default(),
            glass: buffer(
                device,
                &floats(glass.into_iter().flatten().flatten()),
                wgpu::BufferUsages::VERTEX,
            ),
            shown: Vec::new(),
            showing: 0,
            stand: buffer(device, &stand(), wgpu::BufferUsages::VERTEX),
            pipelines,
            quality,
            layout,
            texture_layout,
            room_layout,
            textures: Vec::new(),
            hands: [None, None],
            dirt_light: Vec3::ZERO,
            turn: 0,
            level: 1.0,
            lights: [true; 3],
            seated: false,
            mixed,
            eyes,
            color: color_attachment(xr, eye_size, quality.samples),
            depth: attachment(xr, DEPTH, eye_size, quality.samples),
        };
        renderer.label_things(xr)?;
        renderer.load_textures(xr)?;
        renderer.load_room(xr)?;
        renderer.light_bodies(&xr.queue);
        Ok(renderer)
    }

    pub(super) fn keys(&self) -> &[scene::Key] {
        self.keyboard().map_or(&[], |keyboard| &keyboard.keys)
    }

    fn keyboard(&self) -> Option<&Shown> {
        self.things.values().iter().find(|thing| !thing.keys.is_empty())
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) fn set_hand(&mut self, xr: &Device, hand: usize, mesh: hands::Mesh) {
        let mut indices = mesh.indices.clone();
        // Buffers are written in fours.
        indices.resize(indices.len().next_multiple_of(2), 0);
        let indices = bytemuck::cast_slice(&indices);
        self.hands[hand] = Some(Hand {
            vertices: changing(&xr.device, mesh.vertices.len() as u64 * 24),
            indices: buffer(&xr.device, indices, wgpu::BufferUsages::INDEX),
            mesh,
            seen: false,
        });
    }

    /// Where the joints of one are for its mesh.
    pub(super) fn hand_shape(&self, hand: usize) -> Option<&hands::Joints> {
        self.hands[hand].as_ref().map(|hand| &hand.mesh.rest)
    }

    /// Show the hands with their joints there, with the scene at `place`.
    pub(super) fn move_hands(
        &mut self,
        queue: &wgpu::Queue,
        place: &Pose,
        joints: [Option<hands::Joints>; 2],
    ) {
        for (hand, joints) in self.hands.iter_mut().zip(joints) {
            let Some(hand) = hand else { continue };
            hand.seen = joints.is_some();
            if let Some(joints) = joints {
                let bent = hand.mesh.bend(&joints.map(|joint| joint.within(place)));
                queue.write_buffer(&hand.vertices, 0, bytemuck::cast_slice(&bent));
            }
        }
    }

    /// Have the left and the right button of the mouse down, or not.
    pub(super) fn press_mouse(&mut self, queue: &wgpu::Queue, pressed: [bool; 2]) {
        let mouse = self
            .things
            .values()
            .iter()
            .find(|thing| thing.object.role == Role::Mouse);
        let Some(mouse) = mouse.filter(|_| self.pressed != pressed) else {
            return;
        };
        self.pressed = pressed;
        let press = Quat::from_rotation_x(scene::MOUSE_PRESS);
        for (name, down) in ["Button_Left", "Button_Right"].iter().zip(pressed) {
            let Some(part) = mouse.mesh.parts.iter().find(|part| part.name == *name) else {
                continue;
            };
            let turn = if down { press } else { Quat::IDENTITY };
            let own = mouse.mesh.positions[part.range()].iter();
            let own = own.map(|p| part.position + turn * (*p - part.position));
            let own: Vec<_> = own.collect();
            queue.write_buffer(
                &mouse.positions,
                part.range().start as u64 * 12,
                vectors(&own),
            );
        }
    }

    /// Move the computer's power switch to where it is when `on`, or off.
    pub(super) fn move_switch(&mut self, queue: &wgpu::Queue, seconds: f32, on: bool) {
        let goal = on as i32 as f32;
        let mut moved = Vec::new();
        for (thing, shown) in self.things.iter_mut() {
            let Some(switch) = shown.object.switch.as_ref().filter(|_| shown.switched != Some(goal)) else { continue };
            let step = seconds / SWITCH_TIME;
            let now = shown.switched.map_or(goal, |at| at + (goal - at).clamp(-step, step));
            shown.switched = Some(now);
            moved.push((thing, switch, now));
        }
        for (thing, switch, now) in moved {
            self.turn_part(queue, thing, &switch.node, Quat::IDENTITY.slerp(switch.on.normalize(), now));
        }
    }

    #[cfg(test)]
    pub(super) fn switched(&self, thing: ThingId) -> Option<f32> {
        self.things.get(thing)?.switched
    }

    /// Light the lamps of the computer that are in `on`, by the core's numbers, and put out its others.
    pub(super) fn light_leds(&mut self, queue: &wgpu::Queue, on: u16) {
        let is_second = |thing: &Shown| thing.object.zone.as_ref().is_some_and(|zone| zone.unit == 1);
        let has_lamps = |thing: &&mut Shown| thing.object.role == Role::Keys || thing.object.top.is_some() || is_second(thing);
        for computer in self.things.values_mut().iter_mut().filter(has_lamps).filter(|thing| thing.leds != Some(on)) {
            computer.leds = Some(on);
            let (amiga, second) = (computer.object.id == "a1200", is_second(computer));
            let is_lamp = |part: &&pack::Part| part.name.starts_with("LED_") || second && part.name == "Led_Drive";
            for part in computer.mesh.parts.iter().filter(is_lamp) {
                let led = match part.name.as_str() {
                    "Led_Drive" => Some(AMIGA_DF0 + 1),
                    "LED_Floppy" if amiga => Some(AMIGA_DF0),
                    // The PS/2's is its floppy drive's.
                    "LED_Disk" => Some(1),
                    name => LEDS.iter().position(|own| *own == name),
                };
                let Range { start, end } = part.range();
                let own = start * pack::SURFACE_SIZE..end * pack::SURFACE_SIZE;
                let mut surface = computer.mesh.surface[own.clone()].to_vec();
                if led.is_none_or(|led| on & (1 << led) == 0) {
                    for vertex in surface.as_chunks_mut::<{ pack::SURFACE_SIZE }>().0 {
                        vertex[pack::GLOW].fill(0);
                    }
                }
                queue.write_buffer(&computer.surface, own.start as u64, &surface);
            }
        }
    }

    /// Have a node of a thing turned by `turn` from how it is in its file.
    pub(super) fn turn_part(&self, queue: &wgpu::Queue, thing: ThingId, node: &str, turn: Quat) {
        let Some(shown) = self.things.get(thing) else {
            return;
        };
        let Some(part) = shown.mesh.parts.iter().find(|part| part.name == node) else {
            return;
        };
        let own = shown.mesh.positions[part.range()].iter();
        let own: Vec<_> = own.map(|p| part.position + turn * (*p - part.position)).collect();
        queue.write_buffer(&shown.positions, part.range().start as u64 * 12, vectors(&own));
    }

    fn lean(&self) -> Quat {
        Quat::from_scaled_axis(Vec3::new(-self.stick.y, 0.0, -self.stick.x) * scene::STICK_TILT)
    }

    /// Where what is on the joystick's stick gets as that leans.
    pub(super) fn stick_lean(&self) -> Pose {
        let joystick = self.things.values().iter().find(|thing| thing.object.role == Role::Joystick);
        let stick = joystick.and_then(|own| own.mesh.parts.iter().find(|part| part.name == "Stick"));
        let pivot = stick.map_or(Vec3::ZERO, |part| part.position);
        let rotation = self.lean();
        Pose { position: pivot - rotation * pivot, rotation, scale: 1.0 }
    }

    /// Lean the joystick's stick and have its buttons down, as it has up, down, left, right and fire.
    pub(super) fn move_joystick(&mut self, queue: &wgpu::Queue, seconds: f32, pad: [bool; 5]) {
        let [up, down, left, right, fire] = pad.map(|on| on as i32 as f32);
        let goal = Vec2::new(right - left, up - down).normalize_or_zero().extend(fire);
        let joystick = self
            .things
            .values()
            .iter()
            .find(|thing| thing.object.role == Role::Joystick);
        let Some(joystick) = joystick.filter(|_| self.stick != goal) else {
            return;
        };
        let step = seconds / scene::STICK_TIME;
        let rest = goal - self.stick;
        self.stick = if rest.length() <= step {
            goal
        } else {
            self.stick + rest.normalize() * step
        };
        let lean = self.lean();
        let press = Vec3::NEG_Y * scene::FIRE_PRESS * self.stick.z;
        for part in &joystick.mesh.parts {
            let own = joystick.mesh.positions[part.range()].iter();
            let own: Vec<_> = match part.name.as_str() {
                "Stick" => own.map(|p| part.position + lean * (*p - part.position)).collect(),
                "Button_Left" | "Button_Right" => own.map(|p| *p + press).collect(),
                _ => continue,
            };
            queue.write_buffer(
                &joystick.positions,
                part.range().start as u64 * 12,
                vectors(&own),
            );
        }
    }

    /// The light is for where things are.
    #[cfg(test)]
    pub(super) fn is_lit(&self) -> bool {
        self.model.baked.placed.is_near(&self.model.placed) && self.model.is_desk_lit()
    }

    #[cfg(test)]
    pub(super) fn new_id(&mut self) -> ThingId {
        self.things.new_id()
    }

    /// How many things have light for another place of theirs, or of the bodies.
    #[cfg(test)]
    pub(super) fn stale(&self, poses: &[Pose]) -> usize {
        let things = self.things.values().iter().zip(poses);
        things.filter(|(thing, pose)| thing.is_stale(pose, &self.model)).count()
    }

    #[cfg(test)]
    pub(super) fn depth(&self, key: usize) -> f32 {
        self.keyboard().unwrap().depths[key]
    }

    /// The key along a ray, with the keyboard where it starts.
    pub(super) fn hit_key(&self, ray: Ray) -> Option<(usize, f32)> {
        let keys = self.keys().iter().enumerate();
        keys.filter_map(|(i, key)| Some((i, key.hit(ray)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Move the keys on by `seconds` towards how far down each is to be.
    pub(super) fn move_keys(
        &mut self,
        queue: &wgpu::Queue,
        seconds: f32,
        goal: impl Fn(usize, &scene::Key) -> f32,
    ) {
        let keyboard = self.things.values_mut().iter_mut().find(|thing| !thing.keys.is_empty());
        let Some(Shown {
            mesh,
            keys,
            depths,
            positions,
            ..
        }) = keyboard
        else {
            return;
        };
        for (i, (key, depth)) in keys.iter().zip(depths).enumerate() {
            let goal = goal(i, key);
            if *depth == goal {
                continue;
            }
            *depth += (goal - *depth) * (1.0 - (-seconds * KEY_SPEED).exp());
            if (goal - *depth).abs() < 1e-5 {
                *depth = goal;
            }
            let down = key.pose.rotation * Vec3::NEG_Y * *depth * key.pose.scale;
            let moved = mesh.positions[key.vertices.clone()].iter();
            let moved: Vec<_> = moved.map(|p| *p + down).collect();
            queue.write_buffer(positions, key.vertices.start as u64 * 12, vectors(&moved));
        }
    }

    /// Draw what is in the real room alone, or the whole one.
    pub(super) fn set_scene(
        &mut self,
        xr: &Device,
        location: Location,
        mixed: bool,
        objects: Vec<&'static Object>,
        there: &[bool],
    ) -> Result<()> {
        self.things.values_mut().iter_mut().for_each(|thing| thing.lit = None);
        for (thing, object) in self.things.values_mut().iter_mut().zip(objects) {
            if !std::ptr::eq(thing.object, object) {
                *thing = Shown::new(&xr.device, object)?;
            }
        }
        for (thing, there) in self.things.values_mut().iter_mut().zip(there) {
            thing.there = *there;
        }
        self.pressed = [false; 2];
        self.location = location;
        self.model = Model::new(location, mixed, &self.things);
        self.load_textures(xr)?;
        self.load_room(xr)?;
        self.light_bodies(&xr.queue);
        self.mixed = mixed;
        Ok(())
    }

    /// How many more things can be made.
    pub(super) fn spare(&self) -> usize {
        let made = self.things.values().iter().filter(|thing| thing.object.is_made() || thing.object.kind == Some(Kind::Note));
        SPARE as usize - made.count()
    }

    /// Have one more thing, the last of them, drawn if it is `there`.
    pub(super) fn add(
        &mut self,
        xr: &Device,
        id: ThingId,
        object: &'static Object,
        made: &Made,
        there: bool,
    ) -> Result<()> {
        anyhow::ensure!(self.spare() > 0, "No room for more");
        let mut thing = Shown::new(&xr.device, object)?;
        thing.there = there;
        thing.tint = made.color;
        thing.mesh.label().context("no label")?;
        thing.label = Some(self.picture(xr, made.label.size, &made.label.pixels));
        self.things.insert(id, thing);
        self.load_textures(xr)
    }

    fn label_things(&mut self, xr: &Device) -> Result<()> {
        for thing in self.things.ids().collect::<Vec<_>>() {
            if let Some(text) = &self.things[thing].object.label {
                self.restyle(xr, thing, &Made::cartridge(text)?);
            }
        }
        Ok(())
    }

    /// Have a thing that was made in the colour and with the label of `made`.
    pub(super) fn restyle(&mut self, xr: &Device, thing: ThingId, made: &Made) {
        let label = self.picture(xr, made.label.size, &made.label.pixels);
        self.things[thing].tint = made.color;
        self.things[thing].label = Some(label);
    }

    /// A picture without relief, sRGB with all of its levels.
    fn picture(&self, xr: &Device, size: (u32, u32), pixels: &[u8]) -> wgpu::BindGroup {
        // x and y of a normal map are its red and alpha.
        let flat = [128, 128, 255, 128];
        let views = [
            texture(xr, size, wgpu::TextureFormat::Rgba8UnormSrgb, pixels),
            texture(xr, (1, 1), wgpu::TextureFormat::Rgba8Unorm, &flat),
        ];
        let entry = |binding| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(&views[binding as usize]),
        };
        xr.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("label"),
            layout: &self.texture_layout,
            entries: &[entry(0), entry(1)],
        })
    }

    /// The same as `add` for a document, whose closed shape is `shape`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn add_document(
        &mut self,
        xr: &Device,
        id: ThingId,
        object: &'static Object,
        document: &Document,
        shape: &Shape,
        there: bool,
    ) -> Result<()> {
        anyhow::ensure!(self.spare() > 0, "No room for more");
        let picture = |picture: &Picture| self.picture(xr, picture.size, &picture.pixels);
        let vertex = wgpu::BufferUsages::VERTEX;
        let pages = Pages {
            parts: shape.parts.clone(),
            pages: [None; Part::ALL.len()],
            cover: picture(&document.cover),
            spine: document.spine.as_ref().map(picture),
            rear: picture(&document.back),
            edges: picture(&sheets()),
            blank: self.picture(xr, (1, 1), &[255; 4]),
            inside: Vec::new(),
            light: 0.0,
            closed: [
                buffer(&xr.device, vectors(&shape.positions), vertex),
                buffer(&xr.device, &shape.surface, vertex),
            ],
        };
        let shown = Shown::with_mesh(&xr.device, object, mesh_of(shape));
        self.things.insert(id, Shown { there, pages: Some(pages), ..shown });
        Ok(())
    }

    /// The same for something of that `shape` with one picture of its own.
    pub(super) fn add_shape(
        &mut self,
        xr: &Device,
        id: ThingId,
        object: &'static Object,
        shape: &Shape,
        picture: &Picture,
        there: bool,
    ) -> Result<()> {
        anyhow::ensure!(self.spare() > 0, "No room for more");
        let picture = Some(self.picture(xr, picture.size, &picture.pixels));
        let shown = Shown::with_mesh(&xr.device, object, mesh_of(shape));
        self.things.insert(id, Shown { there, picture, ..shown });
        Ok(())
    }

    /// The same for a note on the notice board.
    pub(super) fn add_note(
        &mut self,
        xr: &Device,
        id: ThingId,
        object: &'static Object,
        shape: &Shape,
        picture: &Picture,
        there: bool,
    ) -> Result<()> {
        anyhow::ensure!(self.spare() > 0, "No room for more");
        let color = texture(xr, picture.size, wgpu::TextureFormat::Rgba8UnormSrgb, &picture.pixels);
        let shown = Shown::with_mesh(&xr.device, object, mesh_of(shape));
        self.things.insert(id, Shown { there, color: Some(color), ..shown });
        self.hang(xr)
    }

    /// Have what hangs on the wall ready for the room that is loaded.
    fn hang(&mut self, xr: &Device) -> Result<()> {
        let (Some(interior), Some(room)) = (&self.room, &self.model.scene.room) else { return Ok(()) };
        let Some(board) = self.things.values().iter().find(|thing| thing.object.notes.is_some()) else { return Ok(()) };
        if !self.location.has_desk() {
            return Ok(());
        }
        let board = board.object.start();
        for thing in self.things.values_mut().iter_mut().filter(|thing| thing.object.hangs() && thing.hung.is_none()) {
            let color = match &thing.color {
                Some(color) => color.clone(),
                None => {
                    let images = pack::Images::new(&thing.object.model)?.context("no textures")?;
                    astc_texture(xr, images.textures()[0], true)?
                }
            };
            let hung = Hung::new(xr, &self.room_layout, interior, room, thing, &board, &color)?;
            hung.light(&xr.queue, &self.model.baked.room);
            (thing.hung, thing.color) = (Some(hung), Some(color));
        }
        Ok(())
    }

    /// Draw a thing, or do not.
    pub(super) fn set_there(&mut self, thing: ThingId, there: bool) {
        self.things[thing].there = there;
    }

    pub(super) fn set_use(&mut self, thing: ThingId, is_held: bool, is_stored: bool) {
        let shown = &mut self.things[thing];
        (shown.is_held, shown.is_stored) = (is_held, is_stored);
    }

    /// Draw a magazine holder as it is when it is `near`, or a disk box, with these of its stand-ins.
    pub(super) fn set_rack(&mut self, thing: ThingId, near: bool, magazines: Range<usize>) {
        self.things[thing].rack = Some((near, magazines));
    }

    /// Have another picture on the front of a document, or on its back.
    pub(super) fn set_cover(&mut self, xr: &Device, thing: ThingId, is_back: bool, picture: &Picture) {
        let picture = self.picture(xr, picture.size, &picture.pixels);
        if let Some(own) = &mut self.things[thing].pages {
            *(if is_back { &mut own.rear } else { &mut own.cover }) = picture;
        }
    }

    /// Have a document in another shape, with these pages on its parts.
    pub(super) fn bend(
        &mut self,
        queue: &wgpu::Queue,
        thing: ThingId,
        shape: &Shape,
        pages: [Option<usize>; Part::ALL.len()],
        light: f32,
    ) {
        self.reshape(queue, thing, shape);
        if let Some(own) = &mut self.things[thing].pages {
            own.pages = pages;
            own.light = light;
        }
    }

    /// Have a thing in another shape with as many vertices.
    pub(super) fn reshape(&mut self, queue: &wgpu::Queue, thing: ThingId, shape: &Shape) {
        let shown = &mut self.things[thing];
        queue.write_buffer(&shown.positions, 0, vectors(&shape.positions));
        queue.write_buffer(&shown.surface, 0, &shape.surface);
        shown.mesh.positions.clone_from(&shape.positions);
        shown.mesh.normals.clone_from(&shape.normals);
        shown.lit = None;
    }

    /// Keep only those pages of a document that are `wanted`. Which of them are missing.
    pub(super) fn keep_pages(&mut self, thing: ThingId, wanted: &[usize]) -> Vec<usize> {
        let Some(own) = &mut self.things[thing].pages else { return Vec::new() };
        own.inside.retain(|(page, _)| wanted.contains(page));
        let has = |page: &usize| own.inside.iter().any(|(own, _)| own == page);
        wanted.iter().copied().filter(|page| !has(page)).collect()
    }

    pub(super) fn has_page(&self, thing: ThingId, page: usize) -> bool {
        let own = self.things[thing].pages.as_ref();
        own.is_some_and(|own| own.inside.iter().any(|(own, _)| *own == page))
    }

    pub(super) fn add_page(&mut self, xr: &Device, thing: ThingId, page: usize, picture: &Picture) {
        let picture = self.picture(xr, picture.size, &picture.pixels);
        if let Some(own) = &mut self.things[thing].pages {
            own.inside.retain(|(other, _)| *other != page);
            own.inside.push((page, picture));
        }
    }

    /// Take away one that was added.
    pub(super) fn remove(&mut self, thing: ThingId) {
        self.things.remove(thing);
        self.pointed = None;
        self.pointed_part = None;
        self.ghosts.clear();
    }

    /// Keeps those that are still in use, as they take a while to load.
    fn load_textures(&mut self, xr: &Device) -> Result<()> {
        let models: Vec<_> = self
            .things
            .values()
            .iter()
            .filter(|thing| thing.pages.is_none() && thing.picture.is_none() && !thing.object.hangs())
            .map(|thing| thing.object.model.as_str())
            .collect();
        self.textures.retain(|(own, _)| models.contains(own));
        for model in models {
            if textures_of(&self.textures, model).is_none()
                && let Some(textures) = self.textures(xr, model)?
            {
                self.textures.push((model, textures));
            }
        }
        Ok(())
    }

    /// Have what `scene::Scene::room` needs, and its light.
    fn load_room(&mut self, xr: &Device) -> Result<()> {
        let here = |loaded: &Interior| loaded.location == self.location;
        let loaded = self.room.take().filter(here);
        if loaded.is_none() {
            self.things.values_mut().iter_mut().for_each(|thing| thing.hung = None);
        }
        self.room = match (loaded, &self.model.scene.room) {
            (None, Some(room)) => Some(Interior::new(xr, &self.room_layout, room, self.location)?),
            (loaded, room) => loaded.filter(|_| room.is_some()),
        };
        self.hang(xr)?;
        self.light_room(&xr.queue);
        self.light_desk(&xr.queue);
        Ok(())
    }

    /// Draw each of the room's drawers out by that share of its way.
    pub(super) fn slide_drawers(&mut self, queue: &wgpu::Queue, out: &[f32]) {
        let Some(room) = &mut self.room else { return };
        let drawers = self.model.scene.shapes.drawers.iter().zip(out);
        for ((drawer, &out), (drawn, shut)) in drawers.zip(&mut room.drawers) {
            if *drawn == out {
                continue;
            }
            *drawn = out;
            let mut moved = shut.clone();
            for vertex in moved.as_chunks_mut::<{ room::VERTEX_SIZE }>().0 {
                let at = (pack::vector(vertex) + drawer.slide * out).to_array();
                vertex[..12].copy_from_slice(bytemuck::cast_slice(&at));
            }
            let start = drawer.vertices[0] * room::VERTEX_SIZE;
            queue.write_buffer(&room.vertices, start as u64, &moved);
        }
    }

    fn light_bodies(&self, queue: &wgpu::Queue) {
        for (i, light) in self.model.bodies.iter().zip(&self.model.baked.bodies) {
            queue.write_buffer(&self.things[*i].light, 0, bytemuck::cast_slice(light));
        }
    }

    fn light_room(&self, queue: &wgpu::Queue) {
        if let Some(room) = &self.room {
            let light = bytemuck::cast_slice(&self.model.baked.room);
            queue.write_buffer(&room.light, 0, light);
            for hung in self.things.values().iter().filter_map(|thing| thing.hung.as_ref()) {
                hung.light(queue, &self.model.baked.room);
            }
        }
    }

    fn light_desk(&self, queue: &wgpu::Queue) {
        if self.room.is_some() {
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(DESK_SHADE.width),
                rows_per_image: None,
            };
            let desk = &self.model.desk.shade;
            queue.write_texture(self.desk_shade.as_image_copy(), desk, layout, DESK_SHADE);
        }
    }

    fn textures(&self, xr: &Device, model: &str) -> Result<Option<wgpu::BindGroup>> {
        let started = Instant::now();
        let Some(images) = pack::Images::new(model)? else {
            return Ok(None);
        };
        let [color, normal] = images.textures();
        let views = [
            astc_texture(xr, color, true)?,
            astc_texture(xr, normal, false)?,
        ];
        let entry = |binding| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(&views[binding as usize]),
        };
        let group = xr.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("textures"),
            layout: &self.texture_layout,
            entries: &[entry(0), entry(1)],
        });
        info!("loaded textures in {:?}", started.elapsed());
        Ok(Some(group))
    }

    /// Light the room by what the screen shows, and its own light, at `level`
    /// times the usual. In the drawn one that is the lamp's, 0 when it is off.
    pub(super) fn set_light(&mut self, patches: &scene::Patches, level: f32) {
        self.level = level;
        self.patches = *patches;
        self.dirt_light = self.model.scene.shapes.dirt_light(patches, self.mixed, self.level);
    }

    /// Draw what `views` see of the scene at `place` and of its things at `poses`, with or without
    /// a picture on the screen, or with the screen `off`.
    pub(super) fn draw(
        &mut self,
        xr: &Device,
        views: &[View],
        place: &Pose,
        poses: &[Pose],
        picture: bool,
        off: bool,
    ) -> Result<()> {
        let queue = &xr.queue;
        let of = |i: &usize| poses[*i].within(place);
        let shines = self.lights[WALL_LAMP - 1] && !self.mixed;
        let nearest = |i: usize| Lamp::nearest(self.model.scene.shapes, of(&i).at(self.things.values()[i].object.bounds().middle()), shines);
        let lamps: Vec<_> = (0..self.things.len()).map(nearest).collect();
        let bodies: Vec<_> = self.model.bodies.iter().map(|&body| self.things.position(body)).collect();
        let own = bodies.iter().map(|&i| lamps[i]).collect();
        let (lit, desk_lit) = self.model.place(Placed(bodies.iter().map(of).collect()), own);
        if lit {
            self.light_room(queue);
            self.light_bodies(queue);
        }
        if desk_lit {
            self.light_desk(queue);
        }
        let index = |role| {
            let mut roles = self.things.values().iter().map(|thing| thing.object.role);
            roles.position(|own| own == role).expect("one of each")
        };
        let (screen, phone) = (index(Role::Screen), index(Role::Ui));
        let is_stale = |i: &usize| self.things.values()[*i].is_stale(&of(i), &self.model);
        let count = self.things.len();
        let stale: Vec<_> = (0..count).map(|i| (self.turn + i) % count).filter(is_stale).collect();
        let (now, later) = stale.split_at(stale.len().min(LIT_AT_ONCE));
        self.turn = now.last().map_or(0, |last| last + 1);
        for (i, thing) in self.things.values_mut().iter_mut().enumerate().filter(|(i, _)| !later.contains(i)) {
            thing.place(queue, of(&i), lamps[i], &self.model, self.mixed, self.seated);
        }
        self.write_notes(xr, place);
        let corners = self.panes.iter().flat_map(|pane| {
            let inset = Panel { size: pane.size - VOID_INSET, ..*pane };
            [Vec2::Y, Vec2::ONE, Vec2::ZERO, Vec2::X].map(|uv| {
                let at = place.find(inset.at(uv));
                [at.x, at.y, at.z, 0.0, 0.0]
            })
        });
        let corners = floats(corners.flatten());
        if !corners.is_empty() {
            queue.write_buffer(&self.pane_corners, 0, &corners);
        }
        let background = if self.mixed {
            wgpu::Color::TRANSPARENT
        } else {
            wgpu::Color::BLACK
        };
        let (patches, night) = scene::shine(&self.patches, self.mixed);
        let mean = patches.iter().sum::<Vec3>() / patches.len() as f32;
        let patches = patches.map(|p| p.extend(0.0));
        let shapes = self.model.scene.shapes;
        let table = shapes.table();
        let raw = self.patches.iter().sum::<Vec3>() / self.patches.len() as f32;
        let hall = (raw * shapes.big).extend(shapes.is_hall() as u32 as f32);
        let levels = std::iter::once(self.level).chain(self.lights.map(|on| on as u32 as f32));
        let mut lamps = [Vec4::ZERO; 4];
        for ((lamp, light), level) in lamps.iter_mut().zip(&shapes.lights).zip(levels) {
            let color = light.picture.map_or(light.color, |gain| light.color * raw * gain);
            *lamp = (color * level).extend(0.0);
        }
        // How much of the lamp's light on each is the wall lamp's instead.
        let read = |thing: &Shown| {
            thing.pages.as_ref().filter(|_| self.seated && !self.mixed).map_or(0.0, |pages| pages.light)
        };
        let wall_lamp = Lamp::Wall.bulb(shapes).at;
        // As it was last lit.
        let by_wall = |i: usize| {
            let body = bodies.iter().position(|&body| body == i);
            let by = body.map(|body| self.model.baked.lamps[body]);
            let by = by.or(self.things.values()[i].lit.as_ref().map(|lit| lit.shade.by));
            by == Some(Lamp::Wall)
        };
        let share = |i: usize| (by_wall(i), read(&self.things.values()[i]));
        let wall_level = self.lights[WALL_LAMP - 1] as u32 as f32;
        // The street's.
        let has_street = shapes.lights.get(1).is_some_and(|light| light.picture.is_none());
        let night = night * (self.lights[0] && has_street) as u32 as f32;
        // What the lights that are on leave on what is at a top, and how much of the desk lamp's gets there.
        let around = |top: usize| {
            let others = shapes.lights.iter().zip(&lamps).skip(1);
            let others = others.map(|(light, lamp)| lamp.truncate() * light.ambient.get(top).copied().unwrap_or(0.0));
            let own = &shapes.lights.first().map_or(&[][..], |light| &light.ambient[..]);
            let share = own.get(top).zip(own.first()).map_or(1.0, |(at, desk)| (at / desk.max(1e-6)).min(1.0));
            (others.sum::<Vec3>() * (!self.mixed) as u32 as f32, share)
        };
        let place_of = |id: ThingId| self.things.position(id);
        let pointed = self.pointed.map(place_of);
        let pointed_part = self.pointed_part.map(|(id, part)| (place_of(id), part));
        let desk = [table.min.with_y(table.max.y), table.max - table.min].map(|v| v.extend(0.0));
        let tv = shapes.tv.as_ref().map(|tv| tv.pose(place));
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let matrix = scene::view_projection(view.position, view.rotation, view.tan, NEAR);
            let size = scene::SCREEN_SIZE;
            let shown = Vec4::new(size.x, size.y, picture as u32 as f32, off as u32 as f32);
            let mut uniforms = Vec::with_capacity(STRIDE as usize * (poses.len() + 4));
            let tints = self.things.values().iter().enumerate().map(|(i, thing)| {
                thing.tint.extend((pointed == Some(i)) as u32 as f32)
            });
            let tints = tints.zip((0..self.things.len()).map(share));
            let tints = std::iter::once((Vec3::ONE.extend(0.0), (false, 0.0))).chain(tints);
            let highlit = |i: usize| (self.things.values()[i].tint.extend(1.0), share(i));
            // Of the room, the things, the ghosts and the pointed part, as below.
            let screen_middle = poses[screen].at(scene::SCREEN_CENTER);
            let highlight = |i: usize| {
                let thing = &self.things.values()[i];
                (thing.highlight(self.mixed), thing.screen_highlight(&poses[i], screen_middle))
            };
            let highlights = std::iter::once((1.0, 1.0))
                .chain((0..self.things.len()).map(highlight))
                .chain(self.ghosts.iter().map(|(id, _)| highlight(place_of(*id))))
                .chain(pointed_part.map(|(i, _)| highlight(i)));
            let ghosts = self.ghosts.iter().map(|(id, pose)| (pose, highlit(place_of(*id))));
            let part = pointed_part.map(|(i, _)| (&poses[i], highlit(i)));
            let tv_slot = 1 + poses.len() + self.ghosts.len() + pointed_part.iter().count();
            let plain = (Vec3::ONE.extend(0.0), (false, 0.0));
            let places = std::iter::once(place).chain(poses).zip(tints).chain(ghosts).chain(part);
            let places = places.chain(tv.as_ref().map(|pose| (pose, plain)));
            let highlights = highlights.chain(tv.as_ref().map(|_| (1.0, 1.0)));
            for ((pose, (tint, (by_wall, read))), (highlight, screen_highlight)) in places.zip(highlights) {
                let own = Mat4::from_scale_rotation_translation(
                    Vec3::splat(pose.scale),
                    pose.rotation,
                    pose.position,
                );
                let eye_at = pose.find(view.position).extend(self.mixed as u32 as f32);
                let bulb = if by_wall || read > 0.0 { wall_lamp } else { shapes.bulb.at };
                let bulb = pose.find(place.at(bulb));
                let from = if by_wall {
                    bulb.normalize_or(Vec3::Y) * FROM.length()
                } else {
                    pose.within(place).rotation.inverse() * FROM
                };
                let level = if by_wall { 1.0 } else { read };
                let (around, share) = around(shapes.nearest_top(place.find(pose.position)));
                let level = self.level * share + (wall_level - self.level * share) * level;
                let screen_at = pose.find(screen_middle);
                uniforms.extend_from_slice(bytemuck::bytes_of(&Uniforms {
                    view_projection: matrix * own,
                    screen: shown,
                    eye: eye_at,
                    dirt_light: self.dirt_light.extend(level),
                    patches,
                    desk,
                    night: (night + around).extend(0.0),
                    towards: from.extend(0.0),
                    tint,
                    bulb: bulb.extend(highlight + (1.0 - highlight) * read),
                    screen_at: screen_at.extend(screen_highlight),
                    picture: mean.extend(0.0),
                    hall,
                    lamps,
                }));
                uniforms.resize(uniforms.len().next_multiple_of(STRIDE as usize), 0);
            }
            queue.write_buffer(&eye.uniforms, 0, &uniforms);

            let mut encoder = xr.device.create_command_encoder(&Default::default());
            eye.target.draw(|target| {
                {
                    let mut pass = begin_eye(&mut encoder, self.color.as_ref(), &self.depth, target, background);
                    let own = |i: usize| [i as u32 * STRIDE as u32];
                    // What is in a hand first, then what is large, as they hide the rest.
                    let things = || self.things.values().iter().enumerate();
                    let held = things().filter(|(_, thing)| thing.is_held);
                    let large = things().filter(|(_, thing)| !thing.is_held && thing.is_body());
                    let small = things().filter(|(_, thing)| !thing.is_held && !thing.is_body());
                    let there = |(_, thing): &(usize, &Shown)| thing.there && !thing.object.hangs();
                    for (i, thing) in held.chain(large).chain(small).filter(there) {
                        let textures = textures_of(&self.textures, &thing.object.model);
                        let pipelines = &self.pipelines.object;
                        // Before the whole, which then does not cover it: it is as far away.
                        if let Some((_, part)) = pointed_part.filter(|(owner, _)| *owner == i) {
                            pass.set_bind_group(0, &eye.bind_group, &own(poses.len() + 1 + self.ghosts.len()));
                            pass.set_pipeline(if textures.is_some() { &pipelines.metal } else { &pipelines.plain });
                            if textures.is_some() {
                                pass.set_bind_group(1, textures, &[]);
                            }
                            thing.draw_part(&mut pass, part);
                        }
                        pass.set_bind_group(0, &eye.bind_group, &own(i + 1));
                        thing.draw(&mut pass, pipelines, textures);
                    }
                    pass.set_bind_group(0, &eye.bind_group, &own(0));
                    if let (Some(room), Some(shape)) = (&self.room, &self.model.scene.room) {
                        pass.set_vertex_buffer(0, room.vertices.slice(..));
                        pass.set_vertex_buffer(1, room.light.slice(..));
                        pass.set_index_buffer(room.indices.slice(..), wgpu::IndexFormat::Uint16);
                        for (surface, textures) in shape.surfaces().iter().zip(&room.textures) {
                            let kind = match surface {
                                // Off, it is a thing like others.
                                surface if surface.texture == "bulb" => if self.level > 0.0 { 5 } else { 0 },
                                room::Surface { lit: false, .. } => 2,
                                surface if surface.texture == "Desk" => 3,
                                room::Surface { both_sides, .. } => *both_sides as usize,
                            };
                            pass.set_pipeline(&self.pipelines.room[kind]);
                            pass.set_bind_group(1, textures, &[]);
                            for indices in room.rest(surface.indices.map(|i| i as u32)) {
                                pass.draw_indexed(indices, surface.base as i32, 0..1);
                            }
                        }
                        pass.set_pipeline(&self.pipelines.room[4]);
                        for (sheet, textures) in &room.posters {
                            pass.set_bind_group(1, textures, &[]);
                            pass.draw_indexed(sheet.clone(), 0, 0..1);
                        }
                        for (_, thing) in things().filter(|(_, thing)| thing.there) {
                            if let Some(hung) = &thing.hung {
                                hung.draw(&mut pass, thing);
                            }
                        }
                    }
                    for (i, (thing, _)) in self.ghosts.iter().enumerate() {
                        let thing = &self.things[*thing];
                        let textures = textures_of(&self.textures, &thing.object.model);
                        let part = GHOST;
                        pass.set_blend_constant(wgpu::Color { r: part, g: part, b: part, a: part });
                        pass.set_bind_group(0, &eye.bind_group, &own(poses.len() + 1 + i));
                        thing.draw_ghost(&mut pass, &self.pipelines.ghost, textures);
                    }
                    pass.set_pipeline(&self.pipelines.hole);
                    if self.things.values()[phone].there {
                        pass.set_bind_group(0, &eye.bind_group, &own(phone + 1));
                        pass.set_vertex_buffer(0, self.hole.slice(..));
                        pass.draw(0..4, 0..1);
                    }
                    if !self.panes.is_empty() {
                        pass.set_bind_group(0, &eye.bind_group, &own(0));
                        pass.set_vertex_buffer(0, self.pane_corners.slice(..));
                        for i in 0..self.panes.len() as u32 {
                            pass.draw(4 * i..4 * i + 4, 0..1);
                        }
                    }
                    pass.set_bind_group(0, &eye.bind_group, &own(screen + 1));
                    pass.set_pipeline(&self.pipelines.glass);
                    pass.set_vertex_buffer(0, self.glass.slice(..));
                    pass.draw(0..4, 0..1);
                    // A projection has no glass.
                    if !shapes.is_hall() {
                        pass.set_pipeline(&self.pipelines.panel);
                        pass.draw(4..8, 0..1);
                    }
                    if tv.is_some() {
                        pass.set_bind_group(0, &eye.bind_group, &own(tv_slot));
                        pass.set_pipeline(&self.pipelines.glass);
                        pass.draw(0..4, 0..1);
                    }
                    for (i, thing) in things().filter(there) {
                        if let Some(lid) = thing.mesh.part("Lid_Clear") {
                            pass.set_bind_group(0, &eye.bind_group, &own(i + 1));
                            pass.set_pipeline(&self.pipelines.smoke);
                            thing.set_buffers(&mut pass);
                            pass.draw_indexed(lid, 0, 0..1);
                        }
                    }
                    pass.set_bind_group(0, &eye.bind_group, &own(0));
                    for (i, (text, _)) in (0..).zip(&self.notes) {
                        let mut pictures = self.note_pictures.iter();
                        let Some((_, picture)) = pictures.find(|(own, _)| own == text) else { continue };
                        pass.set_pipeline(&self.pipelines.note);
                        pass.set_bind_group(1, picture, &[]);
                        pass.set_vertex_buffer(0, self.note_corners.slice(..));
                        pass.draw(4 * i..4 * i + 4, 0..1);
                    }
                    draw_hands(&mut pass, &self.pipelines.hand, &self.hands);
                }
                xr.queue.submit([encoder.finish()]);
            })?;
        }
        Ok(())
    }

    fn write_notes(&mut self, xr: &Device, place: &Pose) {
        let notes = &self.notes;
        self.note_pictures.retain(|(own, _)| notes.iter().any(|(text, _)| text == own));
        for (text, _) in &self.notes {
            if !self.note_pictures.iter().any(|(own, _)| own == text) {
                let Picture { size, pixels } = note(text);
                let picture = self.picture(xr, size, &pixels);
                self.note_pictures.push((text.clone(), picture));
            }
        }
        let corners = self.notes.iter().flat_map(|(_, pose)| {
            let pose = pose.within(place);
            [(0.0, 1.0), (1.0, 1.0), (0.0, 0.0), (1.0, 0.0)].map(|(u, v)| {
                let at = (Vec2::new(u, v) - 0.5) * NOTE_SIZE;
                let at = pose.at(Vec3::new(at.x, NOTE_HEIGHT, at.y));
                [at.x, at.y, at.z, u, v]
            })
        });
        let corners = floats(corners.flatten());
        if !corners.is_empty() {
            xr.queue.write_buffer(&self.note_corners, 0, &corners);
        }
    }

    /// Have `draw_void` draw `objects`.
    pub(super) fn show(&mut self, xr: &Device, objects: Vec<&'static Object>) -> Result<()> {
        self.showing = objects.len();
        objects.into_iter().try_for_each(|object| self.show_one(xr, object))
    }

    fn show_one(&mut self, xr: &Device, object: &'static Object) -> Result<()> {
        let seen = self.shown.iter().position(|(shown, _)| std::ptr::eq(shown.object, object));
        let shown = match seen {
            Some(i) => self.shown.remove(i),
            None => {
                let textures = match textures_of(&self.textures, &object.model) {
                    Some(textures) => textures.clone(),
                    None => self.textures(xr, &object.model)?.context("no textures")?,
                };
                (Shown::new(&xr.device, object)?, textures)
            }
        };
        self.shown.push(shown);
        Ok(())
    }

    pub(super) fn clear_shown(&mut self) {
        self.shown.clear();
    }

    /// Draw what `views` see of the setup picker: the objects that `show` got, their box, and
    /// a hole for the buttons.
    pub(super) fn draw_void(&mut self, xr: &Device, views: &[View], void: &Void) -> Result<()> {
        let things = &self.shown[self.shown.len().saturating_sub(self.showing)..];
        let (at, buttons) = (void.thing(), void.buttons());
        let panel = Pose { position: buttons.center, rotation: buttons.rotation, scale: 1.0 };
        let hole = buffer(&xr.device, &hole(buttons.size - VOID_INSET, Quat::IDENTITY), wgpu::BufferUsages::VERTEX);
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let matrix = scene::view_projection(view.position, view.rotation, view.tan, NEAR);
            let size = scene::SCREEN_SIZE;
            let mut uniforms = Vec::with_capacity(STRIDE as usize * (3 + things.len()));
            let (stand, own) = (void.stand(), things.iter().map(|(thing, _)| at.put(&thing.object.start())));
            let poses: Vec<_> = [void.place, panel, stand].into_iter().chain(own).collect();
            for pose in &poses {
                let own = Mat4::from_scale_rotation_translation(
                    Vec3::splat(pose.scale),
                    pose.rotation,
                    pose.position,
                );
                let [key, fill] = [VOID_KEY, VOID_FILL].map(|light| pose.find(void.place.at(light)));
                let towards = (key - pose.find(at.position)).normalize() * VOID_RELIEF;
                uniforms.extend_from_slice(bytemuck::bytes_of(&Uniforms {
                    view_projection: matrix * own,
                    screen: Vec4::new(size.x, size.y, 0.0, 1.0),
                    eye: pose.find(view.position).extend(0.0),
                    night: VOID_NIGHT.extend(0.0),
                    towards: towards.extend(0.0),
                    tint: Vec3::ONE.extend(0.0),
                    bulb: key.extend(0.0),
                    screen_at: fill.extend(1.0),
                    picture: VOID_FILL_COLOR.extend(0.0),
                    ..Default::default()
                }));
                uniforms.resize(uniforms.len().next_multiple_of(STRIDE as usize), 0);
            }
            xr.queue.write_buffer(&eye.uniforms, 0, &uniforms);

            let mut encoder = xr.device.create_command_encoder(&Default::default());
            eye.target.draw(|target| {
                {
                    let mut pass = begin_eye(&mut encoder, self.color.as_ref(), &self.depth, target, wgpu::Color::BLACK);
                    let own = |i: u32| [i * STRIDE as u32];
                    for (i, (thing, textures)) in things.iter().enumerate() {
                        pass.set_bind_group(0, &eye.bind_group, &own(3 + i as u32));
                        thing.draw(&mut pass, &self.pipelines.void, Some(textures));
                        if thing.object.role == Role::Screen {
                            pass.set_pipeline(&self.pipelines.glass);
                            pass.set_vertex_buffer(0, self.glass.slice(..));
                            pass.draw(0..4, 0..1);
                            pass.set_pipeline(&self.pipelines.panel);
                            pass.draw(4..8, 0..1);
                        }
                    }
                    pass.set_pipeline(&self.pipelines.stand);
                    pass.set_bind_group(0, &eye.bind_group, &own(2));
                    pass.set_vertex_buffer(0, self.stand.slice(..));
                    pass.draw(0..36, 0..1);
                    pass.set_pipeline(&self.pipelines.hole);
                    pass.set_bind_group(0, &eye.bind_group, &own(1));
                    pass.set_vertex_buffer(0, hole.slice(..));
                    pass.draw(0..4, 0..1);
                    pass.set_bind_group(0, &eye.bind_group, &own(0));
                    draw_hands(&mut pass, &self.pipelines.hand, &self.hands);
                }
                xr.queue.submit([encoder.finish()]);
            })?;
        }
        Ok(())
    }

    /// What each eye was last drawn on.
    pub(super) fn targets(&self) -> impl Iterator<Item = &Target> {
        self.eyes.iter().map(|eye| &eye.target)
    }

    /// Follow the settings.
    pub(super) fn update_quality(&mut self, xr: &Device) -> Result<()> {
        let old = std::mem::replace(&mut self.quality, Quality::wanted(xr));
        let new = self.quality;
        if new.samples != old.samples || new.shader != old.shader {
            let layouts = [&self.layout, &self.texture_layout, &self.room_layout];
            self.pipelines = Pipelines::new(xr, &new, layouts);
        }
        if new.samples != old.samples || new.resolution != old.resolution {
            self.resize(xr)?;
        }
        Ok(())
    }

    /// Follow `Device::eye_size`.
    pub(super) fn resize(&mut self, xr: &Device) -> Result<()> {
        // The old ones may still be drawn on.
        xr.device.poll(wgpu::PollType::wait_indefinitely())?;
        let size = xr.eye_size(self.quality.resolution);
        for eye in &mut self.eyes {
            eye.target = Target::new(xr, size)?;
        }
        self.color = color_attachment(xr, size, self.quality.samples);
        self.depth = attachment(xr, DEPTH, size, self.quality.samples);
        Ok(())
    }
}
