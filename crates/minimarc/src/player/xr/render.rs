//! Draws the room around the screen, once for each eye.

use std::ops::Range;
use std::thread::JoinHandle;

use wgpu::util::DeviceExt;

use glam::Mat4;

use super::scene::{self, Baked, Lamp, Placed, Scene};
use super::*;
use crate::documents::{Document, Picture};
use crate::drawing::with_levels;
use crate::player::book::{Part, Shape};
use crate::player::{pack, posters, room};
use crate::settings::Shader;
use objects::{Object, Role};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Bytes of the shader's `Uniforms`.
const UNIFORMS: u64 = 512;
/// How many things can be made after the start.
const SPARE: u64 = 320;
/// How many things are lit again in a frame: a full box that moves, or a monitor among many, has too many.
const LIT_AT_ONCE: usize = 4;
/// What is added to the light on a document in the hand, which is too dim to read away from the lamp.
const READING: Vec3 = Vec3::new(0.5, 0.45, 0.37);
/// The same where one sits to read, from the wall lamp, and which of `Shapes::lights` that is.
const READING_BY_WALL: Vec3 = Vec3::new(0.58, 0.44, 0.28);
const WALL_LAMP: usize = 2;
/// How much of the ghost covers what is behind it.
const GHOST: f64 = 0.5;
/// From one thing's to the next one's.
const STRIDE: u64 = 512;
pub(super) const NEAR: f32 = 0.02;
/// How much smaller the phone's hole is than the UI, or what is behind shows
/// between them.
const HOLE_INSET: f32 = 0.001;
/// The keyboard's keys are seen at a slant.
const ANISOTROPY: u16 = 4;
/// From how far away the screen's highlight gets weaker.
const SHINE_NEAR: f32 = 0.5;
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
/// The larger, the faster a key gets where it goes.
const KEY_SPEED: f32 = 45.0;

const DESK_SHADE: wgpu::Extent3d = wgpu::Extent3d {
    width: scene::DESK_SHADE.0 as u32,
    height: scene::DESK_SHADE.1 as u32,
    depth_or_array_layers: 1,
};

/// The dirt on the glass, from `models/glass.py`.
const DIRT: &[u8] = include_bytes!("../../../models/glass.png");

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

/// `Scene::bake_desk`.
struct Desk {
    placed: Placed,
    fine: bool,
    shade: Vec<u8>,
}

impl Desk {
    fn new(scene: &Scene, placed: Placed, threads: usize) -> Self {
        let fine = crate::settings::get().fine_shadows;
        let shade = scene.bake_desk(&placed, fine, threads);
        Self { placed, fine, shade }
    }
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
    fn new(mixed: bool, things: &Things<Shown>) -> Self {
        let started = Instant::now();
        let bodies = things.iter();
        let bodies = bodies.filter(|(_, thing)| thing.is_body() && thing.there);
        let bodies: Vec<_> = bodies.map(|(i, _)| i).collect();
        let own = bodies.iter().map(|&i| (things[i].object, &things[i].mesh));
        let scene = Scene::new(mixed, &own.collect::<Vec<_>>());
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

/// The drawn room.
struct Interior {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// `Baked::room`.
    light: wgpu::Buffer,
    /// Those of each of `Room::surfaces`.
    textures: Vec<wgpu::BindGroup>,
    /// The indices of each picture on the wall, and its textures as above.
    posters: Vec<(Range<u32>, wgpu::BindGroup)>,
    /// How far out each of `Shapes::drawers` is drawn, and its vertices when shut.
    drawers: Vec<(f32, Vec<u8>)>,
    /// Which one it is.
    location: crate::settings::Location,
}

impl Interior {
    fn new(xr: &Device, layout: &wgpu::BindGroupLayout, room: &room::Room) -> Result<Self> {
        let started = Instant::now();
        let load = |name: &str| astc_texture(xr, room.texture(name)?.texture(), true);
        let light = load("light")?;
        // A hall has no lamp to turn off.
        let night = load("night").unwrap_or_else(|_| light.clone());
        let group = |color: &wgpu::TextureView| {
            let entry = |binding, view| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            };
            xr.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("room"),
                layout,
                entries: &[entry(0, color), entry(1, &light), entry(2, &night)],
            })
        };
        let textures = room.surfaces().iter();
        let textures = textures.map(|surface| Ok(group(&load(&surface.texture)?)));
        let textures = textures.collect::<Result<_>>()?;
        let hung = room.surfaces().iter().any(|s| s.texture == "posters");
        let slots = if hung { posters::slots()? } else { Vec::new() };
        let pictures = posters::load(&slots);
        let rects: Vec<_> = pictures.iter().map(|p| slots[p.slot].uv).collect();
        let (vertices, sheets) = room.sheets(&rects);
        let posters = pictures.iter().zip(sheets).map(|(picture, sheet)| {
            let color = astc_texture(xr, picture.texture(), true)?;
            Ok((sheet.start as u32..sheet.end as u32, group(&color)))
        });
        let posters = posters.collect::<Result<_>>()?;
        info!("loaded the room in {:?}", started.elapsed());
        let size = (room.positions.len() * size_of::<scene::RoomLight>()) as u64;
        let drawers = room::shapes().drawers.iter();
        let shut = |[start, end]: [usize; 2]| vertices[start * room::VERTEX_SIZE..end * room::VERTEX_SIZE].to_vec();
        let drawers = drawers.map(|drawer| (0.0, shut(drawer.vertices))).collect();
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        Ok(Self {
            drawers,
            vertices: buffer(&xr.device, &vertices, usage),
            indices: buffer(&xr.device, room.indices(), wgpu::BufferUsages::INDEX),
            light: changing(&xr.device, size),
            textures,
            posters,
            location: room::location(),
        })
    }

    /// The parts of `indices` that are not a picture's.
    fn rest(&self, [start, end]: [u32; 2]) -> impl Iterator<Item = Range<u32>> {
        let inside = |sheet: &&Range<u32>| start <= sheet.start && sheet.end <= end;
        let sheets = self.posters.iter().map(|(sheet, _)| sheet);
        let mut sheets: Vec<_> = sheets.filter(inside).cloned().collect();
        sheets.sort_by_key(|sheet| sheet.start);
        let starts = std::iter::once(start).chain(sheets.clone().into_iter().map(|s| s.end));
        let ends = sheets.into_iter().map(|s| s.start).chain([end]);
        starts.zip(ends).map(|(start, end)| start..end)
    }
}

