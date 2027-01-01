//! The light of the lamps, the window and the screen.

use super::*;

/// How much of the picture's light the dirt on the glass catches.
const DIRT_GLOW: f32 = 0.3;

/// The screen shines as this many patches, each of one colour.
pub(crate) const PATCHES: (usize, usize) = (4, 3);
pub(crate) const PATCH_COUNT: usize = PATCHES.0 * PATCHES.1;
/// Each patch counts as this many points squared when baking.
const PATCH_POINTS: usize = 4;
/// And as this many for what is within `NEAR` of the screen.
const NEAR_POINTS: usize = 12;
pub(crate) const NEAR: f32 = 0.03;
/// Brightness of the screen, as a lamp, against what it looks like.
pub(crate) const SCREEN_GAIN: f32 = 6.0;
/// The same in a real room, which is brighter.
const MIXED_GAIN: f32 = 2.0;
/// What is left of the desk lamp's light off the walls, for what moves about.
const AMBIENT: Vec3 = Vec3::new(0.09, 0.05, 0.02);
/// And of the street's, with the lamp off.
pub(crate) const NIGHT: Vec3 = Vec3::new(0.02, 0.009, 0.003);
/// `AMBIENT` in the brightness of the light on the desk, where something stands in the lamp's.
pub(crate) const SHADOW: f32 = 0.06;

/// The colour of each part of the screen, linear.
pub(crate) type Patches = [Vec3; PATCH_COUNT];
/// How much of each patch's light gets to a point.
pub(crate) type Transfer = [Vec3; PATCH_COUNT];

/// Which lamp lights what moves about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lamp {
    Desk,
    /// By the nightstand.
    Wall,
}

/// From how far away the wall lamp's light off the walls gets weaker.
const WALL_NEAR: f32 = 0.9;

impl Lamp {
    /// The nearest one to `at`. The wall lamp is only one when it `shines`.
    pub(crate) fn nearest(shapes: &Shapes, at: Vec3, shines: bool) -> Self {
        let desk = shapes.bulb.at.distance(at);
        let wall = shapes.wall_bulb.as_ref().filter(|_| shines);
        if wall.is_some_and(|wall| wall.at.distance(at) < desk) { Self::Wall } else { Self::Desk }
    }

    pub(crate) fn bulb(self, shapes: &Shapes) -> &Bulb {
        let Shapes { bulb, wall_bulb, .. } = shapes;
        wall_bulb.as_ref().filter(|_| self == Self::Wall).unwrap_or(bulb)
    }

    /// What is left of its light off the walls at `at`, on something that faces `normal`.
    pub(crate) fn around(self, shapes: &Shapes, at: Vec3, normal: Vec3) -> Vec3 {
        let part = match self {
            Self::Desk => 1.0,
            Self::Wall => (WALL_NEAR / self.bulb(shapes).at.distance(at).max(WALL_NEAR)).powi(2),
        };
        shapes.around(normal) * part
    }
}

/// How deep in the drawn desk something can be and still be over it.
pub(crate) const DEEP: f32 = 0.15;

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
    pub(crate) fn window_light(&self) -> Option<Vec3> {
        let light = self.lights.get(WINDOW_LIGHT).filter(|light| light.ambient.is_empty())?;
        light.at.or(light.hit.map(|hit| hit.middle()))
    }

    fn window_brightness(&self) -> f32 {
        self.lights.get(WINDOW_LIGHT).and_then(|light| light.brightness).unwrap_or(WINDOW_BRIGHTNESS)
    }

    /// How much of the window light gets to `at`, past the boards of the bookcase if that is in there.
    pub(crate) fn from_window(&self, bulb: Vec3, at: Vec3, normal: Vec3) -> f32 {
        let way = bulb - at;
        let cos = normal.dot(way.normalize());
        if cos <= 0.0 {
            return 0.0;
        }
        if let Some(case) = crate::shelf::bookcase(self)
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
    pub(crate) fn around(&self, normal: Vec3) -> Vec3 {
        self.sky.map_or(AMBIENT, |sky| sky * (0.65 + 0.35 * normal.y))
    }

    /// What the dirt on the glass is lit by.
    pub(crate) fn dirt_light(&self, patches: &Patches, mixed: bool, level: f32) -> Vec3 {
        let room = if mixed { real_light(Vec3::Z) } else { self.around(Vec3::Z) };
        room * level + patches.iter().sum::<Vec3>() * (DIRT_GLOW / PATCH_COUNT as f32)
    }

    /// How much of the room's own light gets to something with its middle at `at`: less in the bookcase.
    pub(crate) fn in_bookcase(&self, at: Vec3) -> f32 {
        let Some(case) = crate::shelf::bookcase(self).filter(|_| !self.is_hall()) else { return 1.0 };
        let away = (at - at.clamp(case.min, case.max)).length();
        SHELVED + (1.0 - SHELVED) * (away / SHELF_NEAR).min(1.0)
    }

    /// The window is in the wall.
    pub(crate) fn inside_room(&self, at: Vec3) -> Vec3 {
        at.clamp(self.room.min + OFFSET, self.room.max - OFFSET)
    }
}

