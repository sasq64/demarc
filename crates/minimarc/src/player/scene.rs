//! The VR room: a monitor on a table, lit by its screen, or in mixed reality
//! the monitor and the keyboard alone. In metres, the eyes start at the origin and look along
//! -z.
//!
//! Nothing but the picture changes, so how much of each part of the screen
//! reaches each vertex is worked out once (`Scene::bake`), and lighting a
//! frame is a weighted sum.

use std::ops::Range;
use std::sync::LazyLock;

use glam::{Mat4, Quat, Vec2, Vec3, Vec3A, Vec4};

use super::glb;
use super::keys::{a1200_key, c64_key};
use super::panel::Pose;
use crate::settings::{Keyboard, Monitor};
use retro_core::libretro;

/// How much larger the monitor and the C64 are than real ones.
const MONITOR_SCALE: f32 = 1.0;
const DESK: f32 = -0.45;
/// From the monitor's foot to the middle of its screen.
const FOOT: f32 = 0.1745;

pub(super) const SCREEN_CENTER: Vec3 = Vec3::new(0.0, DESK + FOOT * MONITOR_SCALE, -0.8);
pub(super) const SCREEN_SIZE: Vec2 = Vec2::new(0.272 * MONITOR_SCALE, 0.204 * MONITOR_SCALE);

/// How far the glass is in front of the picture.
pub(super) const GLASS_DEPTH: f32 = 0.004 * MONITOR_SCALE;
/// It goes on into the frame, which hides its edges.
pub(super) const GLASS_MARGIN: f32 = 0.003 * MONITOR_SCALE;
/// How much of the picture's light the dirt on the glass catches.
const DIRT_GLOW: f32 = 0.3;

/// The screen shines as this many patches, each of one colour.
const PATCHES: (usize, usize) = (4, 3);
const PATCH_COUNT: usize = PATCHES.0 * PATCHES.1;
/// Each patch counts as this many points squared when baking.
const PATCH_POINTS: usize = 4;
/// And as this many for what is within `NEAR` of the screen.
const NEAR_POINTS: usize = 12;
const NEAR: f32 = 0.03 * MONITOR_SCALE;
/// Brightness of the screen, as a lamp, against what it looks like.
const SCREEN_GAIN: f32 = 6.0;
/// The same in a real room, which is brighter.
const MIXED_GAIN: f32 = 2.0;
/// What the ceiling gives off, so that the room is not black without a picture.
const CEILING: Vec3 = Vec3::new(0.04, 0.045, 0.07);

const RAYS: usize = 96;
const BOUNCES: usize = 2;
/// Off the surface, so that it does not shadow itself.
const OFFSET: f32 = 0.002;

/// The colour of each part of the screen, linear.
pub(super) type Patches = [Vec3; PATCH_COUNT];
/// How much of each patch's light gets to a point.
type Transfer = [Vec3; PATCH_COUNT];

#[derive(Clone, Copy)]
struct Block {
    min: Vec3,
    max: Vec3,
    color: Vec3,
    /// Distance between vertices.
    cell: f32,
    /// Not drawn, only there for the shadows and bounces of a model.
    stand_in: bool,
}

const fn block(min: [f32; 3], max: [f32; 3], color: Vec3, cell: f32) -> Block {
    Block {
        min: Vec3::from_array(min),
        max: Vec3::from_array(max),
        color,
        cell,
        stand_in: false,
    }
}

/// Part of a monitor, as its model has it.
const fn stand_in(min: [f32; 3], max: [f32; 3], color: Vec3) -> Block {
    Block {
        stand_in: true,
        ..block(placed(min), placed(max), color, 0.025 * MONITOR_SCALE)
    }
}

/// Part of the television, in its model's own size.
const fn tv(min: [f32; 3], max: [f32; 3]) -> Block {
    stand_in(tv_sized(min), tv_sized(max), BLACK)
}

const fn tv_sized([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x * TV_SCALE, y * TV_SCALE, z * TV_SCALE]
}

/// Part of the C64, in its model's own size.
const fn c64(min: [f32; 3], max: [f32; 3]) -> Block {
    Block {
        stand_in: true,
        ..block(
            put(C64_AT, min),
            put(C64_AT, max),
            BEIGE,
            0.025 * MONITOR_SCALE,
        )
    }
}

/// Part of the A1200, likewise.
const fn a1200(min: [f32; 3], max: [f32; 3]) -> Block {
    Block {
        min: Vec3::from_array(put(A1200_AT, min)),
        max: Vec3::from_array(put(A1200_AT, max)),
        ..c64(min, max)
    }
}

const fn put(at: Vec3, [x, y, z]: [f32; 3]) -> [f32; 3] {
    [
        at.x + x * MONITOR_SCALE,
        at.y + y * MONITOR_SCALE,
        at.z + z * MONITOR_SCALE,
    ]
}

const fn placed([x, y, z]: [f32; 3]) -> [f32; 3] {
    [
        SCREEN_CENTER.x + x * MONITOR_SCALE,
        SCREEN_CENTER.y + y * MONITOR_SCALE,
        SCREEN_CENTER.z + z * MONITOR_SCALE,
    ]
}

/// The monitors, around their screen's centre.
static COMMODORE: &[u8] = include_bytes!("../../../../models/1084/1084.glb");
static CM14: &[u8] = include_bytes!("../../models/crt.glb");
static TV: &[u8] = include_bytes!("../../models/tv.glb");
/// Its screen is larger than `SCREEN_SIZE`.
const TV_SCALE: f32 = 0.79;

