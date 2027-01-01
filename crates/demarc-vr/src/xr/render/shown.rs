//! A thing as it is drawn.

use super::*;

/// What is added to the light on a document in the hand, which is too dim to read away from the lamp.
const READING: Vec3 = Vec3::new(0.5, 0.45, 0.37);
/// The same where one sits to read, from the wall lamp, and which of `Shapes::lights` that is.
const READING_BY_WALL: Vec3 = Vec3::new(0.58, 0.44, 0.28);
pub(super) const WALL_LAMP: usize = 2;
/// How much of the ghost covers what is behind it.
pub(super) const GHOST: f64 = 0.5;
/// From how far away the screen's highlight gets weaker.
const SHINE_NEAR: f32 = 0.5;
/// The larger, the faster a key gets where it goes.
pub(super) const KEY_SPEED: f32 = 45.0;

/// How long a power switch takes, in seconds.
pub(super) const SWITCH_TIME: f32 = 0.08;

/// The computers' nodes for what VICE and amiberry number so.
pub(super) const LEDS: [&str; 3] = ["LED_Power", "LED_Floppy", "LED_HardDisk"];
/// Amiberry's number for DF0, the other drives after it: the one of `LED_Floppy` is any of them.
pub(super) const AMIGA_DF0: usize = 3;

/// Where something and the monitor are, and its shade with the bodies at `placed`.
pub(super) struct Lit {
    pub(super) pose: Pose,
    pub(super) monitor: Pose,
    pub(super) placed: Placed,
    pub(super) shade: scene::Shade,
}

/// The pictures of a document.
pub(super) struct Pages {
    /// The indices of each of `Part::ALL`, and the page on it.
    pub(super) parts: Vec<Range<u32>>,
    pub(super) pages: [Option<usize>; Part::ALL.len()],
    pub(super) cover: wgpu::BindGroup,
    pub(super) spine: Option<wgpu::BindGroup>,
    pub(super) rear: wgpu::BindGroup,
    pub(super) edges: wgpu::BindGroup,
    pub(super) blank: wgpu::BindGroup,
    /// Those that are there, while it is open.
    pub(super) inside: Vec<(usize, wgpu::BindGroup)>,
    /// How much of `READING` it has, of 1.
    pub(super) light: f32,
    /// The positions and the surface of the closed one, for a ghost.
    pub(super) closed: [wgpu::Buffer; 2],
}

impl Pages {
    pub(super) fn picture(&self, part: usize) -> &wgpu::BindGroup {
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

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass, pipelines: &ObjectPipelines, shines: bool) {
        for (i, indices) in self.parts.iter().enumerate() {
            let is_outside = matches!(Part::ALL[i], Part::Cover | Part::Spine | Part::Rear | Part::Edges);
            pass.set_pipeline(if is_outside && shines { &pipelines.paper } else { &pipelines.page });
            pass.set_bind_group(1, self.picture(i), &[]);
            pass.draw_indexed(indices.clone(), 0, 0..1);
        }
    }
}

pub(super) fn mesh_of(shape: &Shape) -> pack::Mesh {
    pack::Mesh {
        parts: Vec::new(),
        positions: shape.positions.clone(),
        normals: shape.normals.clone(),
        surface: shape.surface.clone().into(),
        indices: shape.indices.clone(),
    }
}

/// The sides of a pile of sheets, seen from close up.
pub(super) fn sheets() -> Picture {
    const SIZE: (u32, u32) = (256, 4);
    let line = |x: u32| {
        let shade = 222 - (x.wrapping_mul(2654435761) >> 27) as u8;
        [shade, shade, shade - 8, 255]
    };
    let pixels = (0..SIZE.1).flat_map(|_| (0..SIZE.0).flat_map(line)).collect();
    Picture { size: SIZE, pixels: with_levels(pixels, SIZE.0, SIZE.1) }
}