fn astc_texture(xr: &Device, from: pack::Texture, srgb: bool) -> Result<wgpu::TextureView> {
    let size = (from.size, from.size);
    #[cfg(not(target_os = "android"))]
    if !xr
        .device
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC)
    {
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        return Ok(texture(xr, size, format, &from.decode()?));
    }
    let format = wgpu::TextureFormat::Astc {
        block: match from.block {
            4 => wgpu::AstcBlock::B4x4,
            8 => wgpu::AstcBlock::B8x8,
            other => anyhow::bail!("blocks of {other}"),
        },
        channel: if srgb {
            wgpu::AstcChannel::UnormSrgb
        } else {
            wgpu::AstcChannel::Unorm
        },
    };
    Ok(texture(xr, size, format, from.data))
}

fn changing(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("loose"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// The computers' nodes for what VICE and amiberry number so.
const LEDS: [&str; 3] = ["LED_Power", "LED_Floppy", "LED_HardDisk"];

/// Where something and the monitor are, and its shade with the bodies at `placed`.
struct Lit {
    pose: Pose,
    monitor: Pose,
    placed: Placed,
    shade: scene::Shade,
}

/// The pictures of a document.
struct Pages {
    /// The indices of each of `Part::ALL`, and the page on it.
    parts: Vec<Range<u32>>,
    pages: [Option<usize>; Part::ALL.len()],
    cover: wgpu::BindGroup,
    spine: Option<wgpu::BindGroup>,
    rear: wgpu::BindGroup,
    edges: wgpu::BindGroup,
    blank: wgpu::BindGroup,
    /// Those that are there, while it is open.
    inside: Vec<(usize, wgpu::BindGroup)>,
    /// How much of `READING` it has, of 1.
    light: f32,
    /// The positions and the surface of the closed one, for a ghost.
    closed: [wgpu::Buffer; 2],
}

impl Pages {
    fn picture(&self, part: usize) -> &wgpu::BindGroup {
        match Part::ALL[part] {
            Part::Cover => &self.cover,
            Part::Spine => self.spine.as_ref().unwrap_or(&self.cover),
            Part::Rear => &self.rear,
            Part::Edges => &self.edges,
            _ => {
                let page = self.pages[part];
                let own = self.inside.iter().find(|(own, _)| Some(*own) == page);
                own.map_or(&self.blank, |(_, picture)| picture)
            }
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass, pipelines: &ObjectPipelines, shines: bool) {
        for (i, indices) in self.parts.iter().enumerate() {
            let is_outside = matches!(Part::ALL[i], Part::Cover | Part::Spine | Part::Rear | Part::Edges);
            pass.set_pipeline(if is_outside && shines { &pipelines.paper } else { &pipelines.page });
            pass.set_bind_group(1, self.picture(i), &[]);
            pass.draw_indexed(indices.clone(), 0, 0..1);
        }
    }
}

/// The sides of a pile of sheets, seen from close up.
fn sheets() -> Picture {
    const SIZE: (u32, u32) = (256, 4);
    let line = |x: u32| {
        let shade = 222 - (x.wrapping_mul(2654435761) >> 27) as u8;
        [shade, shade, shade - 8, 255]
    };
    let pixels = (0..SIZE.1).flat_map(|_| (0..SIZE.0).flat_map(line)).collect();
    Picture { size: SIZE, pixels: with_levels(pixels, SIZE.0, SIZE.1) }
}

/// For what a thing is made of, `plain` being what has no textures.
struct ObjectPipelines {
    plastic: wgpu::RenderPipeline,
    metal: wgpu::RenderPipeline,
    paper: wgpu::RenderPipeline,
    /// Paper without highlights.
    page: wgpu::RenderPipeline,
    plain: wgpu::RenderPipeline,
}

/// One of `Room::things`, on the GPU.
struct Shown {
    object: &'static Object,
    /// It is drawn.
    there: bool,
    /// It is in a hand.
    is_held: bool,
    /// It is in a holder or the bookcase.
    is_stored: bool,
    mesh: pack::Mesh,
    keys: Vec<scene::Key>,
    /// How far down each of them is.
    depths: Vec<f32>,
    /// They change with what is pressed.
    positions: wgpu::Buffer,
    /// Which of `LEDS` are on, once that is known.
    leds: Option<u16>,
    surface: wgpu::Buffer,
    /// Those of `mesh`, then the same but its label's again, what has metal in it last.
    indices: wgpu::Buffer,
    /// Where the second ones start, the metal among them, and their end.
    sorted: [u32; 3],
    light: wgpu::Buffer,
    /// What `light` is for, if it is not a body.
    lit: Option<Lit>,
    /// The colour of its plastic.
    tint: Vec3,
    /// The picture of its label.
    label: Option<wgpu::BindGroup>,
    /// Of a document.
    pages: Option<Pages>,
    /// Of a magazine holder or a disk box: it is near, and which of its stand-ins are drawn.
    rack: Option<(bool, Range<usize>)>,
}

/// How many indices a holder's model has for each thing in it.
const STANDIN: u32 = 30;

impl Shown {
    fn new(device: &wgpu::Device, object: &'static Object) -> Result<Self> {
        Ok(Self::with_mesh(device, object, pack::Mesh::new(object)?))
    }

    fn with_mesh(device: &wgpu::Device, object: &'static Object, mesh: pack::Mesh) -> Self {
        let keys = if object.role == Role::Keys {
            scene::keys(object, &mesh)
        } else {
            Vec::new()
        };
        let vertex = wgpu::BufferUsages::VERTEX;
        let mut indices = mesh.indices.clone();
        let label = mesh.label().map_or(indices.len(), |label| label.start as usize);
        let triangles = mesh.indices[..label].as_chunks::<3>().0.iter();
        let (metal, plain): (Vec<&[u16; 3]>, Vec<_>) = triangles.partition(|corners| mesh.is_metal(*corners));
        indices.extend(plain.into_iter().flatten());
        let metals = indices.len();
        indices.extend(metal.into_iter().flatten());
        let sorted = [mesh.indices.len(), metals, indices.len()].map(|i| i as u32);
        // Buffers are written in fours.
        indices.resize(indices.len().next_multiple_of(2), 0);
        let light = (mesh.positions.len() * size_of::<scene::Light>()) as u64;
        let mut open = mesh.positions.clone();
        if let Some(lock) = object.zone.as_ref().and_then(|zone| zone.lock.as_ref())
            && let Some(part) = mesh.parts.iter().find(|part| Some(&part.name) == lock.node.as_ref())
        {
            for at in &mut open[part.range()] {
                *at = part.position + lock.turn(0.0) * (*at - part.position);
            }
        }
        Self {
            object,
            there: true,
            is_held: false,
            is_stored: false,
            depths: vec![0.0; keys.len()],
            keys,
            positions: buffer(
                device,
                vectors(&open),
                vertex | wgpu::BufferUsages::COPY_DST,
            ),
            leds: None,
            surface: buffer(device, &mesh.surface, vertex | wgpu::BufferUsages::COPY_DST),
            indices: buffer(
                device,
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            ),
            sorted,
            light: changing(device, light),
            lit: None,
            tint: Vec3::ONE,
            label: None,
            pages: None,
            rack: (object.is_holder() || object.is_disk_box()).then_some((false, 0..0)),
            mesh,
        }
    }

    fn highlight(&self, mixed: bool) -> f32 {
        self.lit.as_ref().filter(|_| !mixed).map_or(1.0, |lit| lit.shade.highlight)
    }

    /// How bright the highlight of a screen at `screen` is on it, at `pose`.
    fn screen_highlight(&self, pose: &Pose, screen: Vec3) -> f32 {
        let away = pose.at(self.object.bounds().middle()).distance(screen);
        let shade = self.lit.as_ref().map_or(1.0, |lit| lit.shade.screen);
        shade * (SHINE_NEAR / away.max(SHINE_NEAR)).powi(2)
    }

    /// It throws shadows, and its light is baked.
    fn is_body(&self) -> bool {
        !self.object.blocks.is_empty()
    }

    /// It has light, but for another place of it, or of the bodies.
    fn is_stale(&self, pose: &Pose, model: &Model) -> bool {
        self.lit.as_ref().filter(|_| self.there && !self.is_body()).is_some_and(|lit| {
            lit.pose != *pose
                || lit.monitor != *model.scene.monitor(&model.placed)
                || (model.still && lit.placed != model.placed)
        })
    }

    /// Light it where it is, in the scene, if it is not a body.
    /// `by` is its lamp.
    fn place(&mut self, queue: &wgpu::Queue, pose: Pose, by: Lamp, model: &Model, mixed: bool, seated: bool) {
        if self.is_body() || !self.there {
            return;
        }
        let placed = &model.placed;
        let monitor = model.scene.monitor(placed);
        let here = self.lit.as_mut().filter(|lit| lit.pose == pose && lit.shade.by == by);
        // With many of them it takes too long for each frame that a body is carried.
        if let Some(lit) = here
            && (!model.still || lit.placed == *placed)
        {
            if lit.monitor == *monitor {
                return;
            }
            lit.monitor = *monitor;
        } else {
            let shade = model.scene.shade(placed, self.object.bounds(), &pose, by);
            let new = Lit { pose, monitor: *monitor, placed: placed.clone(), shade };
            let old = self.lit.replace(new);
            if old.is_some_and(|o| o.pose == pose && o.monitor == *monitor && o.shade == shade) {
                return;
            }
        }
        let mut shade = self.lit.as_ref().expect("just set").shade;
        let by_wall = by == Lamp::Wall;
        let page = self.pages.as_ref().map_or(0.0, |pages| pages.light);
        if by_wall && !mixed {
            // `READING_BY_WALL` has it.
            shade.lamp *= 1.0 - page;
        }
        // The phone and a page are large and flat.
        let points = if self.object.role == Role::Ui || self.object.is_document() { 2 } else { 1 };
        let mut light = scene::light_alone(&self.mesh, &pose, monitor, shade, mixed, points);
        let reading = if seated || by_wall { READING_BY_WALL } else { READING };
        if let Some(pages) = self.pages.as_ref().filter(|pages| pages.light > 0.0 && !mixed) {
            light.iter_mut().for_each(|light| scene::add_light(light, reading * pages.light));
        }
        queue.write_buffer(&self.light, 0, bytemuck::cast_slice(&light));
    }

    fn set_buffers(&self, pass: &mut wgpu::RenderPass) {
        pass.set_vertex_buffer(0, self.positions.slice(..));
        pass.set_vertex_buffer(1, self.surface.slice(..));
        pass.set_vertex_buffer(2, self.light.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
    }

    fn draw_part(&self, pass: &mut wgpu::RenderPass, part: PointedPart) {
        let indices = match part {
            PointedPart::Node(node) => self.mesh.part(node),
            PointedPart::Key(key) => self.keys.get(key).map(|key| self.mesh.indices_of(&key.vertices)),
        };
        self.set_buffers(pass);
        if let Some(indices) = indices {
            pass.draw_indexed(indices, 0, 0..1);
        }
    }

    /// All but its label, then that with its own picture.
    fn draw(&self, pass: &mut wgpu::RenderPass, pipelines: &ObjectPipelines, textures: Option<&wgpu::BindGroup>) {
        self.set_buffers(pass);
        if let Some(pages) = &self.pages {
            return pages.draw(pass, pipelines, !self.is_stored);
        }
        if textures.is_none() {
            pass.set_pipeline(&pipelines.plain);
            return pass.draw_indexed(0..self.mesh.indices.len() as u32, 0, 0..1);
        }
        pass.set_bind_group(1, textures, &[]);
        let [plastic, metal, end] = self.sorted;
        pass.set_pipeline(&pipelines.plastic);
        if let Some((near, magazines)) = &self.rack {
            let shell: &[&str] = match near {
                _ if self.object.is_disk_box() => &["Base", "Lid"],
                true => &["Shell"],
                false => &["Shell_Far"],
            };
            let shell = shell.iter().filter_map(|node| self.mesh.part(node));
            let each = shelf::disk_box(&self.object.model).map_or(STANDIN, |own| own.standin);
            let magazines = self.mesh.part("Standin").map(|all| {
                let at = |i: usize| (all.start + i as u32 * each).min(all.end);
                at(magazines.start)..at(magazines.end)
            });
            for indices in shell.chain(magazines) {
                pass.draw_indexed(indices, 0, 0..1);
            }
        } else {
            pass.draw_indexed(plastic..metal, 0, 0..1);
        }
        if metal < end && self.rack.is_none() {
            pass.set_pipeline(&pipelines.metal);
            pass.draw_indexed(metal..end, 0, 0..1);
        }
        if let Some(label) = self.mesh.label() {
            if let Some(picture) = &self.label {
                pass.set_bind_group(1, picture, &[]);
            }
            pass.set_pipeline(&pipelines.plastic);
            pass.draw_indexed(label, 0, 0..1);
        }
    }
}

impl Shown {
    /// Where it would go, a document closed.
    fn draw_ghost(&self, pass: &mut wgpu::RenderPass, pipelines: &ObjectPipelines, textures: Option<&wgpu::BindGroup>) {
        if self.object.is_disk_box() {
            // Its lid may be open, and shuts on the way.
            pass.set_bind_group(1, textures, &[]);
            pass.set_pipeline(&pipelines.plastic);
            return self.draw_part(pass, PointedPart::Node("Base"));
        }
        let Some(pages) = &self.pages else { return self.draw(pass, pipelines, textures) };
        self.set_buffers(pass);
        for (slot, buffer) in pages.closed.iter().enumerate() {
            pass.set_vertex_buffer(slot as u32, buffer.slice(..));
        }
        pages.draw(pass, pipelines, !self.is_stored);
    }
}

/// One of the user's hands.
struct Hand {
    mesh: hands::Mesh,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    seen: bool,
}

/// The size of a note, how far over a document's back it is, and its picture's.
const NOTE_SIZE: Vec2 = Vec2::new(0.09, 0.03);
const NOTE_HEIGHT: f32 = 0.05;
const NOTE_PIXELS: (u32, u32) = (384, 128);
/// Of its text, and of its round corners.
const NOTE_TEXT: f32 = 76.0;
const NOTE_CORNER: f32 = 28.0;

/// `text` in the middle of a plate, as `note_fragment` has them.
fn note(text: &str) -> Picture {
    use ab_glyph::{Font, ScaleFont};
    let (width, height) = NOTE_PIXELS;
    let size = Vec2::new(width as f32, height as f32);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for (y, x) in (0..height).flat_map(|y| (0..width).map(move |x| (y, x))) {
        let at = (Vec2::new(x as f32, y as f32) + 0.5 - size / 2.0).abs();
        let out = (at - size / 2.0 + NOTE_CORNER + 1.0).max(Vec2::ZERO).length() - NOTE_CORNER;
        pixels.extend([0, 0, 0, ((0.5 - out).clamp(0.0, 1.0) * 255.0) as u8]);
    }
    let font = ab_glyph::FontRef::try_from_slice(crate::FONT).expect("our own font");
    let long = |scale: f32| {
        let font = font.as_scaled(scale);
        text.chars().map(|c| font.h_advance(font.glyph_id(c))).sum::<f32>()
    };
    let scale = NOTE_TEXT * ((size.x - 2.0 * NOTE_CORNER) / long(NOTE_TEXT).max(1.0)).min(1.0);
    let scaled = font.as_scaled(scale);
    let base = (size.y + scaled.ascent() + scaled.descent()) / 2.0;
    let mut x = (size.x - long(scale)) / 2.0;
    for c in text.chars() {
        let id = scaled.glyph_id(c);
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(x, base));
        x += scaled.h_advance(id);
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let from = outline.px_bounds().min;
        outline.draw(|gx, gy, cover| {
            let (px, py) = (from.x as i32 + gx as i32, from.y as i32 + gy as i32);
            if (0..width as i32).contains(&px) && (0..height as i32).contains(&py) {
                let red = &mut pixels[((py as u32 * width + px as u32) * 4) as usize];
                *red = (*red).max((cover.min(1.0) * 255.0) as u8);
            }
        });
    }
    Picture { size: NOTE_PIXELS, pixels: with_levels(pixels, width, height) }
}

/// The corners of a hole for the UI: the phone's screen, or the setup picker's buttons.
fn hole(size: Vec2) -> Vec<u8> {
    let corners = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].map(|(x, y)| {
        let at = Vec2::new(x, y) * (size - HOLE_INSET);
        [at.x, at.y, 0.0, at.x, at.y]
    });
    floats(corners.into_iter().flatten())
}

/// The corners of the setup picker's box and their normals, from the middle of its top.
fn stand() -> Vec<u8> {
    let sides = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
    let corners = sides.into_iter().flat_map(|normal| {
        let (u, v) = normal.any_orthonormal_pair();
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y)| ((normal + u * x + v * y - Vec3::Y) * void::BOX / 2.0, normal))
    });
    floats(corners.flat_map(|(at, normal)| [at.to_array(), normal.to_array()].concat()))
}