/// Around the middle of its front edge, 1.6 mm above the table.
static C64: &[u8] = include_bytes!("../../../../models/c64/c64.glb");
const C64_AT: Vec3 = Vec3::new(0.0, DESK + 0.0016 * MONITOR_SCALE, -0.54);
/// Around the middle of its front edge, on the table.
static A1200: &[u8] = include_bytes!("../../../../models/a1200/a1200.glb");
const A1200_AT: Vec3 = Vec3::new(0.0, DESK, -0.505);
/// Under the middle of either, on the table.
pub(super) const KEYBOARD_FOOT: Vec3 = Vec3::new(0.0, DESK, -0.64);

/// Around the centre of its screen, from `models/export.py`.
const PHONE: &[u8] = include_bytes!("../../models/phone.bin");
pub(super) const PHONE_SCREEN: Vec2 = Vec2::new(0.071, 0.1538);
/// Each patch counts as this many points squared for the phone, which is lit
/// anew whenever it moves.
const PHONE_POINTS: usize = 2;

/// Around its middle, on the table, with the cable's end towards -z.
pub(super) static MOUSE: &[u8] = include_bytes!("../../../../models/a1352/a1352.glb");
/// Where it starts: beside the keyboard.
pub(super) const MOUSE_AT: Vec3 = Vec3::new(0.3, DESK, -0.56);
/// It has more vertices than the phone, and moves more.
const MOUSE_POINTS: usize = 1;
/// How far a button of it turns when it is down.
const MOUSE_PRESS: f32 = -1.6 * std::f32::consts::PI / 180.0;
/// How near a surface something is put down on it.
const SNAP: f32 = 0.04;
/// And how deep in a drawn one. A real one may be lower than the monitor's.
const DEEP: f32 = 0.15;

const WALLS: Vec3 = Vec3::new(0.42, 0.40, 0.42);
const WOOD: Vec3 = Vec3::new(0.36, 0.20, 0.10);
const BEIGE: Vec3 = Vec3::new(0.55, 0.49, 0.38);
/// The monitor's frame around the glass.
const FRAME: Vec3 = Vec3::new(0.33, 0.295, 0.245);
const BLACK: Vec3 = Vec3::new(0.018, 0.018, 0.018);

/// Seen from the inside.
const ROOM: Block = block([-2.2, -1.2, -2.2], [2.2, 1.3, 1.8], WALLS, 0.15);

const TABLE: Block = block([-0.9, -0.48, -1.4], [0.9, DESK, -0.42], WOOD, 0.03);

const BLOCKS: &[Block] = &[
    TABLE,
    block([-0.88, -1.2, -1.38], [-0.82, -0.48, -1.32], WOOD, 0.1),
    block([0.82, -1.2, -1.38], [0.88, -0.48, -1.32], WOOD, 0.1),
    block([-0.88, -1.2, -0.5], [-0.82, -0.48, -0.44], WOOD, 0.1),
    block([0.82, -1.2, -0.5], [0.88, -0.48, -0.44], WOOD, 0.1),
];

const C64_BLOCKS: &[Block] = &[
    c64([-0.19, 0.005, -0.06], [0.19, 0.041, -0.012]),
    c64([-0.19, 0.005, -0.122], [0.19, 0.046, -0.06]),
    c64([-0.19, 0.005, -0.19], [0.19, 0.063, -0.122]),
];

const A1200_BLOCKS: &[Block] = &[
    a1200([-0.225, 0.008, -0.04], [0.225, 0.012, -0.012]),
    a1200([-0.225, 0.008, -0.08], [0.225, 0.013, -0.04]),
    a1200([-0.225, 0.008, -0.12], [0.225, 0.023, -0.08]),
    a1200([-0.225, 0.008, -0.15], [0.225, 0.034, -0.12]),
    a1200([-0.225, 0.008, -0.18], [0.225, 0.044, -0.15]),
    a1200([-0.225, 0.008, -0.22], [0.225, 0.052, -0.18]),
];

const COMMODORE_BLOCKS: &[Block] = &[
    // The neck, the back above the sockets and below, the body, the front
    stand_in([-0.07, -0.085, -0.368], [0.07, 0.018, -0.316], BEIGE),
    stand_in([-0.155, -0.105, -0.316], [0.155, 0.055, -0.236], BEIGE),
    stand_in([-0.155, -0.155, -0.29], [0.155, -0.105, -0.236], BEIGE),
    stand_in([-0.162, -0.155, -0.236], [0.162, 0.085, -0.145], BEIGE),
    stand_in([-0.168, -0.155, -0.145], [0.168, 0.13, -0.005], BEIGE),
    stand_in([-0.17, -0.112, -0.005], [-0.148, 0.114, 0.018], FRAME),
    stand_in([0.148, -0.112, -0.005], [0.17, 0.114, 0.018], FRAME),
    stand_in([-0.17, 0.114, -0.005], [0.17, 0.13, 0.018], FRAME),
    stand_in([-0.17, -0.148, -0.005], [0.17, -0.112, 0.02], BEIGE),
];

