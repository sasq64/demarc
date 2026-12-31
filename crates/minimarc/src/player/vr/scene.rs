//! The VR room: a monitor on a desk, lit by its screen and a lamp, or in mixed reality
//! the monitor and the keyboard alone. In metres, the eyes start at the origin and look along
//! -z.
//!
//! Nothing but the picture changes, so how much of each part of the screen
//! reaches each vertex is worked out once (`Scene::bake`), and lighting a
//! frame is a weighted sum.

use std::ops::Range;
use std::sync::LazyLock;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use serde::Deserialize;

use super::model_keys::{a1200_key, atari_key, c64_key, pc_key, spectrum_key, st_key};
use super::objects::{Bounds, Object, Role};
use super::pack::Mesh;
use super::panel::{Pose, Ray};
use super::room::{self, Bulb, Room, Shapes};
use crate::settings::Location;
use retro_core::libretro;

/// How high the desk is.
pub(super) const DESK: f32 = -0.45;
/// From the monitor's foot to the middle of its screen.
const FOOT: f32 = 0.1745;

pub(super) const SCREEN_CENTER: Vec3 = Vec3::new(0.0, DESK + FOOT, -0.8);
pub(super) const SCREEN_SIZE: Vec2 = Vec2::new(0.275, 0.206);

/// How far the glass is in front of the picture.
pub(super) const GLASS_DEPTH: f32 = 0.004;
/// It goes on into the frame, which hides its edges.
pub(super) const GLASS_MARGIN: f32 = 0.003;
/// How much of the picture's light the dirt on the glass catches.
const DIRT_GLOW: f32 = 0.3;

/// The screen shines as this many patches, each of one colour.
const PATCHES: (usize, usize) = (4, 3);
const PATCH_COUNT: usize = PATCHES.0 * PATCHES.1;
/// Each patch counts as this many points squared when baking.
const PATCH_POINTS: usize = 4;
/// And as this many for what is within `NEAR` of the screen.
const NEAR_POINTS: usize = 12;
const NEAR: f32 = 0.03;
/// Brightness of the screen, as a lamp, against what it looks like.
pub(super) const SCREEN_GAIN: f32 = 6.0;
/// The same in a real room, which is brighter.
const MIXED_GAIN: f32 = 2.0;
/// What is left of the desk lamp's light off the walls, for what moves about.
const AMBIENT: Vec3 = Vec3::new(0.09, 0.05, 0.02);
/// And of the street's, with the lamp off.
const NIGHT: Vec3 = Vec3::new(0.02, 0.009, 0.003);
/// `AMBIENT` in the brightness of the light on the desk, where something stands in the lamp's.
const SHADOW: f32 = 0.06;

const RAYS: usize = 96;
/// The drawn room has more vertices, and its light changes less.
const ROOM_POINTS: usize = 2;
const ROOM_RAY_STEP: usize = 3;
/// How often what bounces onto it is evened out, for having so few rays.
const SMOOTHING: usize = 6;
const BOUNCES: usize = 2;
/// Off the surface, so that it does not shadow itself.
const OFFSET: f32 = 0.002;

/// The colour of each part of the screen, linear.
pub(super) type Patches = [Vec3; PATCH_COUNT];
/// How much of each patch's light gets to a point.
type Transfer = [Vec3; PATCH_COUNT];

/// Not drawn, only there for the shadows and bounces of a model.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) struct Block {
    pub(super) min: Vec3,
    pub(super) max: Vec3,
    color: Vec3,
    /// Distance between vertices.
    cell: f32,
}

/// The middle of it is where the phone's model starts.
pub(super) const PHONE_SCREEN: Vec2 = Vec2::new(0.071, 0.1538);
/// How far a button of the mouse turns when it is down.
pub(super) const MOUSE_PRESS: f32 = -1.6 * std::f32::consts::PI / 180.0;
/// How far the joystick's stick leans, how far down its buttons go, and how long both take.
pub(super) const STICK_TILT: f32 = 14.0 * std::f32::consts::PI / 180.0;
pub(super) const FIRE_PRESS: f32 = 0.0018;
pub(super) const STICK_TIME: f32 = 0.1;

/// Which lamp lights what moves about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Lamp {
    Desk,
    /// By the nightstand.
    Wall,
}

/// From how far away the wall lamp's light off the walls gets weaker.
const WALL_NEAR: f32 = 0.9;

impl Lamp {
    /// The nearest one to `at`. The wall lamp is only one when it `shines`.
    pub(super) fn nearest(shapes: &Shapes, at: Vec3, shines: bool) -> Self {
        let desk = shapes.bulb.at.distance(at);
        let wall = shapes.wall_bulb.as_ref().filter(|_| shines);
        if wall.is_some_and(|wall| wall.at.distance(at) < desk) { Self::Wall } else { Self::Desk }
    }

    pub(super) fn bulb(self, shapes: &Shapes) -> &Bulb {
        let Shapes { bulb, wall_bulb, .. } = shapes;
        wall_bulb.as_ref().filter(|_| self == Self::Wall).unwrap_or(bulb)
    }

    /// What is left of its light off the walls at `at`, on something that faces `normal`.
    fn around(self, shapes: &Shapes, at: Vec3, normal: Vec3) -> Vec3 {
        let part = match self {
            Self::Desk => 1.0,
            Self::Wall => (WALL_NEAR / self.bulb(shapes).at.distance(at).max(WALL_NEAR)).powi(2),
        };
        shapes.around(normal) * part
    }
}

/// How deep in the drawn desk something can be and still be over it.
pub(super) const DEEP: f32 = 0.15;

/// How much of that gets into the bookcase, by eye beside its shelves, and from how far out all of it does.
const SHELVED: f32 = 0.25;
const SHELF_NEAR: f32 = 0.25;

