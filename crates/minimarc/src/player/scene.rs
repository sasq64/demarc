//! The VR room: a computer on a table, lit by its screen. In metres, the eyes
//! start at the origin and look along -z.
//!
//! Nothing but the picture changes, so how much of each part of the screen
//! reaches each vertex is worked out once (`Scene::bake`), and lighting a
//! frame is a weighted sum.

use std::sync::LazyLock;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};

pub(super) const SCREEN_CENTER: Vec3 = Vec3::new(0.0, -0.06, -0.95);
pub(super) const SCREEN_SIZE: Vec2 = Vec2::new(0.6, 0.45);

/// The screen shines as this many patches, each of one colour.
const PATCHES: (usize, usize) = (4, 3);
const PATCH_COUNT: usize = PATCHES.0 * PATCHES.1;
/// Each patch counts as this many points squared when baking.
const PATCH_POINTS: usize = 4;
/// Brightness of the screen, as a lamp, against what it looks like.
const SCREEN_GAIN: f32 = 6.0;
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

struct Block {
    min: Vec3,
    max: Vec3,
    color: Vec3,
    /// Distance between vertices.
    cell: f32,
}

const fn block(min: [f32; 3], max: [f32; 3], color: Vec3, cell: f32) -> Block {
    Block {
        min: Vec3::from_array(min),
        max: Vec3::from_array(max),
        color,
        cell,
    }
}

const WALLS: Vec3 = Vec3::new(0.42, 0.40, 0.42);
const WOOD: Vec3 = Vec3::new(0.36, 0.20, 0.10);
const BEIGE: Vec3 = Vec3::new(0.55, 0.49, 0.38);
const KEYS: Vec3 = Vec3::new(0.16, 0.13, 0.11);
const DARK: Vec3 = Vec3::new(0.05, 0.05, 0.05);

/// Seen from the inside.
const ROOM: Block = block([-2.2, -1.2, -2.2], [2.2, 1.3, 1.8], WALLS, 0.15);

const BLOCKS: &[Block] = &[
    // Table
    block([-0.9, -0.48, -1.6], [0.9, -0.45, -0.42], WOOD, 0.025),
    block([-0.88, -1.2, -1.58], [-0.82, -0.48, -1.52], WOOD, 0.1),
    block([0.82, -1.2, -1.58], [0.88, -0.48, -1.52], WOOD, 0.1),
    block([-0.88, -1.2, -0.5], [-0.82, -0.48, -0.44], WOOD, 0.1),
    block([0.82, -1.2, -0.5], [0.88, -0.48, -0.44], WOOD, 0.1),
    // Computer and its floppy drive
    block([-0.33, -0.45, -1.42], [0.33, -0.34, -0.9], BEIGE, 0.03),
    block([0.12, -0.39, -0.91], [0.28, -0.383, -0.899], DARK, 0.04),
    // Monitor: the tube, the front and its frame
    block([-0.26, -0.29, -1.42], [0.26, 0.17, -1.08], BEIGE, 0.05),
    block([-0.36, -0.335, -1.08], [0.36, 0.215, -0.953], BEIGE, 0.05),
    block([-0.36, -0.335, -0.953], [-0.3, 0.215, -0.92], BEIGE, 0.015),
    block([0.3, -0.335, -0.953], [0.36, 0.215, -0.92], BEIGE, 0.015),
    block([-0.3, 0.165, -0.953], [0.3, 0.215, -0.92], BEIGE, 0.015),
    block([-0.3, -0.335, -0.953], [0.3, -0.285, -0.92], BEIGE, 0.015),
    // Keyboard
    block([-0.23, -0.45, -0.72], [0.23, -0.425, -0.54], BEIGE, 0.02),
    block([-0.21, -0.425, -0.705], [0.21, -0.415, -0.675], KEYS, 0.02),
    block([-0.21, -0.425, -0.665], [0.21, -0.415, -0.635], KEYS, 0.02),
    block([-0.21, -0.425, -0.625], [0.21, -0.415, -0.595], KEYS, 0.02),
    block([-0.13, -0.425, -0.585], [0.13, -0.415, -0.555], KEYS, 0.02),
    // Mouse
    block([0.31, -0.45, -0.68], [0.37, -0.42, -0.57], BEIGE, 0.015),
];

/// One side of a block, as a grid of vertices.
struct Face {
    first: usize,
    cells: [usize; 2],
    axes: [usize; 2],
}