const CM14_BLOCKS: &[Block] = &[
    // The back, the body and its foot, the front
    stand_in([-0.115, -0.112, -0.35], [0.115, 0.083, -0.25], BEIGE),
    stand_in([-0.128, -0.118, -0.25], [0.128, 0.091, -0.188], BEIGE),
    stand_in([-0.163, -0.14, -0.188], [0.163, 0.117, -0.022], BEIGE),
    stand_in([-0.08, -0.172, -0.2], [0.08, -0.14, -0.05], BEIGE),
    stand_in([-0.174, -0.147, -0.022], [-0.154, 0.125, 0.022], BEIGE),
    stand_in([0.154, -0.147, -0.022], [0.174, 0.125, 0.022], BEIGE),
    stand_in([-0.154, 0.117, -0.022], [0.154, 0.125, 0.022], BEIGE),
    stand_in([-0.154, -0.147, -0.022], [0.154, -0.117, 0.022], BEIGE),
];

const TV_BLOCKS: &[Block] = &[
    // The back, the body, the front
    tv([-0.135, -0.195, -0.36], [0.135, 0.095, -0.27]),
    tv([-0.155, -0.2, -0.27], [0.155, 0.11, -0.19]),
    tv([-0.205, -0.207, -0.19], [0.205, 0.15, -0.03]),
    tv([-0.23, -0.211, -0.03], [-0.188, 0.173, 0.022]),
    tv([0.188, -0.211, -0.03], [0.23, 0.173, 0.022]),
    tv([-0.188, 0.142, -0.03], [0.188, 0.173, 0.022]),
    tv([-0.188, -0.211, -0.03], [0.188, -0.142, 0.022]),
];

fn monitor_blocks(monitor: Monitor) -> &'static [Block] {
    match monitor {
        Monitor::Commodore => COMMODORE_BLOCKS,
        Monitor::Cm14 => CM14_BLOCKS,
        Monitor::Tv => TV_BLOCKS,
    }
}

fn keyboard_blocks(keyboard: Keyboard) -> &'static [Block] {
    match keyboard {
        Keyboard::C64 => C64_BLOCKS,
        Keyboard::A1200 => A1200_BLOCKS,
    }
}

/// The light of a real room from `dir`, which nothing here measures.
fn real_light(dir: Vec3) -> Vec3 {
    Vec3::splat(0.5 + 0.3 * dir.y)
}

/// What the dirt on the glass is lit by.
pub(super) fn dirt_light(patches: &Patches, mixed: bool, level: f32) -> Vec3 {
    let room = if mixed { real_light(Vec3::Z) } else { CEILING };
    room * level + patches.iter().sum::<Vec3>() * (DIRT_GLOW / PATCH_COUNT as f32)
}

/// How far along a ray the box is, with `margin` around it.
fn hit_box(min: [f32; 3], max: [f32; 3], margin: f32, from: Vec3, dir: Vec3) -> Option<f32> {
    let around = Block {
        min: Vec3::from_array(min) - margin,
        max: Vec3::from_array(max) + margin,
        ..ROOM
    };
    let (near, far, _, _) = cross(&around, from, inverse(dir));
    (near < far && far > 0.0).then_some(near.max(0.0))
}

pub(super) fn hit_phone(margin: f32, from: Vec3, dir: Vec3) -> Option<f32> {
    let (min, max) = ([-0.0394, -0.082, -0.0112], [0.0394, 0.082, 0.0001]);
    hit_box(min, max, margin, from, dir)
}

pub(super) fn hit_mouse(margin: f32, from: Vec3, dir: Vec3) -> Option<f32> {
    let (min, max) = ([-0.0348, 0.0, -0.0555], [0.0348, 0.0321, 0.0555]);
    hit_box(min, max, margin, from, dir)
}

fn over_table(at: Vec3) -> bool {
    at.x >= TABLE.min.x && at.x <= TABLE.max.x && at.z >= TABLE.min.z && at.z <= TABLE.max.z
}

/// Where the mouse or the keyboard goes when it is held at `at`: onto the table or the floor,
/// if that is near. In mixed reality what the monitor stands on has no end.
pub(super) fn put_down(at: Vec3, mixed: bool) -> Vec3 {
    let height = if mixed || over_table(at) {
        DESK
    } else {
        ROOM.min.y
    };
    let deep = if mixed { SNAP } else { DEEP };
    let near = at.y < height + SNAP && at.y > height - deep;
    Vec3::new(at.x, if near { height } else { at.y }, at.z)
}

/// Where the mouse gets when it slides from `at` towards `to`: not over the
/// edge of the drawn table.
pub(super) fn slide(at: Vec3, to: Vec3, mixed: bool) -> Vec3 {
    let to = Vec3::new(to.x, at.y, to.z);
    if !mixed && over_table(at) && (at.y - DESK).abs() < 1e-3 {
        to.clamp(TABLE.min.with_y(at.y), TABLE.max.with_y(at.y))
    } else {
        to
    }
}

/// The keyboard's case, below its keys, where it starts.
pub(super) fn hit_keyboard(keyboard: Keyboard, margin: f32, from: Vec3, dir: Vec3) -> Option<f32> {
    let (at, boxes): (_, &[_]) = match keyboard {
        Keyboard::C64 => (
            C64_AT,
            &[
                ([-0.204, -0.0017, -0.12], [0.204, 0.053, 0.001]),
                ([-0.204, -0.0017, -0.205], [0.204, 0.077, -0.12]),
            ],
        ),
        Keyboard::A1200 => (
            A1200_AT,
            &[
                ([-0.2455, 0.0, -0.06], [0.2475, 0.031, 0.001]),
                ([-0.2455, 0.0, -0.12], [0.2475, 0.049, -0.06]),
                ([-0.2455, 0.0, -0.15], [0.2475, 0.058, -0.12]),
                ([-0.2455, 0.0, -0.2445], [0.2475, 0.073, -0.15]),
            ],
        ),
    };
    boxes
        .iter()
        .filter_map(|(min, max)| hit_box(put(at, *min), put(at, *max), margin, from, dir))
        .min_by(f32::total_cmp)
}