/// Which of `Shapes::lights` hangs in the window, and how bright it is at a metre in a pack that does not say so.
const WINDOW_LIGHT: usize = 3;
const WINDOW_BRIGHTNESS: f32 = 0.507;
/// How much of that is left off the walls, for what moves about.
const WINDOW_AROUND: f32 = 0.08;

impl Shapes {
    /// Where the window light is.
    fn window_light(&self) -> Option<Vec3> {
        Some(self.lights.get(WINDOW_LIGHT)?.hit?.middle())
    }

    fn window_brightness(&self) -> f32 {
        self.lights.get(WINDOW_LIGHT).and_then(|light| light.brightness).unwrap_or(WINDOW_BRIGHTNESS)
    }

    /// How much of the window light gets to `at`, past the boards of the bookcase if that is in there.
    fn from_window(&self, bulb: Vec3, at: Vec3, normal: Vec3) -> f32 {
        let way = bulb - at;
        let cos = normal.dot(way.normalize());
        if cos <= 0.0 {
            return 0.0;
        }
        if let Some(case) = super::shelf::bookcase(self)
            && at.cmpge(case.min).all()
            && at.cmple(case.max).all()
            && way.x > 0.0
        {
            let out = at.y + way.y * ((case.max.x - at.x) / way.x).min(1.0);
            let is_between = |board: &Bounds| {
                let middle = board.middle();
                let is_in_case = middle.x < case.max.x && middle.z > case.min.z && middle.z < case.max.z;
                is_in_case && at.y.min(out) < board.max.y - OFFSET && board.max.y + OFFSET < at.y.max(out)
            };
            if self.rests.iter().any(is_between) {
                return 0.0;
            }
        }
        self.window_brightness() * cos / way.length_squared()
    }

    /// What is left of the house's light for what moves about, on something that faces `normal`.
    fn around(&self, normal: Vec3) -> Vec3 {
        self.sky.map_or(AMBIENT, |sky| sky * (0.65 + 0.35 * normal.y))
    }

    /// What the dirt on the glass is lit by.
    pub(super) fn dirt_light(&self, patches: &Patches, mixed: bool, level: f32) -> Vec3 {
        let room = if mixed { real_light(Vec3::Z) } else { self.around(Vec3::Z) };
        room * level + patches.iter().sum::<Vec3>() * (DIRT_GLOW / PATCH_COUNT as f32)
    }

    /// The drawn furniture that things are put down on, from the undersides of the tops: the desk and the nightstand.
    pub(super) fn tops(&self) -> impl Iterator<Item = Bounds> + use<> {
        let table = self.table();
        let desk = Bounds { min: table.min, max: table.max.with_y(DESK) };
        std::iter::once(desk).chain(self.nightstand)
    }

    /// The one that what is let go at `at` falls on.
    pub(super) fn top_under(&self, at: Vec3) -> Option<Bounds> {
        self.tops().find(|top| is_over(top, at) && at.y > top.max.y - DEEP)
    }

    /// Where the foot of something that is carried goes at `at`: not through the drawn desk or nightstand.
    pub(super) fn keep_above(&self, at: Vec3) -> Vec3 {
        self.top_under(at).map_or(at, |top| at.with_y(at.y.max(top.max.y)))
    }

    /// Where the mouse gets when it slides from `at` towards `to`: not over the
    /// edge of the drawn table or nightstand.
    pub(super) fn slide(&self, at: Vec3, to: Vec3, mixed: bool) -> Vec3 {
        let to = Vec3::new(to.x, at.y, to.z);
        let is_on = |top: &Bounds| !mixed && is_over(top, at) && (at.y - top.max.y).abs() < 1e-3;
        let top = self.tops().find(is_on);
        top.map_or(to, |top| to.clamp(top.min.with_y(at.y), top.max.with_y(at.y)))
    }

    /// The desk lamp of the drawn room.
    pub(super) fn hit_lamp(&self, ray: Ray) -> Option<f32> {
        let foot = hit_box(self.lamp_foot.min, self.lamp_foot.max, 0.0, ray);
        let rods = self.lamp.iter();
        rods.filter_map(|rod| hit_rod(rod.from, rod.to, rod.radius, ray))
            .chain(foot)
            .min_by(f32::total_cmp)
    }

    /// How much of the room's own light gets to something with its middle at `at`: less in the bookcase.
    fn in_bookcase(&self, at: Vec3) -> f32 {
        let Some(case) = super::shelf::bookcase(self).filter(|_| !self.is_hall()) else { return 1.0 };
        let away = (at - at.clamp(case.min, case.max)).length();
        SHELVED + (1.0 - SHELVED) * (away / SHELF_NEAR).min(1.0)
    }

    /// The window is in the wall.
    fn inside_room(&self, at: Vec3) -> Vec3 {
        at.clamp(self.room.min + OFFSET, self.room.max - OFFSET)
    }
}

/// The light of a real room from `dir`, which nothing here measures.
fn real_light(dir: Vec3) -> Vec3 {
    Vec3::splat(0.5 + 0.3 * dir.y)
}

/// How far along a ray the box is, with `margin` around it.
pub(super) fn hit_box(min: Vec3, max: Vec3, margin: f32, ray: Ray) -> Option<f32> {
    let (near, far, _, _) = cross(min - margin, max + margin, ray.from, inverse(ray.dir));
    (near < far && far > 0.0).then_some(near.max(0.0))
}

fn is_over(top: &Bounds, at: Vec3) -> bool {
    at.x >= top.min.x && at.x <= top.max.x && at.z >= top.min.z && at.z <= top.max.z
}

