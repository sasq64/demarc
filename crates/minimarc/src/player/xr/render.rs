//! Draws the room around the screen, once for each eye.

use std::ops::Range;
use std::thread::JoinHandle;

use wgpu::util::DeviceExt;

use glam::Mat4;

use super::scene::{self, Baked, Placed, Scene};
use super::*;
use crate::documents::{Document, Picture};
use crate::player::book::{Part, Shape};
use crate::player::{pack, posters, room};
use objects::{Object, Role};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
/// Bytes of the shader's `Uniforms`.
const UNIFORMS: u64 = 512;
/// How many things can be made after the start.
const SPARE: u64 = 64;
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

/// The scene, and the light on it.
struct Model {
    scene: Arc<Scene>,
    /// Which of `Renderer::things` its bodies are.
    bodies: Vec<usize>,
    baked: Baked,
    /// Its light with things somewhere else.
    baking: Option<JoinHandle<Baked>>,
    /// Where they were last drawn, and whether they were there before that too.
    placed: Placed,
    still: bool,
}

impl Model {
    fn new(mixed: bool, things: &[Shown]) -> Self {
        let started = Instant::now();
        let bodies = things.iter().enumerate();
        let bodies = bodies.filter(|(_, thing)| thing.is_body() && thing.there);
        let bodies: Vec<_> = bodies.map(|(i, _)| i).collect();
        let own = bodies.iter().map(|&i| (things[i].object, &things[i].mesh));
        let scene = Scene::new(mixed, &own.collect::<Vec<_>>());
        let start = |&i: &usize| things[i].object.start();
        let placed = Placed(bodies.iter().map(start).collect());
        let baked = scene.bake(placed.clone(), scene::cores());
        info!("baked the light in {:?}", started.elapsed());
        Self {
            scene: Arc::new(scene),
            bodies,
            baked,
            baking: None,
            placed,
            still: true,
        }
    }