pub(super) fn hit_monitor(monitor: Monitor, margin: f32, from: Vec3, dir: Vec3) -> Option<f32> {
    let (min, max) = match monitor {
        Monitor::Commodore => ([-0.178, -0.1745, -0.3743], [0.178, 0.1435, 0.0249]),
        Monitor::Cm14 => ([-0.1785, -0.1735, -0.3602], [0.1785, 0.1295, 0.0369]),
        Monitor::Tv => (
            tv_sized([-0.2355, -0.2205, -0.3782]),
            tv_sized([0.2355, 0.179, 0.034]),
        ),
    };
    hit_box(placed(min), placed(max), margin, from, dir)
}

/// One side of a block, as a grid of vertices.
struct Face {
    first: usize,
    cells: [usize; 2],
    axes: [usize; 2],
}

/// What a textured surface needs besides.
pub(super) struct Surface {
    /// The file with the textures.
    pub(super) model: &'static [u8],
    /// Its first vertex.
    pub(super) first: usize,
    pub(super) indices: Range<u32>,
    /// For each vertex the normal, the texture's u and v, and the tangent.
    pub(super) vertices: Vec<[f32; 9]>,
}

/// A key of the keyboard.
pub(super) struct Key {
    pub(super) code: libretro::retro_key,
    /// Of the scene.
    pub(super) vertices: Range<usize>,
    /// Its middle, with +y the way it comes up.
    pub(super) pose: Pose,
    /// Its size, as `pose` has it.
    min: [f32; 3],
    max: [f32; 3],
}

impl Key {
    /// How far it goes down, in the model's own size.
    pub(super) const TRAVEL: f32 = 0.004;

    fn hit(&self, from: Vec3, dir: Vec3) -> Option<f32> {
        let (from, dir) = (self.pose.find(from), self.pose.rotation.inverse() * dir);
        Some(hit_box(self.min, self.max, 0.0, from, dir)? * self.pose.scale)
    }
}

pub(super) struct Scene {
    pub(super) keys: Vec<Key>,
    pub(super) positions: Vec<Vec3>,
    /// What a textured surface gives off by itself instead.
    pub(super) colors: Vec<Vec3>,
    pub(super) indices: Vec<u32>,
    /// The last of the vertices and indices.
    pub(super) surfaces: Vec<Surface>,
    normals: Vec<Vec3>,
    blocks: Vec<Block>,
    /// Those of `blocks` that are the keyboard's, and their vertices.
    keyboard: Range<usize>,
    keyboard_faces: Range<usize>,
    /// Without the room and its furniture.
    mixed: bool,
    /// Six for each of `blocks`, then the room's: x, y and z, low side first.
    faces: Vec<Face>,
}

/// The light on a scene's vertices.
pub(super) struct Baked {
    /// Where the keyboard was, from where it starts.
    pub(super) keyboard: Pose,
    transfer: Vec<Transfer>,
    ambient: Vec<Vec3>,
    mixed: bool,
}

/// Where a ray from `from` enters and leaves `block`, and by which axes.
fn cross(block: &Block, from: Vec3, inverse: Vec3) -> (f32, f32, usize, usize) {
    let a = (block.min - from) * inverse;
    let b = (block.max - from) * inverse;
    let (near, far) = (a.min(b), a.max(b));
    (
        near.max_element(),
        far.min_element(),
        near.max_position(),
        far.min_position(),
    )
}

/// Without zeros, which `cross` cannot take.
fn inverse(dir: Vec3) -> Vec3 {
    Vec3::from_array(
        dir.to_array()
            .map(|d| if d.abs() < 1e-7 { 1e7 } else { 1.0 / d }),
    )
}

fn blocked(blocks: &[Block], from: Vec3, to: Vec3) -> bool {
    let inverse = inverse(to - from);
    blocks.iter().any(|b| {
        let (near, far, _, _) = cross(b, from, inverse);
        near < far && near < 0.999 && far > 1e-4
    })
}

/// The share of each screen patch's light that gets straight to `at`.
fn direct(blocked: impl Fn(Vec3, Vec3) -> bool, at: Vec3, normal: Vec3) -> Transfer {
    let at = at + normal * OFFSET;
    let away = (at - SCREEN_CENTER).abs() - (SCREEN_SIZE * 0.5).extend(0.0);
    let side = if away.max(Vec3::ZERO).length() < NEAR {
        NEAR_POINTS
    } else {
        PATCH_POINTS
    };
    share(blocked, at, normal, side)
}