/// The light of a real room from `dir`, which nothing here measures.
pub(crate) fn real_light(dir: Vec3) -> Vec3 {
    Vec3::splat(0.5 + 0.3 * dir.y)
}

/// The light on a vertex of an object as 16 bit fractions: how much of each patch's gets there,
/// the room's own and the window light out of `AMBIENT_MAX`, and the colour of the first as four bytes.
pub(crate) type Light = [u16; PATCH_COUNT + 6];
/// `scene.wgsl` has it too.
pub(crate) const AMBIENT_MAX: f32 = 16.0;

pub(crate) fn fraction(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

pub(crate) fn packed(transfer: &Transfer, ambient: Vec3) -> Light {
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
pub(crate) fn add_light(light: &mut Light, more: Vec3) {
    for (own, v) in light[PATCH_COUNT..].iter_mut().zip(more.to_array()) {
        *own = own.saturating_add(fraction(v / AMBIENT_MAX));
    }
}

/// What a screen that shows `patches` adds to the light, for the shader, and what is there with
/// the lamp off.
pub(crate) fn shine(patches: &Patches, mixed: bool) -> (Patches, Vec3) {
    let (gain, night) = if mixed {
        (MIXED_GAIN, Vec3::ZERO)
    } else {
        (SCREEN_GAIN, NIGHT)
    };
    (patches.map(|p| p * gain), night)
}

/// How much of its lamp's and of the screen's light gets to something, each of 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shade {
    pub(crate) by: Lamp,
    pub(crate) lamp: f32,
    pub(crate) screen: f32,
    /// How much of the room's own light gets to it.
    pub(crate) room: f32,
    /// How much of the window light does.
    pub(crate) window: f32,
    /// How bright the lamp's highlight is on it: none where only the room's own light gets.
    pub(crate) highlight: f32,
}

/// The light on something small at `pose`, with the monitor at `monitor`: all of it as much in
/// the shadow as `shade` has it, and no bounces.
pub(crate) fn light_alone(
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
pub(crate) type RoomLight = [u16; PATCH_COUNT + 2];

/// The share of each screen patch's light that gets straight to `at`.
pub(crate) fn direct(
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
pub(crate) fn share(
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
pub(crate) fn lamp(bulb: &Bulb, blocked: impl Fn(Vec3, Vec3) -> bool, at: Vec3, normal: Vec3) -> Vec3 {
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

pub(crate) fn brightness(color: Vec3) -> f32 {
    color.dot(Vec3::new(0.21, 0.72, 0.07))
}

/// A frame scaled down to its colours, linear.
pub(crate) struct Colors([Vec3; Colors::CELLS.0 * Colors::CELLS.1]);

pub(crate) static LINEAR: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|i| (i as f32 / 255.0).powf(2.2)));

impl Colors {
    const CELLS: (usize, usize) = (16, 12);
    /// Pixels looked at in each cell, squared.
    pub(crate) const POINTS: usize = 4;

    pub(crate) fn new(width: usize, height: usize, pixels: &[u32]) -> Self {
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
    pub(crate) fn patches(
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
                if !crate::panel::inside(uv) {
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