/// What is lit up of a thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PointedPart {
    Node(&'static str),
    /// One of `Renderer::keys`.
    Key(usize),
}

/// What of the settings has to be made anew.
#[derive(Clone, Copy, PartialEq)]
struct Quality {
    shader: Shader,
    samples: u32,
    resolution: i32,
}

impl Quality {
    fn wanted(xr: &Device) -> Self {
        let settings = crate::settings::get();
        let any = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        let has_two = xr.device.features().contains(any);
        Self {
            shader: settings.shader,
            samples: if settings.msaa == 2 && !has_two { 4 } else { settings.msaa as u32 },
            resolution: settings.resolution,
        }
    }
}

struct Pipelines {
    /// For what is lit, the same seen from both sides, what shines, the desk, and the pictures on the walls.
    room: [wgpu::RenderPipeline; 6],
    note: wgpu::RenderPipeline,
    object: ObjectPipelines,
    ghost: ObjectPipelines,
    void: ObjectPipelines,
    stand: wgpu::RenderPipeline,
    /// How far away they are, then how they look: only the nearest of a hand shows.
    hand: [wgpu::RenderPipeline; 2],
    glass: wgpu::RenderPipeline,
    /// For the lid of a disk box.
    smoke: wgpu::RenderPipeline,
    hole: wgpu::RenderPipeline,
    panel: wgpu::RenderPipeline,
}