/// The same with `side` points squared for each patch, right at `at`.
fn share(blocked: impl Fn(Vec3, Vec3) -> bool, at: Vec3, normal: Vec3, side: usize) -> Transfer {
    let points = side * side;
    let area = SCREEN_SIZE.x * SCREEN_SIZE.y / (PATCH_COUNT * points) as f32;
    std::array::from_fn(|patch| {
        let corner = Vec2::new((patch % PATCHES.0) as f32, (patch / PATCHES.0) as f32);
        let mut sum = 0.0;
        for point in 0..points {
            let inner =
                Vec2::new((point % side) as f32 + 0.5, (point / side) as f32 + 0.5) / side as f32;
            let uv = (corner + inner) / Vec2::new(PATCHES.0 as f32, PATCHES.1 as f32);
            let offset = Vec2::new(uv.x - 0.5, 0.5 - uv.y) * SCREEN_SIZE;
            let to = SCREEN_CENTER + offset.extend(0.0);
            let way = to - at;
            let square = way.length_squared();
            let dir = way / square.sqrt();
            let cos = normal.dot(dir) * -dir.z;
            if normal.dot(dir) > 0.0 && dir.z < 0.0 && !blocked(at, to) {
                sum += area * cos / (std::f32::consts::PI * square + area);
            }
        }
        Vec3::splat(sum)
    })
}

/// Directions spread over the half sphere around +z, more where they count.
static DIRECTIONS: LazyLock<[Vec3; RAYS]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let square = (i as f32 + 0.5) / RAYS as f32;
        let angle = (i as u32).reverse_bits() as f32 / 2f32.powi(32) * std::f32::consts::TAU;
        let r = square.sqrt();
        Vec3::new(r * angle.cos(), r * angle.sin(), (1.0 - square).sqrt())
    })
});

pub(super) fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Fill a list of `len` with `f` of each index.
fn parallel<T: Send + Clone + Default>(
    threads: usize,
    len: usize,
    f: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    let size = len.div_ceil(threads).max(1);
    let mut out = vec![T::default(); len];
    std::thread::scope(|scope| {
        for (i, chunk) in out.chunks_mut(size).enumerate() {
            let f = &f;
            scope.spawn(move || {
                for (j, item) in chunk.iter_mut().enumerate() {
                    *item = f(i * size + j);
                }
            });
        }
    });
    out
}

impl Scene {
    pub(super) fn new(mixed: bool, monitor: Monitor, keyboard: Keyboard) -> Self {
        let furniture = if mixed { &[] } else { BLOCKS };
        let keys = keyboard_blocks(keyboard);
        let mut scene = Self {
            keys: Vec::new(),
            blocks: [furniture, keys, monitor_blocks(monitor)].concat(),
            keyboard: furniture.len()..furniture.len() + keys.len(),
            keyboard_faces: 0..0,
            mixed,
            positions: Vec::new(),
            colors: Vec::new(),
            indices: Vec::new(),
            surfaces: Vec::new(),
            normals: Vec::new(),
            faces: Vec::new(),
        };
        for block in scene.blocks.clone() {
            scene.add(&block, 1.0);
        }
        if !mixed {
            scene.add(&ROOM, -1.0);
        }
        let first = |block: usize| scene.faces[block * 6].first;
        scene.keyboard_faces = first(scene.keyboard.start)..first(scene.keyboard.end);
        match monitor {
            Monitor::Commodore => scene.add_textured(COMMODORE, SCREEN_CENTER, MONITOR_SCALE),
            Monitor::Cm14 => scene.add_textured(CM14, SCREEN_CENTER, MONITOR_SCALE),
            Monitor::Tv => scene.add_textured(TV, SCREEN_CENTER, MONITOR_SCALE * TV_SCALE),
        }
        match keyboard {
            Keyboard::C64 => scene.add_textured(C64, C64_AT, MONITOR_SCALE),
            Keyboard::A1200 => scene.add_textured(A1200, A1200_AT, MONITOR_SCALE),
        }
        scene
    }

    /// `out` is -1 for a block seen from the inside.
    fn add(&mut self, block: &Block, out: f32) {
        let size = block.max - block.min;
        for face in 0..6 {
            let axis = face / 2;
            let high = face % 2 == 1;
            let axes = [(axis + 1) % 3, (axis + 2) % 3];
            let cells = axes.map(|a| (size[a] / block.cell).ceil().max(1.0) as usize);
            let mut normal = Vec3::ZERO;
            normal[axis] = if high { out } else { -out };
            let first = self.positions.len();
            for v in 0..=cells[1] {
                for u in 0..=cells[0] {
                    let mut at = if high { block.max } else { block.min };
                    at[axes[0]] = block.min[axes[0]] + size[axes[0]] * u as f32 / cells[0] as f32;
                    at[axes[1]] = block.min[axes[1]] + size[axes[1]] * v as f32 / cells[1] as f32;
                    self.positions.push(at);
                    self.normals.push(normal);
                    self.colors.push(block.color);
                }
            }
            let row = cells[0] + 1;
            for v in 0..cells[1] {
                for u in 0..cells[0] {
                    let a = first + v * row + u;
                    let (b, c, d) = (a + 1, a + row, a + row + 1);
                    let quad = if normal[axis] > 0.0 {
                        [a, b, d, a, d, c]
                    } else {
                        [a, d, b, a, c, d]
                    };
                    if !block.stand_in {
                        self.indices.extend(quad.map(|i| i as u32));
                    }
                }
            }
            self.faces.push(Face { first, cells, axes });
        }
    }