/// How far along a ray a rod from `a` to `b` is.
fn hit_rod(a: Vec3, b: Vec3, radius: f32, ray: Ray) -> Option<f32> {
    let Ray { from, dir } = ray;
    let (rod, way) = (b - a, from - a);
    let slant = dir.dot(rod);
    let across = rod.length_squared() - slant * slant;
    let along = if across > 1e-9 {
        ((rod.dot(way) - slant * dir.dot(way)) / across).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let distance = along * slant - dir.dot(way);
    let deep = radius * radius - (way + dir * distance - rod * along).length_squared();
    (distance > 0.0 && deep > 0.0).then(|| (distance - deep.sqrt()).max(0.0))
}

/// One side of a block, as a grid of vertices.
struct Face {
    first: usize,
    cells: [usize; 2],
    axes: [usize; 2],
}

/// A key of the keyboard.
pub(super) struct Key {
    pub(super) code: libretro::retro_key,
    /// How far it goes down, in the model's own size.
    pub(super) travel: f32,
    /// Of the keyboard's mesh.
    pub(super) vertices: Range<usize>,
    /// Its middle, with +y the way it comes up.
    pub(super) pose: Pose,
    /// Its size, as `pose` has it.
    min: Vec3,
    max: Vec3,
}

impl Key {
    pub(super) fn hit(&self, ray: Ray) -> Option<f32> {
        let ray = ray.within(&self.pose);
        Some(hit_box(self.min, self.max, 0.0, ray)? * self.pose.scale)
    }

    /// Whether a ray passes by no more than `margin`.
    pub(super) fn is_near(&self, margin: f32, ray: Ray) -> bool {
        let ray = ray.within(&self.pose);
        hit_box(self.min, self.max, margin / self.pose.scale, ray).is_some()
    }

    /// Whether `point` is over it, or down in it.
    pub(super) fn is_at(&self, point: Vec3) -> bool {
        let at = self.pose.find(point);
        (self.min.x..=self.max.x).contains(&at.x) && (self.min.z..=self.max.z).contains(&at.z)
    }

    /// How far above its top `point` is, when it is not pressed.
    pub(super) fn height(&self, point: Vec3) -> f32 {
        (self.pose.find(point).y - self.max.y) * self.pose.scale
    }
}

/// Those of a keyboard.
pub(super) fn keys(object: &Object, mesh: &Mesh) -> Vec<Key> {
    let mut keys: Vec<Key> = Vec::new();
    let (key_of, travel): (fn(&str) -> _, _) = match object.id.as_str() {
        "a1200" => (a1200_key, 0.004),
        "spectrum" => (spectrum_key, 0.0025),
        "atari800xl" => (atari_key, 0.0035),
        "atarist" => (st_key, 0.004),
        "modelm" => (pc_key, 0.004),
        _ => (c64_key, 0.004),
    };
    for part in &mesh.parts {
        // It is on its key.
        if part.name == "LED_CapsLock"
            && let Some(key) = keys.last_mut()
        {
            key.vertices.end = part.range().end;
        }
        let Some(code) = part.name.strip_prefix("Key_").and_then(key_of) else {
            continue;
        };
        let pose = Pose {
            position: part.position,
            rotation: part.rotation,
            scale: object.scale,
        };
        let own = mesh.positions[part.range()].iter().map(|p| pose.find(*p));
        let (min, max) = own.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        // The 800XL's console keys are in a row of their own.
        let console = object.id == "atari800xl" && (libretro::RETROK_F2..=libretro::RETROK_F6).contains(&code);
        // The ST's function keys are flat, in the ledge behind.
        let function = object.id == "atarist" && (libretro::RETROK_F1..=libretro::RETROK_F10).contains(&code);
        keys.push(Key {
            code,
            travel: if console {
                0.0015
            } else if function {
                0.002
            } else {
                travel
            },
            vertices: part.range(),
            pose,
            min,
            max,
        });
    }
    keys
}

/// Something in the scene that throws shadows, and moves.
struct Body {
    /// Of `Scene::blocks`, and around them.
    blocks: Range<usize>,
    bounds: Bounds,
    /// The vertices of those, and of its mesh.
    faces: Range<usize>,
    model: Range<usize>,
}

pub(super) struct Scene {
    pub(super) shapes: &'static Shapes,
    positions: Vec<Vec3>,
    colors: Vec<Vec3>,
    normals: Vec<Vec3>,
    /// The furniture, then those of `bodies`.
    blocks: Vec<Block>,
    furniture: usize,
    bodies: Vec<Body>,
    /// Which of them has the screen.
    screen: usize,
    /// Without the room and its furniture.
    mixed: bool,
    /// The room itself, unless `mixed`.
    pub(super) room: Option<Room>,
    /// Six for each of `blocks`, then the room's: x, y and z, low side first.
    faces: Vec<Face>,
}

/// Where each of a scene's bodies is.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Placed(pub(super) Vec<Pose>);

impl Placed {
    pub(super) fn is_near(&self, other: &Self) -> bool {
        self.0.iter().zip(&other.0).all(|(a, b)| a.is_near(b))
    }
}

/// The light on a scene's vertices.
pub(super) struct Baked {
    pub(super) placed: Placed,
    /// What each of the bodies is lit by.
    pub(super) lamps: Vec<Lamp>,
    /// On the mesh of each of the bodies.
    pub(super) bodies: Vec<Vec<Light>>,
    /// The light on `Room::lit`.
    pub(super) room: Vec<RoomLight>,
    #[cfg(test)]
    all: Vec<(Transfer, Vec3)>,
}

/// The light on a vertex of an object as 16 bit fractions: how much of each patch's gets there,
/// the room's own and the window light out of `AMBIENT_MAX`, and the colour of the first as four bytes.
pub(super) type Light = [u16; PATCH_COUNT + 6];
/// `scene.wgsl` has it too.
const AMBIENT_MAX: f32 = 16.0;

fn fraction(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

fn packed(transfer: &Transfer, ambient: Vec3) -> Light {
    let sum = transfer.iter().sum::<Vec3>();
    // At most 1 in each, for the bytes.
    let most = sum.max_element();
    let tint = if most > 0.0 { sum / most } else { Vec3::ONE };
    let tint = tint
        .extend(1.0)
        .to_array()
        .map(|v| (v * 255.0).round() as u8);
    let mut out = [0; PATCH_COUNT + 6];
    for (out, t) in out.iter_mut().zip(transfer) {
        *out = fraction(t.max_element());
    }
    for (out, v) in out[PATCH_COUNT..].iter_mut().zip(ambient.to_array()) {
        *out = fraction(v / AMBIENT_MAX);
    }
    out[PATCH_COUNT + 4] = u16::from_ne_bytes([tint[0], tint[1]]);
    out[PATCH_COUNT + 5] = u16::from_ne_bytes([tint[2], tint[3]]);
    out
}

/// Have more of the room's own light there.
pub(super) fn add_light(light: &mut Light, more: Vec3) {
    for (own, v) in light[PATCH_COUNT..].iter_mut().zip(more.to_array()) {
        *own = own.saturating_add(fraction(v / AMBIENT_MAX));
    }
}

/// What a screen that shows `patches` adds to the light, for the shader, and what is there with
/// the lamp off.
pub(super) fn shine(patches: &Patches, mixed: bool) -> (Patches, Vec3) {
    let (gain, night) = if mixed {
        (MIXED_GAIN, Vec3::ZERO)
    } else {
        (SCREEN_GAIN, NIGHT)
    };
    (patches.map(|p| p * gain), night)
}

/// How much of its lamp's and of the screen's light gets to something, each of 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shade {
    pub(super) by: Lamp,
    pub(super) lamp: f32,
    pub(super) screen: f32,
    /// How much of the room's own light gets to it.
    room: f32,
    /// How much of the window light does.
    window: f32,
    /// How bright the lamp's highlight is on it: none where only the room's own light gets.
    pub(super) highlight: f32,
}

/// The light on something small at `pose`, with the monitor at `monitor`: all of it as much in
/// the shadow as `shade` has it, and no bounces.
pub(super) fn light_alone(
    shapes: &Shapes,
    mesh: &Mesh,
    pose: &Pose,
    monitor: &Pose,
    shade: Shade,
    mixed: bool,
    points: usize,
) -> Vec<Light> {
    let vertices = mesh.positions.iter().zip(&mesh.normals);
    let window = shapes.window_light().filter(|_| !mixed);
    let lights = vertices.map(|(position, normal)| {
        let (at, normal) = (pose.at(*position), pose.rotation * *normal);
        let ambient = if mixed {
            // `real_light` over the half sphere.
            real_light(normal * (2.0 / 3.0))
        } else {
            shade.by.around(shapes, at, normal) * shade.room
                + lamp(shade.by.bulb(shapes), |_, _| false, at, normal) * shade.lamp
        };
        let screen = share(|_, _| false, monitor, at, normal, points);
        let mut light = packed(&screen.map(|t| t * shade.screen), ambient);
        let by_window = window.map_or(0.0, |bulb| {
            shapes.from_window(bulb, at, normal) * shade.window
                + shapes.window_brightness() * WINDOW_AROUND * shade.room
        });
        light[PATCH_COUNT + 3] = fraction(by_window / AMBIENT_MAX);
        light
    });
    lights.collect()
}

/// How much of each patch's light gets to a vertex of the room, and then how much of the lamp's
/// that is in its lightmap, as 16 bit fractions.
pub(super) type RoomLight = [u16; PATCH_COUNT + 2];

/// Texels of `Scene::bake_desk`, from the back left.
pub(super) const DESK_SHADE: (usize, usize) = (1024, 512);
/// How many of those, squared, are looked at as one to find the edges.
const DESK_CELL: usize = 2;
/// Points on the lamp for a texel at an edge.
const EDGE_POINTS: usize = 32;

/// What the bodies leave of the lamp's light in a cell of the desk.
#[derive(Clone, Copy, Default, PartialEq)]
enum Cover {
    #[default]
    Clear,
    Dark,
    Edge,
}

/// Where a ray from `from` enters and leaves a box, and by which axes.
fn cross(min: Vec3, max: Vec3, from: Vec3, inverse: Vec3) -> (f32, f32, usize, usize) {
    let a = (min - from) * inverse;
    let b = (max - from) * inverse;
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

fn blocked_by(blocks: &[Block], from: Vec3, to: Vec3) -> bool {
    let inverse = inverse(to - from);
    blocks.iter().any(|b| {
        let (near, far, _, _) = cross(b.min, b.max, from, inverse);
        near < far && near < 0.999 && far > 1e-4
    })
}

/// The share of each screen patch's light that gets straight to `at`.
fn direct(
    blocked: impl Fn(Vec3, Vec3) -> bool,
    monitor: &Pose,
    at: Vec3,
    normal: Vec3,
) -> Transfer {
    let at = at + normal * OFFSET;
    let away = (monitor.find(at) - SCREEN_CENTER).abs() - (SCREEN_SIZE * 0.5).extend(0.0);
    let side = if away.max(Vec3::ZERO).length() < NEAR {
        NEAR_POINTS
    } else {
        PATCH_POINTS
    };
    share(blocked, monitor, at, normal, side)
}

/// The same with `side` points squared for each patch, right at `at`.
fn share(
    blocked: impl Fn(Vec3, Vec3) -> bool,
    monitor: &Pose,
    from: Vec3,
    normal: Vec3,
    side: usize,
) -> Transfer {
    // As the monitor has it.
    let (at, normal) = (monitor.find(from), monitor.rotation.inverse() * normal);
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
            if normal.dot(dir) > 0.0 && dir.z < 0.0 && !blocked(from, monitor.at(to)) {
                sum += area * cos / (std::f32::consts::PI * square + area);
            }
        }
        Vec3::splat(sum)
    })
}