pub(super) struct Renderer {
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
    /// The window in the air, and its corners.
    pub(super) window: Option<Panel>,
    window_corners: wgpu::Buffer,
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

fn buffer(device: &wgpu::Device, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("scene"),
        contents,
        usage,
    })
}

fn floats(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_ne_bytes).collect()
}

fn vectors(values: &[Vec3]) -> &[u8] {
    bytemuck::cast_slice(values)
}

/// Those of a file.
fn textures_of<'a>(
    textures: &'a [(&'static str, wgpu::BindGroup)],
    model: &str,
) -> Option<&'a wgpu::BindGroup> {
    let mut textures = textures.iter();
    Some(&textures.find(|(own, _)| *own == model)?.1)
}

/// With smaller copies, or the specks flicker as the head moves.
fn dirt_texture(xr: &Device) -> Result<wgpu::TextureView> {
    let mut image = image::load_from_memory(DIRT)?.into_luma8();
    let (width, height) = image.dimensions();
    let levels = width.min(height).ilog2() + 1;
    let mut data = Vec::new();
    for level in 0..levels {
        if level > 0 {
            let (w, h) = (width >> level, height >> level);
            image = image::imageops::resize(&image, w, h, image::imageops::FilterType::Triangle);
        }
        data.extend_from_slice(image.as_raw());
    }
    Ok(texture(
        xr,
        (width, height),
        wgpu::TextureFormat::R8Unorm,
        &data,
    ))
}