    fn add_textured(&mut self, model: &'static [u8], center: Vec3, scale: f32) {
        let mesh = glb::mesh(model).expect("an embedded model");
        let first = self.positions.len();
        let first_index = self.indices.len();
        self.indices
            .extend(mesh.indices.iter().map(|i| first as u32 + i));
        let mut vertices = Vec::with_capacity(mesh.vertices.len());
        for v in &mesh.vertices {
            self.positions.push(center + v.position * scale);
            self.normals.push(v.normal);
            self.colors.push(v.glow);
            vertices.push(surface_vertex(v, Quat::IDENTITY));
        }
        for part in &mesh.parts {
            // It is on its key.
            if part.name == "LED_CapsLock"
                && let Some(key) = self.keys.last_mut()
            {
                key.vertices.end = first + part.vertices.end;
            }
            let code = if std::ptr::eq(model, A1200) {
                a1200_key
            } else {
                c64_key
            };
            let Some(code) = part.name.strip_prefix("Key_").and_then(code) else {
                continue;
            };
            let turn = part.rotation.inverse();
            let own = mesh.vertices[part.vertices.clone()].iter();
            let own = own.map(|v| turn * (v.position - part.position));
            let (min, max) = own.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
            self.keys.push(Key {
                code,
                vertices: first + part.vertices.start..first + part.vertices.end,
                pose: Pose {
                    position: center + part.position * scale,
                    rotation: part.rotation,
                    scale,
                },
                min: min.to_array(),
                max: max.to_array(),
            });
        }
        self.surfaces.push(Surface {
            model,
            first,
            indices: first_index as u32..self.indices.len() as u32,
            vertices,
        });
    }