/// The light of a lamp on `at`.
fn lamp(bulb: &Bulb, blocked: impl Fn(Vec3, Vec3) -> bool, at: Vec3, normal: Vec3) -> Vec3 {
    const POINTS: usize = 4;
    let at = at + normal * OFFSET;
    let aim = bulb.aim.normalize();
    let way = bulb.at - at;
    let dir = way.normalize();
    let edge = bulb.angle.to_radians().cos();
    let cone = ((-dir.dot(aim) - edge) / ((1.0 - edge) * bulb.blend)).clamp(0.0, 1.0);
    let cos = normal.dot(dir);
    if cone == 0.0 || cos <= 0.0 {
        return Vec3::ZERO;
    }
    let (x, y) = aim.any_orthonormal_pair();
    let seen = (0..POINTS).filter(|i| {
        let angle = (*i as f32 + 0.5) / POINTS as f32 * std::f32::consts::TAU;
        !blocked(
            at,
            bulb.at + (x * angle.cos() + y * angle.sin()) * bulb.size,
        )
    });
    let seen = seen.count() as f32 / POINTS as f32;
    bulb.light * (cone * cone * (3.0 - 2.0 * cone) * cos * seen / way.length_squared())
}

fn brightness(color: Vec3) -> f32 {
    color.dot(Vec3::new(0.21, 0.72, 0.07))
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
    /// With those of `objects` that have blocks as its bodies.
    pub(super) fn new(location: Location, mixed: bool, objects: &[(&Object, &Mesh)]) -> Self {
        let shapes = room::shapes(location);
        let furniture: &[_] = if mixed { &[] } else { &shapes.blocks };
        let mut scene = Self {
            shapes,
            blocks: furniture.to_vec(),
            furniture: furniture.len(),
            bodies: Vec::new(),
            screen: 0,
            mixed,
            room: (!mixed).then(|| Room::new(location).expect("the embedded room")),
            positions: Vec::new(),
            colors: Vec::new(),
            normals: Vec::new(),
            faces: Vec::new(),
        };
        for block in furniture {
            scene.add(block, 1.0);
        }
        for (i, (object, _)) in objects.iter().enumerate() {
            if object.role == Role::Screen {
                scene.screen = i;
            }
            let (block, face) = (scene.blocks.len(), scene.positions.len());
            let mut bounds = Bounds {
                min: Vec3::MAX,
                max: Vec3::MIN,
            };
            for block in &object.blocks {
                scene.add(block, 1.0);
                scene.blocks.push(*block);
                bounds.min = bounds.min.min(block.min);
                bounds.max = bounds.max.max(block.max);
            }
            scene.bodies.push(Body {
                blocks: block..scene.blocks.len(),
                bounds,
                faces: face..scene.positions.len(),
                model: 0..0,
            });
        }
        if !mixed {
            scene.add(&shapes.room, -1.0);
        }
        for (body, (_, mesh)) in scene.bodies.iter_mut().zip(objects) {
            let first = scene.positions.len();
            scene.positions.extend(&mesh.positions);
            scene.normals.extend(&mesh.normals);
            body.model = first..scene.positions.len();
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
            self.faces.push(Face { first, cells, axes });
        }
    }

    /// What a vertex moves with.
    fn mover<'a>(&self, i: usize, placed: &'a Placed) -> Option<&'a Pose> {
        let own = |body: &Body| body.faces.contains(&i) || body.model.contains(&i);
        Some(&placed.0[self.bodies.iter().position(own)?])
    }

    /// Where a vertex is and faces.
    fn vertex(&self, i: usize, placed: &Placed) -> (Vec3, Vec3) {
        let (at, normal) = (self.positions[i], self.normals[i]);
        match self.mover(i, placed) {
            Some(pose) => (pose.at(at), pose.rotation * normal),
            None => (at, normal),
        }
    }

    fn blocked(&self, placed: &Placed, from: Vec3, to: Vec3) -> bool {
        blocked_by(&self.blocks[..self.furniture], from, to) || self.blocked_by_bodies(placed, from, to)
    }

    fn blocked_by_bodies(&self, placed: &Placed, from: Vec3, to: Vec3) -> bool {
        let by = |(body, pose): (&Body, &Pose)| {
            // Most of the time, and turning takes a while.
            let (from, to) = if *pose == Pose::IDENTITY {
                (from, to)
            } else {
                (pose.find(from), pose.find(to))
            };
            let (near, far, _, _) =
                cross(body.bounds.min, body.bounds.max, from, inverse(to - from));
            near < far
                && near < 0.999
                && far > 1e-4
                && blocked_by(&self.blocks[body.blocks.clone()], from, to)
        };
        self.bodies.iter().zip(&placed.0).any(by)
    }

    pub(super) fn monitor<'a>(&self, placed: &'a Placed) -> &'a Pose {
        &placed.0[self.screen]
    }

    /// Whether something but the bookcase, which is open, is between `at` and the window light.
    fn blocks_window(&self, placed: &Placed, at: Vec3, bulb: Vec3) -> bool {
        let case = super::shelf::bookcase(self.shapes).is_some() as usize;
        blocked_by(&self.blocks[..self.furniture - case], at, bulb) || self.blocked_by_bodies(placed, at, bulb)
    }

    /// The shadow that the furniture and the bodies throw on something else, with `bounds` at `pose`, lit `by` that lamp.
    pub(super) fn shade(&self, placed: &Placed, bounds: Bounds, pose: &Pose, by: Lamp) -> Shade {
        // Of the way from the middle to a corner.
        const REACH: f32 = 0.7;
        // The middle and the corners.
        const POINTS: usize = 9;
        let monitor = self.monitor(placed);
        let screen = monitor.at(SCREEN_CENTER);
        let half = (bounds.max - bounds.min) * 0.5 * REACH;
        let corners = (0..POINTS - 1).map(|i| {
            let side = |bit: usize| if i & bit > 0 { 1.0 } else { -1.0 };
            half * Vec3::new(side(1), side(2), side(4))
        });
        let (mut bare, mut left) = (Vec2::ZERO, Vec2::ZERO);
        let window = self.shapes.window_light().filter(|_| !self.mixed);
        let mut by_window = 0.0;
        for offset in std::iter::once(Vec3::ZERO).chain(corners) {
            // Something flat is not in what it lies on.
            let at = pose.at(bounds.middle() + offset) + Vec3::Y * OFFSET;
            let light = |blocked: &dyn Fn(Vec3, Vec3) -> bool| {
                let bulb = (by.bulb(self.shapes).at - at).normalize();
                let from_screen = share(blocked, monitor, at, (screen - at).normalize(), 1);
                Vec2::new(
                    brightness(lamp(by.bulb(self.shapes), blocked, at, bulb)),
                    from_screen.iter().map(|t| t.x).sum(),
                )
            };
            by_window += window.map_or(0.0, |bulb| !self.blocks_window(placed, at, bulb) as u32 as f32);
            bare += light(&|_, _| false);
            left += light(&|from, to| self.blocked(placed, from, to));
        }
        let part = |left: f32, bare: f32| if bare > 0.0 { left / bare } else { 1.0 };
        let direct = left.x / POINTS as f32;
        let middle = pose.at(bounds.middle());
        Shade {
            by,
            lamp: part(left.x, bare.x),
            screen: part(left.y, bare.y),
            room: self.shapes.in_bookcase(middle),
            window: by_window / POINTS as f32,
            highlight: direct / (direct + brightness(by.around(self.shapes, middle, Vec3::Y))),
        }
    }

    /// The vertex nearest to what a ray hits.
    fn trace(&self, placed: &Placed, from: Vec3, dir: Vec3) -> Option<usize> {
        let room = &self.shapes.room;
        let ray = (from, dir, inverse(dir));
        let (_, mut distance, _, mut axis) = cross(room.min, room.max, from, ray.2);
        let mut hit = self.blocks.len();
        let mut own = ray;
        let furniture = (0..self.furniture, None, ray);
        let bodies = self.bodies.iter().zip(&placed.0).map(|(body, pose)| {
            // As long as the other, so that distances are the same along all.
            let ray = if *pose == Pose::IDENTITY {
                ray
            } else {
                let turned = pose.rotation.inverse() * dir / pose.scale;
                (pose.find(from), turned, inverse(turned))
            };
            (body.blocks.clone(), Some(body.bounds), ray)
        });
        for (blocks, bounds, ray) in std::iter::once(furniture).chain(bodies) {
            let (from, _, inverse) = ray;
            if let Some(Bounds { min, max }) = bounds {
                let (near, far, _, _) = cross(min, max, from, inverse);
                if near >= far || far <= 1e-4 || near >= distance {
                    continue;
                }
            }
            for i in blocks {
                let block = &self.blocks[i];
                let (near, far, enter, _) = cross(block.min, block.max, from, inverse);
                if near < far && far > 1e-4 && near < distance {
                    (distance, axis, hit, own) = (near.max(0.0), enter, i, ray);
                }
            }
        }
        if self.mixed && hit == self.blocks.len() {
            return None;
        }
        let (from, dir, _) = own;
        // A block is entered by the side facing the ray, the room left by the
        // far one.
        let high = (dir[axis] > 0.0) == (hit == self.blocks.len());
        let block = self.blocks.get(hit).unwrap_or(room);
        let face = &self.faces[hit * 6 + axis * 2 + high as usize];
        let at = (from + dir * distance - block.min) / (block.max - block.min);
        let [u, v] = [0, 1].map(|i| {
            let cells = face.cells[i];
            ((at[face.axes[i]] * cells as f32).round().max(0.0) as usize).min(cells)
        });
        Some(face.first + v * (face.cells[0] + 1) + u)
    }

    /// Light it with the bodies at `placed`, each by its own of the `lamps`.
    pub(super) fn bake(&self, placed: Placed, lamps: Vec<Lamp>, threads: usize) -> Baked {
        let len = self.positions.len();
        let direct = parallel(threads, len, |i| {
            let (at, normal) = self.vertex(i, &placed);
            direct(
                |from, to| self.blocked(&placed, from, to),
                &placed.0[self.screen],
                at,
                normal,
            )
        });
        let hits = parallel(threads, len, |i| {
            let (at, normal) = self.vertex(i, &placed);
            let (x, y) = normal.any_orthonormal_pair();
            let from = at + normal * OFFSET;
            let (mut hits, mut missed) = (Vec::with_capacity(RAYS), Vec3::ZERO);
            for d in DIRECTIONS.iter() {
                let dir = x * d.x + y * d.y + normal * d.z;
                match self.trace(&placed, from, dir) {
                    Some(hit) => hits.push(hit as u32),
                    None => missed += real_light(dir),
                }
            }
            (hits, missed)
        });
        let by_wall = lamps.contains(&Lamp::Wall);
        let window = self.shapes.window_light().filter(|_| !self.mixed);
        // Of the desk lamp, of the wall lamp and of the window light.
        let lamp = parallel(threads, len, |i| {
            if self.mixed {
                return [Vec3::ZERO; 3];
            }
            let (at, normal) = self.vertex(i, &placed);
            let sky = self.shapes.sky.map_or(Vec3::ZERO, |_| self.shapes.around(normal));
            let light = |by: Lamp| lamp(by.bulb(self.shapes), |from, to| self.blocked(&placed, from, to), at, normal);
            let by_window = window.map_or(0.0, |bulb| {
                let light = self.shapes.from_window(bulb, at, normal);
                let is_dark = light == 0.0 || self.blocks_window(&placed, at + normal * OFFSET, bulb);
                if is_dark { 0.0 } else { light }
            });
            let by_wall = if by_wall { light(Lamp::Wall) } else { Vec3::ZERO };
            [sky + light(Lamp::Desk), by_wall, Vec3::splat(by_window)]
        });

        let mut light = vec![(Transfer::default(), [Vec3::ZERO; 3]); len];
        for (light, direct) in light.iter_mut().zip(direct.iter().zip(&lamp)) {
            *light = (*direct.0, *direct.1);
        }
        for _ in 0..BOUNCES {
            light = parallel(threads, len, |i| {
                let (hits, missed) = &hits[i];
                let mut sum = (Transfer::default(), [*missed, Vec3::ZERO, Vec3::ZERO]);
                for &hit in hits {
                    let hit = hit as usize;
                    let color = self.colors[hit];
                    for (sum, light) in sum.0.iter_mut().zip(&light[hit].0) {
                        *sum += *light * color;
                    }
                    for (sum, light) in sum.1.iter_mut().zip(&light[hit].1) {
                        *sum += *light * color;
                    }
                }
                let share = 1.0 / RAYS as f32;
                (
                    std::array::from_fn(|p| direct[i][p] + sum.0[p] * share),
                    std::array::from_fn(|by| lamp[i][by] + sum.1[by] * share),
                )
            });
        }
        let room = self.room.as_ref();
        let room = room.map_or(Vec::new(), |room| {
            if room.by_map {
                let mut whole = [0; PATCH_COUNT + 2];
                whole[PATCH_COUNT] = u16::MAX;
                return vec![whole; room.positions.len()];
            }
            let bounced = parallel(threads, room.lit, |i| {
                self.bounced(&placed, &light, room, i)
            });
            let bounced = room.smooth(bounced, SMOOTHING);
            parallel(threads, room.lit, |i| {
                self.light_room(&placed, bounced[i], room, i)
            })
        });
        let bodies = self.bodies.iter().zip(&lamps).map(|(body, by)| {
            let light = light[body.model.clone()].iter();
            light
                .map(|(transfer, ambient)| {
                    let mut light = packed(transfer, ambient[*by as usize]);
                    light[PATCH_COUNT + 3] = fraction(brightness(ambient[2]) / AMBIENT_MAX);
                    light
                })
                .collect()
        });
        Baked {
            bodies: bodies.collect(),
            room,
            placed,
            lamps,
            #[cfg(test)]
            all: light.into_iter().map(|(transfer, [ambient, ..])| (transfer, ambient)).collect(),
        }
    }

    /// How much of the lamp's light is left on the desk's top, whose vertices are too far apart
    /// for the edge of a shadow. `fine` has more rays at the edges.
    pub(super) fn bake_desk(&self, placed: &Placed, fine: bool, threads: usize) -> Vec<u8> {
        if self.mixed {
            return Vec::new();
        }
        let (width, height) = DESK_SHADE;
        let (columns, rows) = (width / DESK_CELL, height / DESK_CELL);
        let table = self.shapes.table();
        // In texels.
        let on_desk = |x: f32, z: f32| {
            table.min + (table.max - table.min) * Vec3::new(x / width as f32, 1.0, z / height as f32)
        };
        let middle = |i: usize| {
            let at = |cell: usize| (cell as f32 + 0.5) * DESK_CELL as f32;
            on_desk(at(i % columns), at(i / columns))
        };
        if !fine {
            let cells = parallel(threads, columns * rows, |i| self.lamp_left(placed, middle(i), Vec3::Y));
            return parallel(threads, width * height, |i| {
                let at = |texel: usize, count: usize| {
                    let at = ((texel as f32 + 0.5) / DESK_CELL as f32 - 0.5).clamp(0.0, (count - 1) as f32);
                    (at as usize, (at as usize + 1).min(count - 1), at.fract())
                };
                let ((left, right, x), (back, front, z)) = (at(i % width, columns), at(i / width, rows));
                let row = |row: usize| cells[row * columns + left] * (1.0 - x) + cells[row * columns + right] * x;
                ((row(back) * (1.0 - z) + row(front) * z) * 255.0).round() as u8
            });
        }
        let covers = parallel(threads, columns * rows, |i| self.cover(placed, middle(i)));
        let texel = |i: usize| on_desk((i % width) as f32 + 0.5, (i / width) as f32 + 0.5);
        let near = |i: usize| {
            let (x, z) = (i % columns, i / columns);
            let mut around = (z.saturating_sub(1)..(z + 2).min(rows))
                .flat_map(|z| (x.saturating_sub(1)..(x + 2).min(columns)).map(move |x| z * columns + x));
            if around.all(|other| covers[other] == covers[i]) { covers[i] } else { Cover::Edge }
        };
        let mut out = vec![255; width * height];
        let mut left = Vec::new();
        for cell in 0..columns * rows {
            let cover = near(cell);
            if cover == Cover::Clear {
                continue;
            }
            let first = (cell / columns * width + cell % columns) * DESK_CELL;
            let own = (0..DESK_CELL).flat_map(|z| (0..DESK_CELL).map(move |x| first + z * width + x));
            left.extend(own.map(|i| (i, cover)));
        }
        // Dealt out, as the edges lie together and each thread should get as many.
        let left: Vec<_> = (0..threads).flat_map(|i| left.iter().skip(i).step_by(threads).copied()).collect();
        let shades = parallel(threads, left.len(), |i| {
            let (i, cover) = left[i];
            let at = texel(i);
            let bare = brightness(lamp(Lamp::Desk.bulb(self.shapes), |_, _| false, at, Vec3::Y));
            let (there, seen) = match cover {
                Cover::Edge => self.lamp_seen(placed, at),
                _ => (1.0, 0.0),
            };
            ((bare * seen + SHADOW) / (bare * there + SHADOW) * 255.0).round() as u8
        });
        for ((i, _), shade) in left.iter().zip(shades) {
            out[*i] = shade;
        }
        out
    }

    /// By the corners of a square around the lamp: no straight edge gets to the lamp without one of them.
    fn cover(&self, placed: &Placed, at: Vec3) -> Cover {
        let bulb = Lamp::Desk.bulb(self.shapes);
        let (x, y) = bulb.aim.normalize().any_orthonormal_pair();
        let from = at + Vec3::Y * OFFSET;
        let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
        let corners = corners.map(|(u, v)| bulb.at + (x * u + y * v) * bulb.size);
        let count = corners.iter().filter(|to| self.blocked_by_bodies(placed, from, **to)).count();
        let furniture = &self.blocks[..self.furniture];
        match count {
            0 => Cover::Clear,
            4 if !corners.iter().any(|to| blocked_by(furniture, from, *to)) => Cover::Dark,
            _ => Cover::Edge,
        }
    }

    /// The shares of the lamp that are seen from `at` on the desk past the furniture, and past the bodies too.
    fn lamp_seen(&self, placed: &Placed, at: Vec3) -> (f32, f32) {
        let bulb = Lamp::Desk.bulb(self.shapes);
        let (x, y) = bulb.aim.normalize().any_orthonormal_pair();
        let from = at + Vec3::Y * OFFSET;
        let furniture = &self.blocks[..self.furniture];
        let (mut there, mut seen) = (0, 0);
        for i in 0..EDGE_POINTS {
            // Evenly over the disc.
            let r = ((i as f32 + 0.5) / EDGE_POINTS as f32).sqrt() * bulb.size;
            let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
            let to = bulb.at + (x * cos + y * sin) * r;
            if !blocked_by(furniture, from, to) {
                there += 1;
                seen += !self.blocked_by_bodies(placed, from, to) as usize;
            }
        }
        (there as f32 / EDGE_POINTS as f32, seen as f32 / EDGE_POINTS as f32)
    }

    /// The share of the light in the lightmap that gets past the bodies, as it
    /// only has the furniture's shadows.
    fn lamp_left(&self, placed: &Placed, at: Vec3, normal: Vec3) -> f32 {
        let furniture = &self.blocks[..self.furniture];
        let bare = lamp(Lamp::Desk.bulb(self.shapes), |from, to| blocked_by(furniture, from, to), at, normal);
        let left = lamp(Lamp::Desk.bulb(self.shapes), |from, to| self.blocked(placed, from, to), at, normal);
        (brightness(left) + SHADOW) / (brightness(bare) + SHADOW)
    }

    /// How much of each patch's light bounces onto a vertex of the room, with `light` on the
    /// blocks.
    fn bounced(
        &self,
        placed: &Placed,
        light: &[(Transfer, [Vec3; 3])],
        room: &Room,
        i: usize,
    ) -> [f32; PATCH_COUNT] {
        let normal = room.normals[i];
        let from = self.shapes.inside_room(room.positions[i]) + normal * OFFSET;
        let (x, y) = normal.any_orthonormal_pair();
        // Each looks in other directions than its neighbours.
        let (sin, cos) = (i as f32 * 2.4).sin_cos();
        let (x, y) = (x * cos + y * sin, y * cos - x * sin);
        let mut sum = Transfer::default();
        for d in DIRECTIONS.iter().step_by(ROOM_RAY_STEP) {
            let dir = x * d.x + y * d.y + normal * d.z;
            if let Some(hit) = self.trace(placed, from, dir) {
                let color = self.colors[hit];
                for (sum, light) in sum.iter_mut().zip(&light[hit].0) {
                    *sum += *light * color;
                }
            }
        }
        sum.map(|sum| brightness(sum) / RAYS.div_ceil(ROOM_RAY_STEP) as f32)
    }

    fn light_room(
        &self,
        placed: &Placed,
        bounced: [f32; PATCH_COUNT],
        room: &Room,
        i: usize,
    ) -> RoomLight {
        let (at, normal) = (self.shapes.inside_room(room.positions[i]), room.normals[i]);
        let blocked = |from, to| self.blocked(placed, from, to);
        let from = at + normal * OFFSET;
        let direct = share(blocked, &placed.0[self.screen], from, normal, ROOM_POINTS);
        let lamp = self.lamp_left(placed, at, normal);
        std::array::from_fn(|i| match direct.get(i) {
            Some(direct) => fraction(direct.x + bounced[i]),
            None => fraction(lamp),
        })
    }
}

/// A frame scaled down to its colours, linear.
pub(in crate::player) struct Colors([Vec3; Colors::CELLS.0 * Colors::CELLS.1]);

static LINEAR: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|i| (i as f32 / 255.0).powf(2.2)));

impl Colors {
    const CELLS: (usize, usize) = (16, 12);
    /// Pixels looked at in each cell, squared.
    const POINTS: usize = 4;

    pub(in crate::player) fn new(width: usize, height: usize, pixels: &[u32]) -> Self {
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
#[path = "../../tests/scene_tests.rs"]
mod tests;
