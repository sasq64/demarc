//! Baking the light: what is lit, what throws shadows, and what bounces.

use super::*;

const RAYS: usize = 96;
/// The drawn room has more vertices, and its light changes less.
const ROOM_POINTS: usize = 2;
const ROOM_RAY_STEP: usize = 3;
/// How often what bounces onto it is evened out, for having so few rays.
const SMOOTHING: usize = 6;
const BOUNCES: usize = 2;
/// Off the surface, so that it does not shadow itself.
pub(crate) const OFFSET: f32 = 0.002;

/// Not drawn, only there for the shadows and bounces of a model.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct Block {
    pub(crate) min: Vec3,
    pub(crate) max: Vec3,
    pub(crate) color: Vec3,
    /// Distance between vertices.
    pub(crate) cell: f32,
}

/// One side of a block, as a grid of vertices.
pub(crate) struct Face {
    pub(crate) first: usize,
    pub(crate) cells: [usize; 2],
    pub(crate) axes: [usize; 2],
}

/// Something in the scene that throws shadows, and moves.
pub(crate) struct Body {
    /// Of `Scene::blocks`, and around them.
    pub(crate) blocks: Range<usize>,
    pub(crate) bounds: Bounds,
    /// The vertices of those, and of its mesh.
    pub(crate) faces: Range<usize>,
    pub(crate) model: Range<usize>,
}

pub(crate) struct Scene {
    pub(crate) shapes: &'static Shapes,
    pub(crate) positions: Vec<Vec3>,
    pub(crate) colors: Vec<Vec3>,
    pub(crate) normals: Vec<Vec3>,
    /// The furniture, then those of `bodies`.
    pub(crate) blocks: Vec<Block>,
    pub(crate) furniture: usize,
    pub(crate) bodies: Vec<Body>,
    /// Which of them has the screen.
    pub(crate) screen: usize,
    /// Without the room and its furniture.
    pub(crate) mixed: bool,
    /// The room itself, unless `mixed`.
    pub(crate) room: Option<Room>,
    /// Six for each of `blocks`, then the room's: x, y and z, low side first.
    pub(crate) faces: Vec<Face>,
}

/// Where each of a scene's bodies is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed(pub(crate) Vec<Pose>);

impl Placed {
    pub(crate) fn is_near(&self, other: &Self) -> bool {
        self.0.iter().zip(&other.0).all(|(a, b)| a.is_near(b))
    }
}

/// The light on a scene's vertices.
pub(crate) struct Baked {
    pub(crate) placed: Placed,
    /// What each of the bodies is lit by.
    pub(crate) lamps: Vec<Lamp>,
    /// On the mesh of each of the bodies.
    pub(crate) bodies: Vec<Vec<Light>>,
    /// The light on `Room::lit`.
    pub(crate) room: Vec<RoomLight>,
    #[cfg(test)]
    pub(crate) all: Vec<(Transfer, Vec3)>,
}

/// Texels of `Scene::bake_desk`, from the back left.
pub(crate) const DESK_SHADE: (usize, usize) = (1024, 512);
/// How many of those, squared, are looked at as one to find the edges.
const DESK_CELL: usize = 2;
/// Points on the lamp for a texel at an edge.
const EDGE_POINTS: usize = 32;

/// What the bodies leave of the lamp's light in a cell of the desk.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum Cover {
    #[default]
    Clear,
    Dark,
    Edge,
}

/// Where a ray from `from` enters and leaves a box, and by which axes.
pub(crate) fn cross(min: Vec3, max: Vec3, from: Vec3, inverse: Vec3) -> (f32, f32, usize, usize) {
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
pub(crate) fn inverse(dir: Vec3) -> Vec3 {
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

/// Directions spread over the half sphere around +z, more where they count.
static DIRECTIONS: LazyLock<[Vec3; RAYS]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let square = (i as f32 + 0.5) / RAYS as f32;
        let angle = (i as u32).reverse_bits() as f32 / 2f32.powi(32) * std::f32::consts::TAU;
        let r = square.sqrt();
        Vec3::new(r * angle.cos(), r * angle.sin(), (1.0 - square).sqrt())
    })
});

pub(crate) fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Fill a list of `len` with `f` of each index.
pub(crate) fn parallel<T: Send + Clone + Default>(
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
    pub(crate) fn new(location: Location, mixed: bool, objects: &[(&Object, &Mesh)]) -> Self {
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
    pub(crate) fn add(&mut self, block: &Block, out: f32) {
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
    pub(crate) fn vertex(&self, i: usize, placed: &Placed) -> (Vec3, Vec3) {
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

    pub(crate) fn monitor<'a>(&self, placed: &'a Placed) -> &'a Pose {
        &placed.0[self.screen]
    }

    /// Whether something but the bookcase, which is open, is between `at` and the window light.
    fn blocks_window(&self, placed: &Placed, at: Vec3, bulb: Vec3) -> bool {
        let case = crate::shelf::bookcase(self.shapes).is_some() as usize;
        blocked_by(&self.blocks[..self.furniture - case], at, bulb) || self.blocked_by_bodies(placed, at, bulb)
    }

    /// The shadow that the furniture and the bodies throw on something else, with `bounds` at `pose`, lit `by` that lamp.
    pub(crate) fn shade(&self, placed: &Placed, bounds: Bounds, pose: &Pose, by: Lamp) -> Shade {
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
    pub(crate) fn bake(&self, placed: Placed, lamps: Vec<Lamp>, threads: usize) -> Baked {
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
    pub(crate) fn bake_desk(&self, placed: &Placed, fine: bool, threads: usize) -> Vec<u8> {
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
    pub(crate) fn cover(&self, placed: &Placed, at: Vec3) -> Cover {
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
    pub(crate) fn lamp_seen(&self, placed: &Placed, at: Vec3) -> (f32, f32) {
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

    pub(crate) fn light_room(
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