    /// The first of `keys` along a ray, and how far that is.
    pub(super) fn hit_key(&self, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        let keys = self.keys.iter().enumerate();
        keys.filter_map(|(i, key)| Some((i, key.hit(from, dir)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Where a vertex is and faces with the keyboard at `keyboard`.
    fn vertex(&self, i: usize, keyboard: &Pose) -> (Vec3, Vec3) {
        let (at, normal) = (self.positions[i], self.normals[i]);
        let first = self.surfaces.last().map_or(usize::MAX, |s| s.first);
        if i >= first || self.keyboard_faces.contains(&i) {
            (keyboard.at(at), keyboard.rotation * normal)
        } else {
            (at, normal)
        }
    }

    fn blocked(&self, keyboard: &Pose, from: Vec3, to: Vec3) -> bool {
        let Range { start, end } = self.keyboard;
        blocked(&self.blocks[..start], from, to)
            || blocked(&self.blocks[end..], from, to)
            || blocked(
                &self.blocks[start..end],
                keyboard.find(from),
                keyboard.find(to),
            )
    }

    /// The vertex nearest to what a ray hits.
    fn trace(&self, keyboard: &Pose, from: Vec3, dir: Vec3) -> Option<usize> {
        let ray = (from, dir, inverse(dir));
        // As long as the other, so that distances are the same along both.
        let turned = keyboard.rotation.inverse() * dir / keyboard.scale;
        let keyboard_ray = (keyboard.find(from), turned, inverse(turned));
        let ray = |block: usize| {
            if self.keyboard.contains(&block) {
                keyboard_ray
            } else {
                ray
            }
        };
        let (_, mut distance, _, mut axis) = cross(&ROOM, from, inverse(dir));
        let mut hit = self.blocks.len();
        for (i, block) in self.blocks.iter().enumerate() {
            let (from, _, inverse) = ray(i);
            let (near, far, enter, _) = cross(block, from, inverse);
            if near < far && far > 1e-4 && near < distance {
                (distance, axis, hit) = (near.max(0.0), enter, i);
            }
        }
        if self.mixed && hit == self.blocks.len() {
            return None;
        }
        let (from, dir, _) = ray(hit);
        // A block is entered by the side facing the ray, the room left by the
        // far one.
        let high = (dir[axis] > 0.0) == (hit == self.blocks.len());
        let block = self.blocks.get(hit).unwrap_or(&ROOM);
        let face = &self.faces[hit * 6 + axis * 2 + high as usize];
        let at = (from + dir * distance - block.min) / (block.max - block.min);
        let [u, v] = [0, 1].map(|i| {
            let cells = face.cells[i];
            ((at[face.axes[i]] * cells as f32).round().max(0.0) as usize).min(cells)
        });
        Some(face.first + v * (face.cells[0] + 1) + u)
    }

    /// Light it with the keyboard moved to `keyboard` from where it starts.
    pub(super) fn bake(&self, keyboard: Pose, threads: usize) -> Baked {
        let len = self.positions.len();
        let direct = parallel(threads, len, |i| {
            let (at, normal) = self.vertex(i, &keyboard);
            direct(|from, to| self.blocked(&keyboard, from, to), at, normal)
        });
        let hits = parallel(threads, len, |i| {
            let (at, normal) = self.vertex(i, &keyboard);
            let (x, y) = normal.any_orthonormal_pair();
            let from = at + normal * OFFSET;
            let (mut hits, mut missed) = (Vec::with_capacity(RAYS), Vec3::ZERO);
            for d in DIRECTIONS.iter() {
                let dir = x * d.x + y * d.y + normal * d.z;
                match self.trace(&keyboard, from, dir) {
                    Some(hit) => hits.push(hit as u32),
                    None => missed += real_light(dir),
                }
            }
            (hits, missed)
        });
        let ceiling = if self.mixed {
            0..0
        } else {
            let first = self.blocks.len() * 6 + 3;
            self.faces[first].first..self.faces[first + 1].first
        };

        let mut light = vec![(Transfer::default(), Vec3::ZERO); len];
        for (light, direct) in light.iter_mut().zip(&direct) {
            light.0 = *direct;
        }
        for _ in 0..BOUNCES {
            light = parallel(threads, len, |i| {
                let (hits, missed) = &hits[i];
                let mut sum = (Transfer::default(), *missed);
                for &hit in hits {
                    let hit = hit as usize;
                    let color = self.colors[hit];
                    for (sum, light) in sum.0.iter_mut().zip(&light[hit].0) {
                        *sum += *light * color;
                    }
                    sum.1 += light[hit].1 * color;
                    if ceiling.contains(&hit) {
                        sum.1 += CEILING;
                    }
                }
                let share = 1.0 / RAYS as f32;
                (
                    std::array::from_fn(|p| direct[i][p] + sum.0[p] * share),
                    sum.1 * share,
                )
            });
        }
        let (transfer, ambient) = light.into_iter().unzip();
        Baked {
            keyboard,
            transfer,
            ambient,
            mixed: self.mixed,
        }
    }
}

impl Baked {
    /// The light on every vertex with the screen showing `patches`, and the
    /// room's own at `level` times the usual.
    pub(super) fn light(&self, patches: &Patches, level: f32, out: &mut Vec<Vec3>) {
        add_up(
            &self.transfer,
            &self.ambient,
            self.mixed,
            patches,
            level,
            out,
        );
    }
}

/// What `Surface::vertices` has for `v`, turned.
fn surface_vertex(v: &glb::Vertex, turn: Quat) -> [f32; 9] {
    let (n, uv, t) = (turn * v.normal, v.uv, turn * v.tangent.truncate());
    [n.x, n.y, n.z, uv.x, uv.y, t.x, t.y, t.z, v.tangent.w]
}

fn add_up(
    transfer: &[Transfer],
    ambient: &[Vec3],
    mixed: bool,
    patches: &Patches,
    level: f32,
    out: &mut Vec<Vec3>,
) {
    let gain = if mixed { MIXED_GAIN } else { SCREEN_GAIN };
    let patches = patches.map(|p| Vec3A::from(p * gain));
    out.clear();
    out.extend(transfer.iter().zip(ambient).map(|(t, ambient)| {
        let sum = t
            .iter()
            .zip(&patches)
            .fold(Vec3A::from(*ambient * level), |sum, (t, patch)| {
                sum + Vec3A::from(*t) * *patch
            });
        Vec3::from(sum)
    }));
}

/// What `models/export.py` wrote: the position, normal and colour of each
/// vertex, and the indices.
fn read_model(model: &[u8]) -> (impl Iterator<Item = [Vec3; 3]>, impl Iterator<Item = u32>) {
    let count = |at: usize| u32::from_le_bytes(model[at..at + 4].try_into().unwrap()) as usize;
    let (vertices, indices) = model[8..].split_at(count(0) * 36);
    assert_eq!(indices.len(), count(4) * 2);
    let vertices = vertices.chunks_exact(36).map(|vertex| {
        std::array::from_fn(|i| {
            Vec3::from_array(std::array::from_fn(|axis| {
                let at = i * 12 + axis * 4;
                f32::from_le_bytes(vertex[at..at + 4].try_into().unwrap())
            }))
        })
    });
    let indices = indices
        .chunks_exact(2)
        .map(|i| u16::from_le_bytes([i[0], i[1]]) as u32);
    (vertices, indices)
}

/// The phone with the UI, or the mouse. It moves about, so its light is not
/// baked: no shadows but its own, and no bounces.
pub(super) struct Loose {
    /// Position, normal and colour.
    model: Vec<[Vec3; 3]>,
    /// What its textures need, if it has any.
    textured: Vec<glb::Vertex>,
    /// The vertices of the mouse's left and right button, and their hinges.
    buttons: Vec<(Range<usize>, Vec3)>,
    /// Which of them are down.
    pub(super) pressed: [bool; 2],
    /// Each patch counts as this many points squared.
    points: usize,
    pub(super) indices: Vec<u32>,
    /// In the scene, as the rest of it.
    pub(super) positions: Vec<Vec3>,
    transfer: Vec<Transfer>,
    ambient: Vec<Vec3>,
    mixed: bool,
}

impl Loose {
    pub(super) fn phone() -> Self {
        let (model, indices) = read_model(PHONE);
        Self::new(model.collect(), Vec::new(), indices.collect(), PHONE_POINTS)
    }

    pub(super) fn mouse() -> Self {
        let mesh = glb::mesh(MOUSE).expect("an embedded model");
        let model = mesh.vertices.iter();
        let model = model.map(|v| [v.position, v.normal, v.glow]).collect();
        let buttons = ["Button_Left", "Button_Right"].map(|name| {
            let part = mesh.parts.iter().find(|part| part.name == name);
            let part = part.expect("a button of the mouse");
            (part.vertices.clone(), part.position)
        });
        Self {
            buttons: buttons.into(),
            ..Self::new(model, mesh.vertices, mesh.indices, MOUSE_POINTS)
        }
    }

    fn new(
        model: Vec<[Vec3; 3]>,
        textured: Vec<glb::Vertex>,
        indices: Vec<u32>,
        points: usize,
    ) -> Self {
        Self {
            model,
            textured,
            buttons: Vec::new(),
            pressed: [false; 2],
            points,
            indices,
            positions: Vec::new(),
            transfer: Vec::new(),
            ambient: Vec::new(),
            mixed: false,
        }
    }

    pub(super) fn colors(&self) -> Vec<Vec3> {
        self.model.iter().map(|v| v[2]).collect()
    }

    /// As `Surface::vertices`, with it turned by `rotation`.
    pub(super) fn surface(&self, rotation: Quat) -> Vec<[f32; 9]> {
        let vertices = self.textured.iter();
        vertices.map(|v| surface_vertex(v, rotation)).collect()
    }

    /// Put it at `pose` in the scene.
    pub(super) fn place(&mut self, pose: &Pose, mixed: bool) {
        self.mixed = mixed;
        self.positions.clear();
        self.transfer.clear();
        self.ambient.clear();
        let press = Quat::from_rotation_x(MOUSE_PRESS);
        for (i, [position, normal, _]) in self.model.iter().enumerate() {
            let mut buttons = self.buttons.iter().zip(self.pressed);
            let position = match buttons.find(|((button, _), down)| *down && button.contains(&i)) {
                Some(((_, hinge), _)) => *hinge + press * (*position - *hinge),
                None => *position,
            };
            let (at, normal) = (pose.at(position), pose.rotation * *normal);
            self.positions.push(at);
            self.transfer
                .push(share(|_, _| false, at, normal, self.points));
            self.ambient.push(if mixed {
                // `real_light` over the half sphere.
                real_light(normal * (2.0 / 3.0))
            } else {
                CEILING * (0.5 + 0.5 * normal.y)
            });
        }
    }

    pub(super) fn light(&self, patches: &Patches, level: f32, out: &mut Vec<Vec3>) {
        add_up(
            &self.transfer,
            &self.ambient,
            self.mixed,
            patches,
            level,
            out,
        );
    }
}

/// A frame scaled down to its colours, linear.
pub(super) struct Colors([Vec3; Colors::CELLS.0 * Colors::CELLS.1]);

static LINEAR: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|i| (i as f32 / 255.0).powf(2.2)));

impl Colors {
    const CELLS: (usize, usize) = (16, 12);
    /// Pixels looked at in each cell, squared.
    const POINTS: usize = 4;

    pub(super) fn new(width: usize, height: usize, pixels: &[u32]) -> Self {
        let columns = Self::CELLS.0 * Self::POINTS;
        let rows = Self::CELLS.1 * Self::POINTS;
        let mut cells = [Vec3::ZERO; Self::CELLS.0 * Self::CELLS.1];
        for row in 0..rows {
            let y = (row * 2 + 1) * height / (rows * 2);
            for column in 0..columns {
                let x = (column * 2 + 1) * width / (columns * 2);
                let [r, g, b, _] = pixels[y * width + x].to_ne_bytes();
                cells[row / Self::POINTS * Self::CELLS.0 + column / Self::POINTS] +=
                    Vec3::from_array([r, g, b].map(|c| LINEAR[c as usize]));
            }
        }
        Self(cells.map(|c| c / (Self::POINTS * Self::POINTS) as f32))
    }

    /// What the screen's patches show, with the part `crop` of the frame at
    /// `rect` of a screen of `size` pixels.
    pub(super) fn patches(
        &self,
        size: (u32, u32),
        rect: (f32, f32, f32, f32),
        crop: [f32; 4],
    ) -> Patches {
        const POINTS: usize = 4;
        let cells = Vec2::new(Self::CELLS.0 as f32, Self::CELLS.1 as f32);
        std::array::from_fn(|patch| {
            let mut sum = Vec3::ZERO;
            for point in 0..POINTS * POINTS {
                let x = (patch % PATCHES.0 * POINTS + point % POINTS) as f32 + 0.5;
                let y = (patch / PATCHES.0 * POINTS + point / POINTS) as f32 + 0.5;
                let x = x / (PATCHES.0 * POINTS) as f32 * size.0 as f32;
                let y = y / (PATCHES.1 * POINTS) as f32 * size.1 as f32;
                let uv = Vec2::new((x - rect.0) / rect.2, (y - rect.1) / rect.3);
                if !super::panel::inside(uv) {
                    continue;
                }
                let uv = Vec2::new(crop[0] + uv.x * crop[2], crop[1] + uv.y * crop[3]);
                let cell = (uv * cells).clamp(Vec2::ZERO, cells - 1.0).as_uvec2();
                sum += self.0[cell.y as usize * Self::CELLS.0 + cell.x as usize];
            }
            sum / (POINTS * POINTS) as f32
        })
    }
}

/// From the room to the clip space of an eye, whose view reaches as far as
/// the tangents left, right, up and down. Depth is 1 at `near`, 0 far away.
pub(super) fn view_projection(eye: Vec3, rotation: Quat, tan: [f32; 4], near: f32) -> Mat4 {
    let [left, right, up, down] = tan;
    let (w, h) = (right - left, up - down);
    let projection = Mat4::from_cols(
        Vec4::new(2.0 / w, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 2.0 / h, 0.0, 0.0),
        Vec4::new((right + left) / w, (up + down) / h, 0.0, -1.0),
        Vec4::new(0.0, 0.0, near, 0.0),
    );
    projection * Mat4::from_rotation_translation(rotation, eye).inverse()
}

#[cfg(test)]
#[path = "../tests/scene_tests.rs"]
mod tests;