    /// Have the bodies at `placed`, and once they are still the light for that. Whether there
    /// is new light.
    fn place(&mut self, placed: Placed) -> bool {
        let baked = self.baking.take_if(|baking| baking.is_finished());
        let lit = baked.is_some();
        if let Some(baked) = baked {
            self.baked = baked.join().expect("baking failed");
        }
        self.still = self.placed == placed;
        self.placed = placed;
        if self.still && self.baking.is_none() && !self.baked.placed.is_near(&self.placed) {
            let scene = self.scene.clone();
            // The rest are for the emulator and the display.
            let threads = (scene::cores() / 2).max(1);
            let placed = self.placed.clone();
            self.baking = Some(std::thread::spawn(move || scene.bake(placed, threads)));
        }
        lit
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
    /// Which one it is.
    location: crate::settings::Location,
}

impl Interior {
    fn new(xr: &Device, layout: &wgpu::BindGroupLayout, room: &room::Room) -> Result<Self> {
        let started = Instant::now();
        let load = |name: &str| astc_texture(xr, room.texture(name)?, true);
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
        Ok(Self {
            vertices: buffer(&xr.device, &vertices, wgpu::BufferUsages::VERTEX),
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

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        for (i, indices) in self.parts.iter().enumerate() {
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
    Picture { size: SIZE, pixels: made::with_levels(pixels, SIZE.0, SIZE.1) }
}

/// One of `Room::things`, on the GPU.
struct Shown {
    object: &'static Object,
    /// It is drawn.
    there: bool,
    mesh: pack::Mesh,
    keys: Vec<scene::Key>,
    /// How far down each of them is.
    depths: Vec<f32>,
    /// They change with what is pressed.
    positions: wgpu::Buffer,
    /// Which of `LEDS` are on, once that is known.
    leds: Option<u16>,
    surface: wgpu::Buffer,
    indices: wgpu::Buffer,
    light: wgpu::Buffer,
    /// What `light` is for, if it is not a body.
    lit: Option<Lit>,
    /// The colour of its plastic.
    tint: Vec3,
    /// Its own picture, and the indices that are drawn with it.
    label: Option<(wgpu::BindGroup, Range<u32>)>,
    /// Of a document.
    pages: Option<Pages>,
}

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
        // Buffers are written in fours.
        let mut indices = mesh.indices.clone();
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
            light: changing(device, light),
            lit: None,
            tint: Vec3::ONE,
            label: None,
            pages: None,
            mesh,
        }
    }

    /// It throws shadows, and its light is baked.
    fn is_body(&self) -> bool {
        !self.object.blocks.is_empty()
    }

    /// Light it where it is, in the scene, if it is not a body.
    fn place(&mut self, queue: &wgpu::Queue, pose: Pose, model: &Model, mixed: bool, seated: bool) {
        if self.is_body() || !self.there {
            return;
        }
        let placed = &model.placed;
        let monitor = model.scene.monitor(placed);
        let here = self.lit.as_mut().filter(|lit| lit.pose == pose);
        // With many of them it takes too long for each frame that a body is carried.
        if let Some(lit) = here
            && (!model.still || lit.placed == *placed)
        {
            if lit.monitor == *monitor {
                return;
            }
            lit.monitor = *monitor;
        } else {
            let shade = model.scene.shade(placed, self.object.bounds(), &pose);
            let new = Lit { pose, monitor: *monitor, placed: placed.clone(), shade };
            let old = self.lit.replace(new);
            if old.is_some_and(|o| o.pose == pose && o.monitor == *monitor && o.shade == shade) {
                return;
            }
        }
        let shade = self.lit.as_ref().expect("just set").shade;
        // The phone and a page are large and flat.
        let points = if self.object.role == Role::Ui || self.object.is_document() { 2 } else { 1 };
        let mut light = scene::light_alone(&self.mesh, &pose, monitor, shade, mixed, points);
        let reading = if seated { READING_BY_WALL } else { READING };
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
    fn draw(&self, pass: &mut wgpu::RenderPass) {
        self.set_buffers(pass);
        if let Some(pages) = &self.pages {
            return pages.draw(pass);
        }
        let all = self.mesh.indices.len() as u32;
        let rest = self.label.as_ref().map_or(all, |(_, label)| label.start);
        pass.draw_indexed(0..rest, 0, 0..1);
        if let Some((picture, label)) = &self.label {
            pass.set_bind_group(1, picture, &[]);
            pass.draw_indexed(label.clone(), 0, 0..1);
        }
    }
}

impl Shown {
    /// Where it would go, a document closed.
    fn draw_ghost(&self, pass: &mut wgpu::RenderPass) {
        let Some(pages) = &self.pages else { return self.draw(pass) };
        self.set_buffers(pass);
        for (slot, buffer) in pages.closed.iter().enumerate() {
            pass.set_vertex_buffer(slot as u32, buffer.slice(..));
        }
        pages.draw(pass);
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
    let font = ab_glyph::FontRef::try_from_slice(crate::ui::FONT).expect("our own font");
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
    Picture { size: NOTE_PIXELS, pixels: made::with_levels(pixels, width, height) }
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

pub(super) struct Renderer {
    model: Model,
    /// Unless `mixed`.
    room: Option<Interior>,
    /// For what is lit, the same seen from both sides, what shines, the desk, and the pictures on the walls.
    room_pipelines: [wgpu::RenderPipeline; 6],
    /// `Baked::desk`.
    desk_shade: wgpu::Texture,
    /// As `Room::things`.
    things: Vec<Shown>,
    /// Which of them is lit up, as the one pointed at.
    pub(super) pointed: Option<usize>,
    /// Or only a part of it.
    pub(super) pointed_part: Option<(usize, PointedPart)>,
    /// Which of them also show where they would go, one for each hand at most.
    pub(super) ghosts: Vec<(usize, Pose)>,
    /// Text over the documents that are at these places, one for each hand at most.
    pub(super) notes: Vec<(String, Pose)>,
    /// Those last drawn.
    note_pictures: Vec<(String, wgpu::BindGroup)>,
    note_corners: wgpu::Buffer,
    note_pipeline: wgpu::RenderPipeline,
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
    /// For what has textures, and for the phone.
    object_pipelines: [wgpu::RenderPipeline; 2],
    ghost_pipeline: wgpu::RenderPipeline,
    texture_layout: wgpu::BindGroupLayout,
    room_layout: wgpu::BindGroupLayout,
    /// Those of each file in use.
    textures: Vec<(&'static str, wgpu::BindGroup)>,
    hands: [Option<Hand>; 2],
    /// How far away they are, then how they look: only the nearest of a hand shows.
    hand_pipelines: [wgpu::RenderPipeline; 2],
    /// What the setup picker has shown, with their textures, the current one last.
    shown: Vec<(Shown, wgpu::BindGroup)>,
    void_pipeline: wgpu::RenderPipeline,
    /// The box under them.
    stand: wgpu::Buffer,
    stand_pipeline: wgpu::RenderPipeline,
    glass_pipeline: wgpu::RenderPipeline,
    hole_pipeline: wgpu::RenderPipeline,
    panel_pipeline: wgpu::RenderPipeline,
    dirt_light: Vec3,
    /// How strong the room's own light is, 1 being the usual.
    level: f32,
    /// Which of `Shapes::lights` after the lamp's are on.
    pub(super) lights: [bool; 3],
    /// One sits where the wall lamp is what a document in the hand is lit by.
    pub(super) seated: bool,
    mixed: bool,
    eyes: [Eye; 2],
    color: wgpu::TextureView,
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
    [color, depth]: [&wgpu::TextureView; 2],
    target: &wgpu::TextureView,
    background: wgpu::Color,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("scene"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: Some(target),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(background),
                store: wgpu::StoreOp::Discard,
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

/// What an eye is drawn on before it is resolved.
fn attachment(xr: &Device, format: wgpu::TextureFormat) -> wgpu::TextureView {
    let texture = xr.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("eye"),
        size: wgpu::Extent3d {
            width: xr.eye_size.0,
            height: xr.eye_size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: SAMPLES,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

impl Renderer {
    pub(super) fn new(xr: &Device, mixed: bool, objects: Vec<&'static Object>) -> Result<Self> {
        let device = &xr.device;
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
                target: Target::new(xr, xr.eye_size)?,
                uniforms,
                bind_group,
            })
        };

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let with = |textures| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("textured"),
                bind_group_layouts: &[Some(&layout), Some(textures)],
                immediate_size: 0,
            })
        };
        let (object_layout, interior_layout) = (with(&texture_layout), with(&room_layout));
        let pipeline =
            |vertex, fragment, buffers: &[Option<wgpu::VertexBufferLayout>], primitive, blend| {
                let layout = match fragment {
                    "object_fragment" | "note_fragment" => &object_layout,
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
                        depth_write_enabled: Some(true),
                        depth_compare: Some(if fragment == "hand_fragment" {
                            wgpu::CompareFunction::GreaterEqual
                        } else {
                            wgpu::CompareFunction::Greater
                        }),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: SAMPLES,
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

        let object_pipeline = |vertex, fragment, blend| {
            let buffers = [
                each(12, &POSITION[..]),
                each(pack::SURFACE_SIZE as u64, &SURFACE[..]),
                each(size_of::<scene::Light>() as u64, &LIGHT[..]),
            ];
            pipeline(vertex, fragment, &buffers, culled, blend)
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

        let things = objects.iter().map(|object| Shown::new(device, object));
        let mut things = things.collect::<Result<Vec<_>>>()?;
        let computer = objects.iter().find(|object| object.role == Role::Keys);
        let computer = computer.context("no keyboard")?.id.as_str();
        for thing in &mut things {
            thing.there = thing.object.is_there(mixed, computer);
        }
        let mut renderer = Self {
            model: Model::new(mixed, &things),
            room: None,
            room_pipelines: [
                room_pipeline("room_fragment", culled),
                room_pipeline("room_fragment", Default::default()),
                room_pipeline("unlit_fragment", culled),
                room_pipeline("desk_fragment", culled),
                room_pipeline("poster_fragment", culled),
                room_pipeline("bulb_fragment", culled),
            ],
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
            note_pipeline: pipeline(
                "glass_vertex",
                "note_fragment",
                &[each(20, &SCREEN)],
                strip,
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
            pressed: [false; 2],
            stick: Vec3::ZERO,
            patches: Default::default(),
            glass: buffer(
                device,
                &floats(glass.into_iter().flatten().flatten()),
                wgpu::BufferUsages::VERTEX,
            ),
            object_pipelines: ["object_fragment", "plain_fragment"]
                .map(|fragment| object_pipeline("object_vertex", fragment, None)),
            ghost_pipeline: object_pipeline("object_vertex", "object_fragment", Some(ghost)),
            shown: Vec::new(),
            void_pipeline: object_pipeline("void_vertex", "object_fragment", None),
            stand: buffer(device, &stand(), wgpu::BufferUsages::VERTEX),
            stand_pipeline: pipeline("stand_vertex", "plain_fragment", &[each(24, &HAND)], culled, None),
            texture_layout,
            room_layout,
            textures: Vec::new(),
            hands: [None, None],
            hand_pipelines: [
                hand_pipeline(wgpu::BlendState {
                    color: nothing,
                    alpha: nothing,
                }),
                hand_pipeline(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ],
            glass_pipeline: pipeline(
                "glass_vertex",
                "glass_fragment",
                &[each(20, &SCREEN)],
                strip,
                None,
            ),
            hole_pipeline: pipeline(
                "glass_vertex",
                "hole_fragment",
                &[each(20, &SCREEN)],
                strip,
                None,
            ),
            panel_pipeline: pipeline(
                "panel_vertex",
                "panel_fragment",
                &[each(20, &SCREEN)],
                strip,
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
            dirt_light: Vec3::ZERO,
            level: 1.0,
            lights: [true; 3],
            seated: false,
            mixed,
            eyes: [eye()?, eye()?],
            color: attachment(xr, FORMAT),
            depth: attachment(xr, DEPTH),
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
        self.things.iter().find(|thing| !thing.keys.is_empty())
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
        let computer = self.things.iter_mut().find(|thing| thing.object.role == Role::Keys);
        let Some(computer) = computer.filter(|thing| thing.leds != Some(on)) else {
            return;
        };
        computer.leds = Some(on);
        for part in computer.mesh.parts.iter().filter(|part| part.name.starts_with("LED_")) {
            let led = LEDS.iter().position(|name| *name == part.name);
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

    /// Have a node of a thing turned by `turn` from how it is in its file.
    pub(super) fn turn_part(&self, queue: &wgpu::Queue, thing: usize, node: &str, turn: Quat) {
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

    /// Lean the joystick's stick and have its buttons down, as it has up, down, left, right and fire.
    pub(super) fn move_joystick(&mut self, queue: &wgpu::Queue, seconds: f32, pad: [bool; 5]) {
        let [up, down, left, right, fire] = pad.map(|on| on as i32 as f32);
        let goal = Vec2::new(right - left, up - down).normalize_or_zero().extend(fire);
        let joystick = self
            .things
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
        let lean = Vec3::new(-self.stick.y, 0.0, -self.stick.x) * scene::STICK_TILT;
        let lean = Quat::from_scaled_axis(lean);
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
        self.model.baked.placed.is_near(&self.model.placed)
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
        let keyboard = self.things.iter_mut().find(|thing| !thing.keys.is_empty());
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
        for (thing, object) in self.things.iter_mut().zip(objects) {
            thing.lit = None;
            if !std::ptr::eq(thing.object, object) {
                *thing = Shown::new(&xr.device, object)?;
            }
        }
        for (thing, there) in self.things.iter_mut().zip(there) {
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
        let made = self.things.iter().filter(|thing| thing.object.is_made());
        SPARE as usize - made.count()
    }

    /// Have one more thing, the last of them, drawn if it is `there`.
    pub(super) fn add(
        &mut self,
        xr: &Device,
        object: &'static Object,
        made: &Made,
        there: bool,
    ) -> Result<()> {
        anyhow::ensure!(self.spare() > 0, "No room for more");
        let mut thing = Shown::new(&xr.device, object)?;
        thing.there = there;
        thing.tint = made.color;
        let label = thing.mesh.label().context("no label")?;
        thing.label = Some((self.picture(xr, made.label.size, &made.label.pixels), label));
        self.things.push(thing);
        self.load_textures(xr)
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
    pub(super) fn add_document(
        &mut self,
        xr: &Device,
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
        self.things.push(Shown { there, pages: Some(pages), ..shown });
        Ok(())
    }

    /// Have a document in another shape, with these pages on its parts.
    pub(super) fn bend(
        &mut self,
        queue: &wgpu::Queue,
        thing: usize,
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
    pub(super) fn keep_pages(&mut self, thing: usize, wanted: &[usize]) -> Vec<usize> {
        let Some(own) = &mut self.things[thing].pages else { return Vec::new() };
        own.inside.retain(|(page, _)| wanted.contains(page));
        let has = |page: &usize| own.inside.iter().any(|(own, _)| own == page);
        wanted.iter().copied().filter(|page| !has(page)).collect()
    }

    pub(super) fn has_page(&self, thing: usize, page: usize) -> bool {
        let own = self.things[thing].pages.as_ref();
        own.is_some_and(|own| own.inside.iter().any(|(own, _)| *own == page))
    }

    pub(super) fn add_page(&mut self, xr: &Device, thing: usize, page: usize, picture: &Picture) {
        let picture = self.picture(xr, picture.size, &picture.pixels);
        if let Some(own) = &mut self.things[thing].pages {
            own.inside.retain(|(other, _)| *other != page);
            own.inside.push((page, picture));
        }
    }

    /// Take away one that was added.
    pub(super) fn remove(&mut self, thing: usize) {
        self.things.remove(thing);
        self.pointed = None;
        self.pointed_part = None;
        self.ghosts.clear();
    }

    /// Keeps those that are still in use, as they take a while to load.
    fn load_textures(&mut self, xr: &Device) -> Result<()> {
        let models: Vec<_> = self
            .things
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
        Ok(())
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
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(DESK_SHADE.width),
                rows_per_image: None,
            };
            let desk = &self.model.baked.desk;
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
        if self
            .model
            .place(Placed(self.model.bodies.iter().map(of).collect()))
        {
            self.light_room(queue);
            self.light_bodies(queue);
        }
        let index = |role| {
            let mut roles = self.things.iter().map(|thing| thing.object.role);
            roles.position(|own| own == role).expect("one of each")
        };
        let (screen, phone) = (index(Role::Screen), index(Role::Ui));
        for (i, thing) in self.things.iter_mut().enumerate() {
            thing.place(queue, of(&i), &self.model, self.mixed, self.seated);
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
        let wall_lamp = shapes.lights.get(WALL_LAMP).and_then(|light| light.hit);
        let wall_lamp = wall_lamp.map_or(shapes.bulb.at, |hit| hit.middle());
        let wall_level = self.lights[WALL_LAMP - 1] as u32 as f32;
        // The street's.
        let night = night * self.lights[0] as u32 as f32;
        let desk = [table.min.with_y(table.max.y), table.max - table.min].map(|v| v.extend(0.0));
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let matrix = scene::view_projection(view.position, view.rotation, view.tan, NEAR);
            let size = scene::SCREEN_SIZE;
            let shown = [size.x, size.y, picture as u32 as f32, off as u32 as f32];
            let mut uniforms = Vec::with_capacity(STRIDE as usize * (poses.len() + 4));
            let tints = self.things.iter().enumerate().map(|(i, thing)| {
                thing.tint.extend((self.pointed == Some(i)) as u32 as f32)
            });
            let tints = tints.zip(self.things.iter().map(read));
            let tints = std::iter::once((Vec3::ONE.extend(0.0), 0.0)).chain(tints);
            let pointed = |i: usize| (self.things[i].tint.extend(1.0), read(&self.things[i]));
            let ghosts = self.ghosts.iter().map(|(i, pose)| (pose, pointed(*i)));
            let part = self.pointed_part.map(|(i, _)| (&poses[i], pointed(i)));
            for (pose, (tint, read)) in std::iter::once(place).chain(poses).zip(tints).chain(ghosts).chain(part) {
                let own = Mat4::from_scale_rotation_translation(
                    Vec3::splat(pose.scale),
                    pose.rotation,
                    pose.position,
                );
                let eye_at = pose.find(view.position).extend(self.mixed as u32 as f32);
                let from = pose.within(place).rotation.inverse() * FROM;
                let bulb = if read > 0.0 { wall_lamp } else { shapes.bulb.at };
                let bulb = pose.find(place.at(bulb));
                let level = self.level + (wall_level - self.level) * read;
                let dirt_light = self.dirt_light.extend(level).to_array();
                let screen_at = pose.find(poses[screen].at(scene::SCREEN_CENTER));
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
                        .chain(bulb.extend(0.0).to_array())
                        .chain(screen_at.extend(0.0).to_array())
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
                    let attached = [&self.color, &self.depth];
                    let mut pass = begin_eye(&mut encoder, attached, target, background);
                    let own = |i: usize| [i as u32 * STRIDE as u32];
                    // What is large first, as it hides the rest.
                    let things = || self.things.iter().enumerate();
                    let large = things().filter(|(_, thing)| thing.is_body());
                    let small = things().filter(|(_, thing)| !thing.is_body());
                    let there = |(_, thing): &(usize, &Shown)| thing.there;
                    for (i, thing) in large.chain(small).filter(there) {
                        let textures = textures_of(&self.textures, &thing.object.model);
                        let [textured, plain] = &self.object_pipelines;
                        let is_textured = textures.is_some() || thing.pages.is_some();
                        pass.set_pipeline(if is_textured { textured } else { plain });
                        if textures.is_some() {
                            pass.set_bind_group(1, textures, &[]);
                        }
                        // Before the whole, which then does not cover it: it is as far away.
                        if let Some((_, part)) = self.pointed_part.filter(|(owner, _)| *owner == i) {
                            pass.set_bind_group(0, &eye.bind_group, &own(poses.len() + 1 + self.ghosts.len()));
                            thing.draw_part(&mut pass, part);
                        }
                        pass.set_bind_group(0, &eye.bind_group, &own(i + 1));
                        thing.draw(&mut pass);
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
                            pass.set_pipeline(&self.room_pipelines[kind]);
                            pass.set_bind_group(1, textures, &[]);
                            for indices in room.rest(surface.indices.map(|i| i as u32)) {
                                pass.draw_indexed(indices, surface.base as i32, 0..1);
                            }
                        }
                        pass.set_pipeline(&self.room_pipelines[4]);
                        for (sheet, textures) in &room.posters {
                            pass.set_bind_group(1, textures, &[]);
                            pass.draw_indexed(sheet.clone(), 0, 0..1);
                        }
                    }
                    for (i, (thing, _)) in self.ghosts.iter().enumerate() {
                        let thing = &self.things[*thing];
                        let textures = textures_of(&self.textures, &thing.object.model);
                        if textures.is_some() || thing.pages.is_some() {
                            pass.set_pipeline(&self.ghost_pipeline);
                            let part = GHOST;
                            pass.set_blend_constant(wgpu::Color { r: part, g: part, b: part, a: part });
                            pass.set_bind_group(0, &eye.bind_group, &own(poses.len() + 1 + i));
                            pass.set_bind_group(1, textures, &[]);
                            thing.draw_ghost(&mut pass);
                        }
                    }
                    pass.set_bind_group(0, &eye.bind_group, &own(phone + 1));
                    pass.set_pipeline(&self.hole_pipeline);
                    pass.set_vertex_buffer(0, self.hole.slice(..));
                    pass.draw(0..4, 0..1);
                    if self.window.is_some() {
                        pass.set_bind_group(0, &eye.bind_group, &own(0));
                        pass.set_vertex_buffer(0, self.window_corners.slice(..));
                        pass.draw(0..4, 0..1);
                    }
                    pass.set_bind_group(0, &eye.bind_group, &own(screen + 1));
                    pass.set_pipeline(&self.glass_pipeline);
                    pass.set_vertex_buffer(0, self.glass.slice(..));
                    pass.draw(0..4, 0..1);
                    // A projection has no glass.
                    if !shapes.is_hall() {
                        pass.set_pipeline(&self.panel_pipeline);
                        pass.draw(4..8, 0..1);
                    }
                    pass.set_bind_group(0, &eye.bind_group, &own(0));
                    for (i, (text, _)) in (0..).zip(&self.notes) {
                        let mut pictures = self.note_pictures.iter();
                        let Some((_, picture)) = pictures.find(|(own, _)| own == text) else { continue };
                        pass.set_pipeline(&self.note_pipeline);
                        pass.set_bind_group(1, picture, &[]);
                        pass.set_vertex_buffer(0, self.note_corners.slice(..));
                        pass.draw(4 * i..4 * i + 4, 0..1);
                    }
                    draw_hands(&mut pass, &self.hand_pipelines, &self.hands);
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

    /// Have `draw_void` draw `object`.
    pub(super) fn show(&mut self, xr: &Device, object: &'static Object) -> Result<()> {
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

    /// Draw what `views` see of the setup picker: the last object that `show` got, its box, and
    /// a hole for the buttons.
    pub(super) fn draw_void(&mut self, xr: &Device, views: &[View], void: &Void) -> Result<()> {
        let Some((thing, textures)) = self.shown.last() else { return Ok(()) };
        let (at, buttons) = (void.thing(), void.buttons());
        let panel = Pose { position: buttons.center, rotation: buttons.rotation, scale: 1.0 };
        let hole = buffer(&xr.device, &hole(buttons.size - VOID_INSET), wgpu::BufferUsages::VERTEX);
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let matrix = scene::view_projection(view.position, view.rotation, view.tan, NEAR);
            let size = scene::SCREEN_SIZE;
            let off = [size.x, size.y, 0.0, 1.0];
            let mut uniforms = Vec::with_capacity(STRIDE as usize * 4);
            for pose in [&void.place, &at, &panel, &void.stand()] {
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
                    .chain([VOID_NIGHT, towards, Vec3::ONE, key, fill, VOID_FILL_COLOR, Vec3::ZERO]);
                uniforms.extend(floats(
                    (matrix * own)
                        .to_cols_array()
                        .into_iter()
                        .chain(off)
                        .chain(vectors.flat_map(|v| v.extend(0.0).to_array())),
                ));
                uniforms.resize(uniforms.len().next_multiple_of(STRIDE as usize), 0);
            }
            xr.queue.write_buffer(&eye.uniforms, 0, &uniforms);

            let mut encoder = xr.device.create_command_encoder(&Default::default());
            eye.target.draw(|target| {
                {
                    let attached = [&self.color, &self.depth];
                    let mut pass = begin_eye(&mut encoder, attached, target, wgpu::Color::BLACK);
                    let own = |i: u32| [i * STRIDE as u32];
                    pass.set_pipeline(&self.void_pipeline);
                    pass.set_bind_group(0, &eye.bind_group, &own(1));
                    pass.set_bind_group(1, textures, &[]);
                    thing.draw(&mut pass);
                    if thing.object.role == Role::Screen {
                        pass.set_pipeline(&self.glass_pipeline);
                        pass.set_vertex_buffer(0, self.glass.slice(..));
                        pass.draw(0..4, 0..1);
                        pass.set_pipeline(&self.panel_pipeline);
                        pass.draw(4..8, 0..1);
                    }
                    pass.set_pipeline(&self.stand_pipeline);
                    pass.set_bind_group(0, &eye.bind_group, &own(3));
                    pass.set_vertex_buffer(0, self.stand.slice(..));
                    pass.draw(0..36, 0..1);
                    pass.set_pipeline(&self.hole_pipeline);
                    pass.set_bind_group(0, &eye.bind_group, &own(2));
                    pass.set_vertex_buffer(0, hole.slice(..));
                    pass.draw(0..4, 0..1);
                    pass.set_bind_group(0, &eye.bind_group, &own(0));
                    draw_hands(&mut pass, &self.hand_pipelines, &self.hands);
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

    /// Follow `eye_size`.
    #[cfg(not(target_os = "android"))]
    pub(super) fn resize(&mut self, xr: &Device) -> Result<()> {
        for eye in &mut self.eyes {
            eye.target = Target::new(xr, xr.eye_size)?;
        }
        self.color = attachment(xr, FORMAT);
        self.depth = attachment(xr, DEPTH);
        Ok(())
    }
}