/// `data` has all of its levels.
fn texture(
    xr: &Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    data: &[u8],
) -> wgpu::TextureView {
    let texture = xr.device.create_texture_with_data(
        &xr.queue,
        &wgpu::TextureDescriptor {
            label: Some("scene"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: width.min(height).ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        Default::default(),
        data,
    );
    texture.create_view(&Default::default())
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

/// Whether things are drawn with `cheap_fragment`. `property` or the environment go before the settings.
fn is_cheap(xr: &Device, shader: Shader) -> bool {
    #[cfg(target_os = "android")]
    let asked = device::property("cheap");
    #[cfg(not(target_os = "android"))]
    let asked = std::env::var("MINIMARC_CHEAP").ok().and_then(|on| on.parse::<f32>().ok());
    match (asked, shader) {
        (Some(on), _) => on != 0.0,
        // The Quest 2's.
        (_, Shader::Auto) => xr.device.adapter_info().name.contains("Adreno (TM) 650"),
        (_, shader) => shader == Shader::Cheap,
    }
}

/// What an eye is drawn on before it is resolved.
fn attachment(xr: &Device, format: wgpu::TextureFormat, (width, height): (u32, u32), samples: u32) -> wgpu::TextureView {
    let texture = xr.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("eye"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

fn color_attachment(xr: &Device, size: (u32, u32), samples: u32) -> Option<wgpu::TextureView> {
    (samples > 1).then(|| attachment(xr, FORMAT, size, samples))
}

impl Pipelines {
    /// The layouts are of the scene, of a thing's textures and of the room's.
    fn new(xr: &Device, quality: &Quality, [layout, texture_layout, room_layout]: [&wgpu::BindGroupLayout; 3]) -> Self {
        let device = &xr.device;
        let mut source = include_str!("scene.wgsl").to_string();
        if device.features().contains(wgpu::Features::SHADER_F16) {
            source = format!("enable f16;\n{}", source.replace("alias half = f32;", "alias half = f16;"));
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let with = |textures| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("textured"),
                bind_group_layouts: &[Some(layout), Some(textures)],
                immediate_size: 0,
            })
        };
        let (object_layout, interior_layout) = (with(texture_layout), with(room_layout));
        let pipeline =
            |vertex, fragment, buffers: &[Option<wgpu::VertexBufferLayout>], primitive, blend| {
                let layout = match fragment {
                    "object_fragment" | "metal_fragment" | "paper_fragment" | "page_fragment" | "cheap_fragment"
                    | "note_fragment" => {
                        &object_layout
                    }
                    "room_fragment" | "desk_fragment" | "poster_fragment" | "unlit_fragment" | "bulb_fragment" => {
                        &interior_layout
                    }
                    _ => &pipeline_layout,
                };
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(fragment),
                    layout: Some(layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(vertex),
                        buffers,
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(fragment),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: FORMAT,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive,
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH,
                        depth_write_enabled: Some(fragment != "smoke_fragment"),
                        depth_compare: Some(if fragment == "hand_fragment" {
                            wgpu::CompareFunction::GreaterEqual
                        } else {
                            wgpu::CompareFunction::Greater
                        }),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: quality.samples,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
            };
        const POSITION: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];
        const SURFACE: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
            1 => Snorm16x4, 2 => Snorm16x4, 3 => Float32x2, 4 => Unorm16x4
        ];
        const LIGHT: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
            5 => Unorm16x4, 6 => Unorm16x4, 7 => Unorm16x4, 8 => Unorm16x4, 9 => Unorm8x4
        ];
        const SCREEN: [wgpu::VertexAttribute; 2] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2];
        const HAND: [wgpu::VertexAttribute; 2] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        const ROOM: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm16x2];
        const ROOM_LIGHT: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![3 => Unorm16x4, 4 => Unorm16x4, 5 => Unorm16x4, 6 => Unorm16x2];
        let each = |array_stride, attributes| {
            Some(wgpu::VertexBufferLayout {
                array_stride,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes,
            })
        };

        let strip = wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        };

        let culled = wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        };

        let room_pipeline = |fragment, primitive| {
            let buffers = [
                each(room::VERTEX_SIZE as u64, &ROOM[..]),
                each(size_of::<scene::RoomLight>() as u64, &ROOM_LIGHT[..]),
            ];
            pipeline("room_vertex", fragment, &buffers, primitive, None)
        };

        let object_pipeline_of = |vertex, fragment, blend, primitive| {
            let buffers = [
                each(12, &POSITION[..]),
                each(pack::SURFACE_SIZE as u64, &SURFACE[..]),
                each(size_of::<scene::Light>() as u64, &LIGHT[..]),
            ];
            pipeline(vertex, fragment, &buffers, primitive, blend)
        };
        let object_pipeline = |vertex, fragment, blend| object_pipeline_of(vertex, fragment, blend, culled);

        let object_pipelines = |vertex, blend| ObjectPipelines {
            plastic: object_pipeline(vertex, "object_fragment", blend),
            metal: object_pipeline(vertex, "metal_fragment", blend),
            paper: object_pipeline(vertex, "paper_fragment", blend),
            page: object_pipeline(vertex, "page_fragment", blend),
            plain: object_pipeline(vertex, "plain_fragment", blend),
        };

        let cheap = is_cheap(xr, quality.shader);
        let thing_pipelines = |blend| {
            if !cheap {
                return object_pipelines("object_vertex", blend);
            }
            let textured = object_pipeline("cheap_vertex", "cheap_fragment", blend);
            ObjectPipelines {
                plastic: textured.clone(),
                metal: textured.clone(),
                paper: textured.clone(),
                page: textured,
                plain: object_pipeline("object_vertex", "plain_fragment", blend),
            }
        };

        let hand_pipeline = |blend| {
            let buffers = [each(24, &HAND[..])];
            let blend = Some(blend);
            pipeline(
                "hand_vertex",
                "hand_fragment",
                &buffers,
                Default::default(),
                blend,
            )
        };
        let nothing = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };

        let ghost = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor: wgpu::BlendFactor::OneMinusConstant,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };

        Self {
            room: [
                room_pipeline("room_fragment", culled),
                room_pipeline("room_fragment", Default::default()),
                room_pipeline("unlit_fragment", culled),
                room_pipeline("desk_fragment", culled),
                room_pipeline("poster_fragment", culled),
                room_pipeline("bulb_fragment", culled),
            ],
            note: pipeline(
                "glass_vertex",
                "note_fragment",
                &[each(20, &SCREEN)],
                strip,
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
            object: thing_pipelines(None),
            ghost: thing_pipelines(Some(ghost)),
            void: object_pipelines("void_vertex", None),
            stand: pipeline("stand_vertex", "plain_fragment", &[each(24, &HAND)], culled, None),
            hand: [
                hand_pipeline(wgpu::BlendState {
                    color: nothing,
                    alpha: nothing,
                }),
                hand_pipeline(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ],
            glass: pipeline(
                "glass_vertex",
                "glass_fragment",
                &[each(20, &SCREEN)],
                strip,
                None,
            ),
            smoke: object_pipeline_of(
                "object_vertex",
                "smoke_fragment",
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                Default::default(),
            ),
            hole: pipeline(
                "glass_vertex",
                "hole_fragment",
                &[each(20, &SCREEN)],
                strip,
                None,
            ),
            panel: pipeline(
                "panel_vertex",
                "panel_fragment",
                &[each(20, &SCREEN)],
                strip,
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
        }
    }
}

impl Renderer {
    pub(super) fn new(xr: &Device, mixed: bool, objects: Vec<&'static Object>) -> Result<Self> {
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
                size: STRIDE * (objects.len() as u64 + 4 + SPARE),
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
            thing.there = thing.object.is_there(mixed, computer);
        }
        let eyes = [eye()?, eye()?];
        let pipelines = Pipelines::new(xr, &quality, [&layout, &texture_layout, &room_layout]);
        let mut renderer = Self {
            model: Model::new(mixed, &things),
            room: None,
            desk_shade,
            things,
            hole: buffer(device, &hole(scene::PHONE_SCREEN), wgpu::BufferUsages::VERTEX),
            window: None,
            window_corners: changing(device, 4 * 20),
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

    /// Light the lamps of the computer that are in `on`, by the core's numbers, and put out its others.
    pub(super) fn light_leds(&mut self, queue: &wgpu::Queue, on: u16) {
        let has_lamps = |thing: &&mut Shown| thing.object.role == Role::Keys || thing.object.top.is_some();
        for computer in self.things.values_mut().iter_mut().filter(has_lamps).filter(|thing| thing.leds != Some(on)) {
            computer.leds = Some(on);
            for part in computer.mesh.parts.iter().filter(|part| part.name.starts_with("LED_")) {
                // The PS/2's is its floppy drive's.
                let name = if part.name == "LED_Disk" { "LED_Floppy" } else { &part.name };
                let led = LEDS.iter().position(|own| *own == name);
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
    pub(super) fn hit_key(&self, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        let keys = self.keys().iter().enumerate();
        keys.filter_map(|(i, key)| Some((i, key.hit(from, dir)?)))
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
        self.model = Model::new(mixed, &self.things);
        self.load_textures(xr)?;
        self.load_room(xr)?;
        self.light_bodies(&xr.queue);
        self.mixed = mixed;
        Ok(())
    }

    /// How many more things can be made.
    pub(super) fn spare(&self) -> usize {
        let made = self.things.values().iter().filter(|thing| thing.object.is_made());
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
        let mesh = pack::Mesh {
            parts: Vec::new(),
            positions: shape.positions.clone(),
            normals: shape.normals.clone(),
            surface: shape.surface.clone().into(),
            indices: shape.indices.clone(),
        };
        let shown = Shown::with_mesh(&xr.device, object, mesh);
        self.things.insert(id, Shown { there, pages: Some(pages), ..shown });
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
        let shown = &mut self.things[thing];
        queue.write_buffer(&shown.positions, 0, vectors(&shape.positions));
        queue.write_buffer(&shown.surface, 0, &shape.surface);
        shown.mesh.positions.clone_from(&shape.positions);
        shown.mesh.normals.clone_from(&shape.normals);
        shown.lit = None;
        if let Some(own) = &mut shown.pages {
            own.pages = pages;
            own.light = light;
        }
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
            .filter(|thing| thing.pages.is_none())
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
        let here = |loaded: &Interior| loaded.location == room::location();
        self.room = match (self.room.take().filter(here), &self.model.scene.room) {
            (None, Some(room)) => Some(Interior::new(xr, &self.room_layout, room)?),
            (loaded, room) => loaded.filter(|_| room.is_some()),
        };
        self.light_room(&xr.queue);
        self.light_desk(&xr.queue);
        Ok(())
    }

    /// Draw each of the room's drawers out by that share of its way.
    pub(super) fn slide_drawers(&mut self, queue: &wgpu::Queue, out: &[f32]) {
        let Some(room) = &mut self.room else { return };
        let drawers = room::shapes().drawers.iter().zip(out);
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
        self.dirt_light = scene::dirt_light(patches, self.mixed, self.level);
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
        let nearest = |i: usize| Lamp::nearest(of(&i).at(self.things.values()[i].object.bounds().middle()), shines);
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
        if let Some(window) = &self.window {
            let inset = Panel { size: window.size - VOID_INSET, ..*window };
            let corners = [Vec2::Y, Vec2::ONE, Vec2::ZERO, Vec2::X].map(|uv| {
                let at = place.find(inset.at(uv));
                [at.x, at.y, at.z, 0.0, 0.0]
            });
            queue.write_buffer(&self.window_corners, 0, &floats(corners.into_iter().flatten()));
        }
        let background = if self.mixed {
            wgpu::Color::TRANSPARENT
        } else {
            wgpu::Color::BLACK
        };
        let (patches, night) = scene::shine(&self.patches, self.mixed);
        let mean = patches.iter().sum::<Vec3>() / patches.len() as f32;
        let patches = patches.map(|p| p.extend(0.0));
        let shapes = room::shapes();
        let table = shapes.table();
        let raw = self.patches.iter().sum::<Vec3>() / self.patches.len() as f32;
        let hall = (raw * shapes.big).extend(shapes.is_hall() as u32 as f32);
        let levels = std::iter::once(self.level).chain(self.lights.map(|on| on as u32 as f32));
        let mut lamps = [glam::Vec4::ZERO; 4];
        for ((lamp, light), level) in lamps.iter_mut().zip(&shapes.lights).zip(levels) {
            *lamp = (light.color * level).extend(0.0);
        }
        // How much of the lamp's light on each is the wall lamp's instead.
        let read = |thing: &Shown| {
            thing.pages.as_ref().filter(|_| self.seated && !self.mixed).map_or(0.0, |pages| pages.light)
        };
        let wall_lamp = Lamp::Wall.bulb().at;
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
        let night = night * self.lights[0] as u32 as f32;
        let place_of = |id: ThingId| self.things.position(id);
        let pointed = self.pointed.map(place_of);
        let pointed_part = self.pointed_part.map(|(id, part)| (place_of(id), part));
        let desk = [table.min.with_y(table.max.y), table.max - table.min].map(|v| v.extend(0.0));
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let matrix = scene::view_projection(view.position, view.rotation, view.tan, NEAR);
            let size = scene::SCREEN_SIZE;
            let shown = [size.x, size.y, picture as u32 as f32, off as u32 as f32];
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
            let places = std::iter::once(place).chain(poses).zip(tints).chain(ghosts).chain(part);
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
                let level = self.level + (wall_level - self.level) * level;
                let dirt_light = self.dirt_light.extend(level).to_array();
                let screen_at = pose.find(screen_middle);
                uniforms.extend(floats(
                    (matrix * own)
                        .to_cols_array()
                        .into_iter()
                        .chain(shown)
                        .chain(eye_at.to_array())
                        .chain(dirt_light)
                        .chain(patches.iter().chain(&desk).flat_map(|p| p.to_array()))
                        .chain(night.extend(0.0).to_array())
                        .chain(from.extend(0.0).to_array())
                        .chain(tint.to_array())
                        .chain(bulb.extend(highlight + (1.0 - highlight) * read).to_array())
                        .chain(screen_at.extend(screen_highlight).to_array())
                        .chain(mean.extend(0.0).to_array())
                        .chain(hall.to_array())
                        .chain(lamps.iter().flat_map(|l| l.to_array())),
                ));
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
                    let there = |(_, thing): &(usize, &Shown)| thing.there;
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
                    }
                    for (i, (thing, _)) in self.ghosts.iter().enumerate() {
                        let thing = &self.things[*thing];
                        let textures = textures_of(&self.textures, &thing.object.model);
                        if textures.is_some() || thing.pages.is_some() {
                            let part = GHOST;
                            pass.set_blend_constant(wgpu::Color { r: part, g: part, b: part, a: part });
                            pass.set_bind_group(0, &eye.bind_group, &own(poses.len() + 1 + i));
                            thing.draw_ghost(&mut pass, &self.pipelines.ghost, textures);
                        }
                    }
                    pass.set_bind_group(0, &eye.bind_group, &own(phone + 1));
                    pass.set_pipeline(&self.pipelines.hole);
                    pass.set_vertex_buffer(0, self.hole.slice(..));
                    pass.draw(0..4, 0..1);
                    if self.window.is_some() {
                        pass.set_bind_group(0, &eye.bind_group, &own(0));
                        pass.set_vertex_buffer(0, self.window_corners.slice(..));
                        pass.draw(0..4, 0..1);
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
        let hole = buffer(&xr.device, &hole(buttons.size - VOID_INSET), wgpu::BufferUsages::VERTEX);
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let matrix = scene::view_projection(view.position, view.rotation, view.tan, NEAR);
            let size = scene::SCREEN_SIZE;
            let off = [size.x, size.y, 0.0, 1.0];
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
                let vectors = [pose.find(view.position), Vec3::ZERO]
                    .into_iter()
                    // The screen's patches and the desk.
                    .chain([Vec3::ZERO; 14])
                    .chain([VOID_NIGHT, towards, Vec3::ONE, key])
                    .map(|v| v.extend(0.0))
                    .chain([fill.extend(1.0), VOID_FILL_COLOR.extend(0.0), glam::Vec4::ZERO]);
                uniforms.extend(floats(
                    (matrix * own)
                        .to_cols_array()
                        .into_iter()
                        .chain(off)
                        .chain(vectors.flat_map(|v| v.to_array())),
                ));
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