/// One of `Room::things`, on the GPU.
pub(super) struct Shown {
    pub(super) object: &'static Object,
    /// It is drawn.
    pub(super) there: bool,
    /// It is in a hand.
    pub(super) is_held: bool,
    /// It is in a holder or the bookcase.
    pub(super) is_stored: bool,
    pub(super) mesh: pack::Mesh,
    pub(super) keys: Vec<scene::Key>,
    /// How far down each of them is.
    pub(super) depths: Vec<f32>,
    /// They change with what is pressed.
    pub(super) positions: wgpu::Buffer,
    /// Which of `LEDS` are on, once that is known.
    pub(super) leds: Option<u16>,
    /// How far on its power switch is, of 1, once that is known.
    pub(super) switched: Option<f32>,
    pub(super) surface: wgpu::Buffer,
    /// Those of `mesh`, then the same but its label's again, what has metal in it last.
    pub(super) indices: wgpu::Buffer,
    /// Where the second ones start, the metal among them, and their end.
    pub(super) sorted: [u32; 3],
    pub(super) light: wgpu::Buffer,
    /// What `light` is for, if it is not a body.
    pub(super) lit: Option<Lit>,
    /// The colour of its plastic.
    pub(super) tint: Vec3,
    /// The picture of its label.
    pub(super) label: Option<wgpu::BindGroup>,
    /// Of a document.
    pub(super) pages: Option<Pages>,
    /// Of a game's box or a prop: in place of the model's textures.
    pub(super) picture: Option<wgpu::BindGroup>,
    /// Of what hangs on the wall: its picture, and how it is drawn in the room that is loaded.
    pub(super) color: Option<wgpu::TextureView>,
    pub(super) hung: Option<Hung>,
    /// Of a magazine holder or a disk box: it is near, and which of its stand-ins are drawn.
    pub(super) rack: Option<(bool, Range<usize>)>,
}

/// How many indices a holder's model has for each thing in it.
pub(super) const STANDIN: u32 = 30;

impl Shown {
    pub(super) fn new(device: &wgpu::Device, object: &'static Object) -> Result<Self> {
        Ok(Self::with_mesh(device, object, pack::Mesh::new(object)?))
    }