pub(super) struct Scene {
    pub(super) positions: Vec<Vec3>,
    pub(super) colors: Vec<Vec3>,
    pub(super) indices: Vec<u32>,
    normals: Vec<Vec3>,
    /// Six for each of `BLOCKS`, then the room's: x, y and z, low side first.
    faces: Vec<Face>,
    transfer: Vec<Transfer>,
    ambient: Vec<Vec3>,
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

fn blocked(from: Vec3, to: Vec3) -> bool {
    let inverse = inverse(to - from);
    BLOCKS.iter().any(|b| {
        let (near, far, _, _) = cross(b, from, inverse);
        near < far && near < 0.999 && far > 1e-4
    })
}

/// The share of each screen patch's light that gets straight to `at`.
fn direct(at: Vec3, normal: Vec3) -> Transfer {
    let at = at + normal * OFFSET;
    let points = PATCH_POINTS * PATCH_POINTS;
    let area = SCREEN_SIZE.x * SCREEN_SIZE.y / (PATCH_COUNT * points) as f32;
    std::array::from_fn(|patch| {
        let corner = Vec2::new((patch % PATCHES.0) as f32, (patch / PATCHES.0) as f32);
        let mut sum = 0.0;
        for point in 0..points {
            let inner = Vec2::new(
                (point % PATCH_POINTS) as f32 + 0.5,
                (point / PATCH_POINTS) as f32 + 0.5,
            ) / PATCH_POINTS as f32;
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

/// Fill a list of `len` with `f` of each index, on every core.
fn parallel<T: Send + Clone + Default>(len: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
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
    pub(super) fn new() -> Self {
        let mut scene = Self {
            positions: Vec::new(),
            colors: Vec::new(),
            indices: Vec::new(),
            normals: Vec::new(),
            faces: Vec::new(),
            transfer: Vec::new(),
            ambient: Vec::new(),
        };
        for block in BLOCKS {
            scene.add(block, 1.0);
        }
        scene.add(&ROOM, -1.0);
        scene.bake();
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
                    self.indices.extend(quad.map(|i| i as u32));
                }
            }
            self.faces.push(Face { first, cells, axes });
        }
    }

    /// The vertex nearest to what a ray hits.
    fn trace(&self, from: Vec3, dir: Vec3) -> usize {
        let inverse = inverse(dir);
        let (_, mut distance, _, mut axis) = cross(&ROOM, from, inverse);
        let mut hit = BLOCKS.len();
        for (i, block) in BLOCKS.iter().enumerate() {
            let (near, far, enter, _) = cross(block, from, inverse);
            if near < far && far > 1e-4 && near < distance {
                (distance, axis, hit) = (near.max(0.0), enter, i);
            }
        }
        // A block is entered by the side facing the ray, the room left by the
        // far one.
        let high = (dir[axis] > 0.0) == (hit == BLOCKS.len());
        let block = BLOCKS.get(hit).unwrap_or(&ROOM);
        let face = &self.faces[hit * 6 + axis * 2 + high as usize];
        let at = (from + dir * distance - block.min) / (block.max - block.min);
        let [u, v] = [0, 1].map(|i| {
            let cells = face.cells[i];
            ((at[face.axes[i]] * cells as f32).round().max(0.0) as usize).min(cells)
        });
        face.first + v * (face.cells[0] + 1) + u
    }

    fn bake(&mut self) {
        let len = self.positions.len();
        let direct = parallel(len, |i| direct(self.positions[i], self.normals[i]));
        let hits = parallel(len, |i| {
            let (at, normal) = (self.positions[i], self.normals[i]);
            let (x, y) = normal.any_orthonormal_pair();
            let from = at + normal * OFFSET;
            DIRECTIONS
                .iter()
                .map(|d| self.trace(from, x * d.x + y * d.y + normal * d.z) as u32)
                .collect::<Vec<_>>()
        });
        let ceiling = self.faces[BLOCKS.len() * 6 + 3].first;
        let ceiling = ceiling..self.faces[BLOCKS.len() * 6 + 4].first;

        let mut light = vec![(Transfer::default(), Vec3::ZERO); len];
        for (light, direct) in light.iter_mut().zip(&direct) {
            light.0 = *direct;
        }
        for _ in 0..BOUNCES {
            light = parallel(len, |i| {
                let mut sum = (Transfer::default(), Vec3::ZERO);
                for &hit in &hits[i] {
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
        (self.transfer, self.ambient) = light.into_iter().unzip();
    }

    /// The light on every vertex with the screen showing `patches`.
    pub(super) fn light(&self, patches: &Patches, out: &mut Vec<Vec3>) {
        let patches = patches.map(|p| p * SCREEN_GAIN);
        out.clear();
        out.extend(self.transfer.iter().zip(&self.ambient).map(|(t, ambient)| {
            t.iter()
                .zip(&patches)
                .fold(*ambient, |sum, (t, patch)| sum + *t * *patch)
        }));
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