    pub(super) fn with_mesh(device: &wgpu::Device, object: &'static Object, mesh: pack::Mesh) -> Self {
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
            switched: None,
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
            picture: None,
            color: None,
            hung: None,
            rack: (object.is_holder() || object.is_disk_box()).then_some((false, 0..0)),
            mesh,
        }
    }

    pub(super) fn highlight(&self, mixed: bool) -> f32 {
        self.lit.as_ref().filter(|_| !mixed).map_or(1.0, |lit| lit.shade.highlight)
    }

    /// How bright the highlight of a screen at `screen` is on it, at `pose`.
    pub(super) fn screen_highlight(&self, pose: &Pose, screen: Vec3) -> f32 {
        let away = pose.at(self.object.bounds().middle()).distance(screen);
        let shade = self.lit.as_ref().map_or(1.0, |lit| lit.shade.screen);
        shade * (SHINE_NEAR / away.max(SHINE_NEAR)).powi(2)
    }

    /// It throws shadows, and its light is baked.
    pub(super) fn is_body(&self) -> bool {
        !self.object.blocks.is_empty()
    }

    /// It has light, but for another place of it, or of the bodies.
    pub(super) fn is_stale(&self, pose: &Pose, model: &Model) -> bool {
        self.lit.as_ref().filter(|_| self.there && !self.is_body()).is_some_and(|lit| {
            lit.pose != *pose
                || lit.monitor != *model.scene.monitor(&model.placed)
                || (model.still && lit.placed != model.placed)
        })
    }

    /// Light it where it is, in the scene, if it is not a body.
    /// `by` is its lamp.
    pub(super) fn place(&mut self, queue: &wgpu::Queue, pose: Pose, by: Lamp, model: &Model, mixed: bool, seated: bool) {
        if self.is_body() || !self.there || self.object.hangs() {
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
        // The phone and a page are large and flat, and the sides of a box.
        let is_large = self.object.role == Role::Ui || self.object.is_document() || self.object.is_game_box();
        let points = if is_large { 2 } else { 1 };
        let mut light = scene::light_alone(model.scene.shapes, &self.mesh, &pose, monitor, shade, mixed, points);
        let reading = if seated || by_wall { READING_BY_WALL } else { READING };
        if let Some(pages) = self.pages.as_ref().filter(|pages| pages.light > 0.0 && !mixed) {
            light.iter_mut().for_each(|light| scene::add_light(light, reading * pages.light));
        }
        queue.write_buffer(&self.light, 0, bytemuck::cast_slice(&light));
    }

    pub(super) fn set_buffers(&self, pass: &mut wgpu::RenderPass) {
        pass.set_vertex_buffer(0, self.positions.slice(..));
        pass.set_vertex_buffer(1, self.surface.slice(..));
        pass.set_vertex_buffer(2, self.light.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
    }

    pub(super) fn draw_part(&self, pass: &mut wgpu::RenderPass, part: PointedPart) {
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
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass, pipelines: &ObjectPipelines, textures: Option<&wgpu::BindGroup>) {
        self.set_buffers(pass);
        if let Some(pages) = &self.pages {
            return pages.draw(pass, pipelines, !self.is_stored);
        }
        if let Some(picture) = &self.picture {
            pass.set_pipeline(if self.is_stored { &pipelines.page } else { &pipelines.paper });
            pass.set_bind_group(1, picture, &[]);
            return pass.draw_indexed(0..self.mesh.indices.len() as u32, 0, 0..1);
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
            let each = self.object.box_model().map_or(STANDIN, |own| own.standin);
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
    pub(super) fn draw_ghost(&self, pass: &mut wgpu::RenderPass, pipelines: &ObjectPipelines, textures: Option<&wgpu::BindGroup>) {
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

/// The size of a note, how far over a document's back it is, and its picture's.
pub(super) const NOTE_SIZE: Vec2 = Vec2::new(0.09, 0.03);
pub(super) const NOTE_HEIGHT: f32 = 0.05;
const NOTE_PIXELS: (u32, u32) = (384, 128);
/// Of its text, and of its round corners.
const NOTE_TEXT: f32 = 76.0;
const NOTE_CORNER: f32 = 28.0;

/// `text` in the middle of a plate, as `note_fragment` has them.
pub(super) fn note(text: &str) -> Picture {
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
    let scale = NOTE_TEXT * ((size.x - 2.0 * NOTE_CORNER) / line_length(&font, text, NOTE_TEXT).max(1.0)).min(1.0);
    let scaled = font.as_scaled(scale);
    let base = (size.y + scaled.ascent() + scaled.descent()) / 2.0;
    let left = (size.x - line_length(&font, text, scale)) / 2.0;
    draw_line(&font, text, scale, (left, base), NOTE_PIXELS, |x, y, cover| {
        let red = &mut pixels[((y * width + x) * 4) as usize];
        *red = (*red).max((cover * 255.0) as u8);
    });
    Picture { size: NOTE_PIXELS, pixels: with_levels(pixels, width, height) }
}

/// How the phone's screen is turned in its model.
pub(in crate::xr) const SCREEN_UP: Quat = Quat::from_xyzw(-std::f32::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2);

/// The corners of a hole for the UI, turned by `turn`: the phone's screen, or the setup picker's buttons.
pub(super) fn hole(size: Vec2, turn: Quat) -> Vec<u8> {
    let corners = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].map(|(x, y)| {
        let at = Vec2::new(x, y) * (size - HOLE_INSET);
        let corner = turn * at.extend(0.0);
        [corner.x, corner.y, corner.z, at.x, at.y]
    });
    floats(corners.into_iter().flatten())
}

/// The corners of the setup picker's box and their normals, from the middle of its top.
pub(super) fn stand() -> Vec<u8> {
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
pub(in crate::xr) enum PointedPart {
    Node(&'static str),
    /// One of `Renderer::keys`.
    Key(usize),
}
