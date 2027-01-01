//! A box of a game as a thing: its walls, how it opens, and where what is in it lies.
//!
//! All is worked out with the box on its back: the front up, the left side, which is the spine, at -x and its
//! top at -z. One with a flap stands in its own frame, the front at +z.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec2, Vec3};

use super::book::Shape;
use super::objects::Bounds;
use super::panel::{Pose, Ray};
use super::scene::hit_box;
use crate::documents::art::{BoxType, Regions, Side};

/// How thick its cardboard is, and how much room a lid leaves around the tray.
const WALL: f32 = 0.0015;
const GAP: f32 = 0.0003;
/// How far from one point to the next on its sides, for the light.
const CELL: f32 = 0.04;
const GLOSS: f32 = 0.35;
/// How far a flap turns.
const FLAP_TURN: f32 = 150.0 * PI / 180.0;
/// How far the cover of a book type opens when something lies where it would go, of all of its way.
pub(super) const UPRIGHT: f32 = 0.6;
/// How far what is in one with a flap comes out, of its height, and how much more for each that is further back.
const RISE: f32 = 0.4;
const BEHIND: f32 = 0.012;
/// Between two things in a box, and to its walls.
const MARGIN: f32 = 0.002;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Tray,
    /// The flap, the lid or the cover.
    Lid,
}

/// A piece of cardboard, as it is when the box is shut.
struct Slab {
    part: Part,
    min: Vec3,
    max: Vec3,
    /// What is on each of its sides, in the order of `NORMALS`. None for the bare cardboard.
    prints: [Option<Side>; 6],
}

const NORMALS: [Vec3; 6] = [Vec3::Y, Vec3::NEG_Y, Vec3::NEG_X, Vec3::X, Vec3::NEG_Z, Vec3::Z];
/// The sides of the box that look that way.
const SIDES: [Side; 6] = [Side::Front, Side::Back, Side::Left, Side::Right, Side::Top, Side::Bottom];

pub(super) struct GameBox {
    kind: BoxType,
    /// How wide, thick and high it is on its back.
    size: Vec3,
    /// From its left, top, right and bottom to where things lie in it.
    margins: [f32; 4],
    slabs: Vec<Slab>,
}

/// Something to go in a box: its own bounds, and how it is turned to lie with its front up.
pub(super) struct Item {
    pub(super) bounds: Bounds,
    pub(super) turn: Quat,
}

/// Where that is in a box, and how far it comes out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Slot {
    pose: Pose,
    rise: f32,
}

impl Default for Slot {
    fn default() -> Self {
        Self { pose: Pose::IDENTITY, rise: 0.0 }
    }
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Turned about a line through `hinge`.
fn about(hinge: Vec3, rotation: Quat) -> Pose {
    Pose { position: hinge - rotation * hinge, rotation, scale: 1.0 }
}

fn moved(position: Vec3) -> Pose {
    Pose { position, ..Pose::IDENTITY }
}

/// The directions of u and v of a picture on that side, seen from outside.
fn axes(side: usize) -> (Vec3, Vec3) {
    match side {
        0 => (Vec3::X, Vec3::Z),
        1 => (Vec3::NEG_X, Vec3::Z),
        2 => (Vec3::Y, Vec3::Z),
        3 => (Vec3::NEG_Y, Vec3::Z),
        4 => (Vec3::X, Vec3::Y),
        _ => (Vec3::X, Vec3::NEG_Y),
    }
}

impl GameBox {
    /// One of that width, height and depth.
    pub(super) fn new(kind: BoxType, [width, height, depth]: [f32; 3], margins: [f32; 4]) -> Self {
        let size = Vec3::new(width, depth, height);
        // At least all walls of the tray.
        let margins = margins.map(|own| own.max(2.0 * WALL + GAP));
        let mut own = Self { kind, size, margins, slabs: Vec::new() };
        let (low, high) = own.hull();
        let all = SIDES.map(Some);
        match kind {
            BoxType::Simple => {
                own.add(Part::Lid, low, high.with_z(low.z + WALL), all);
                let top = low.with_z(low.z + WALL);
                let (a, b) = (top + Vec3::new(WALL, WALL, 0.0), high - WALL);
                own.add(Part::Tray, top, high.with_y(a.y), all);
                own.add(Part::Tray, top.with_y(b.y), high, all);
                own.add(Part::Tray, top.with_y(a.y), high.with_x(a.x).with_y(b.y), all);
                own.add(Part::Tray, top.with_x(b.x).with_y(a.y), high.with_y(b.y), all);
                own.add(Part::Tray, a.with_z(b.z), b.with_z(high.z), all);
            }
            BoxType::Lid => {
                let top = high.y - WALL;
                own.add_tray(low + Vec3::new(WALL + GAP, 0.0, WALL + GAP), (high - WALL - GAP).with_y(top));
                let start = own.slabs.len();
                own.add(Part::Lid, low.with_y(top), high, all);
                own.add_walls(Part::Lid, (low, high.with_y(top)), (low + WALL, high - WALL));
                own.slabs[start].prints[1] = Some(Side::Inside);
            }
            BoxType::Book => {
                let top = high.y - WALL;
                own.add_tray(low, high.with_y(top));
                let start = own.slabs.len();
                own.add(Part::Lid, low.with_y(top), high, all);
                own.slabs[start].prints[1] = Some(Side::Inside);
            }
        }
        own
    }

    fn hull(&self) -> (Vec3, Vec3) {
        let half = self.size.with_y(0.0) / 2.0;
        (-half, half.with_y(self.size.y))
    }

    /// The slabs have `prints` only on the sides of the whole box.
    fn add(&mut self, part: Part, min: Vec3, max: Vec3, prints: [Option<Side>; 6]) {
        let (low, high) = self.hull();
        // The tray in a lid is a little smaller.
        let near = |a: f32, b: f32| (a - b).abs() < WALL + 2.0 * GAP;
        let is_outside = [
            near(max.y, high.y) && (part != Part::Tray || self.kind == BoxType::Simple),
            near(min.y, low.y),
            near(min.x, low.x),
            near(max.x, high.x),
            near(min.z, low.z) && !(self.kind == BoxType::Simple && part == Part::Tray),
            near(max.z, high.z),
        ];
        let mut prints = prints;
        for (print, is_outside) in prints.iter_mut().zip(is_outside) {
            *print = print.filter(|_| is_outside);
        }
        self.slabs.push(Slab { part, min, max, prints });
    }

    /// The four walls from `low` to `high` around the space from `a` to `b`.
    fn add_walls(&mut self, part: Part, (low, high): (Vec3, Vec3), (a, b): (Vec3, Vec3)) {
        let all = SIDES.map(Some);
        self.add(part, low, high.with_x(a.x), all);
        self.add(part, low.with_x(b.x), high, all);
        self.add(part, low.with_x(a.x), high.with_x(b.x).with_z(a.z), all);
        self.add(part, low.with_x(a.x).with_z(b.z), high.with_x(b.x), all);
    }

    /// One that is open upwards.
    fn add_tray(&mut self, low: Vec3, high: Vec3) {
        self.add(Part::Tray, low, high.with_y(WALL), SIDES.map(Some));
        self.add_walls(Part::Tray, (low.with_y(WALL), high), self.space());
    }

    /// Where things lie in it.
    fn space(&self) -> (Vec3, Vec3) {
        let (low, high) = self.hull();
        let [left, top, right, bottom] = self.margins;
        (low + Vec3::new(left, 0.0, top), high - Vec3::new(right, 0.0, bottom))
    }

    /// From the box on its back to its own frame.
    fn stands(&self) -> Pose {
        if self.kind != BoxType::Simple {
            return Pose::IDENTITY;
        }
        let position = Vec3::new(0.0, self.size.z / 2.0, -self.size.y / 2.0);
        Pose { position, rotation: Quat::from_rotation_x(FRAC_PI_2), scale: 1.0 }
    }

    /// Where it is, in its own frame, when `lying` is where it would be on its back.
    pub(super) fn standing(&self, lying: &Pose) -> Pose {
        lying.put(&Pose::IDENTITY.within(&self.stands()))
    }

    /// How wide, thick and high it is on its back.
    pub(super) fn size(&self) -> Vec3 {
        self.size
    }

    /// The shut one in its own frame.
    pub(super) fn bounds(&self) -> Bounds {
        let Vec3 { x, y, z } = self.size;
        let size = if self.kind == BoxType::Simple { Vec3::new(x, z, y) } else { self.size };
        let half = size.with_y(0.0) / 2.0;
        Bounds { min: -half, max: half.with_y(size.y) }
    }

    /// What its cover lies on when it is open, in its own frame.
    pub(super) fn beside(&self) -> Option<Bounds> {
        let Bounds { min, max } = self.bounds();
        let beside = Bounds { min: min.with_x(min.x - self.size.x), max: max.with_x(min.x) };
        (self.kind == BoxType::Book).then_some(beside)
    }

    /// Seconds that it takes to open.
    pub(super) fn time(&self) -> f32 {
        if self.kind == BoxType::Lid { 1.6 } else { 0.9 }
    }

    /// Where a part is when the box is `open` of the way.
    fn part(&self, part: Part, open: f32) -> Pose {
        let (low, high) = self.hull();
        match (self.kind, part) {
            (BoxType::Simple, Part::Lid) => {
                let turn = Quat::from_rotation_x(-FLAP_TURN * smooth(0.0, 0.6, open));
                about(low, turn)
            }
            (BoxType::Lid, Part::Lid) => {
                // As deep as the box, so that what is on its sides is whole.
                let Vec3 { x: wide, y: deep, .. } = self.size;
                // Off the tray, over at its side, and under it.
                let (up, over, under) = (smooth(0.0, 0.25, open), smooth(0.2, 0.6, open), smooth(0.6, 0.82, open));
                let side = (wide + 0.02) * (over - under);
                let arc = (wide / 2.0 + deep) * (PI * over).sin();
                let middle = Vec3::new(side, deep / 2.0 + (deep + 0.01) * up * (1.0 - over) + arc, 0.0);
                let turn = Quat::from_rotation_z(-PI * over);
                let own = Vec3::Y * deep / 2.0;
                Pose { position: middle - turn * own, rotation: turn, scale: 1.0 }
            }
            (BoxType::Lid, _) => {
                let up = (self.size.y + 0.01) * smooth(0.35, 0.6, open);
                let down = smooth(0.82, 1.0, open);
                moved(Vec3::Y * mix(up, WALL, down))
            }
            (BoxType::Book, Part::Lid) => {
                // Down until its far edge is on what the box lies on.
                let hinge = Vec3::new(low.x, high.y - WALL, 0.0);
                let edge = Vec2::new(self.size.x, WALL);
                let slope = (hinge.y / edge.length()).min(1.0).asin() - edge.y.atan2(edge.x);
                about(hinge, Quat::from_rotation_z((PI + slope) * smooth(0.0, 1.0, open)))
            }
            _ => Pose::IDENTITY,
        }
    }

    /// It as it is drawn when it is `open` of the way, always with as many vertices.
    pub(super) fn shape(&self, open: f32, regions: &Regions) -> Shape {
        let mut shape = Shape::with_gloss(GLOSS);
        let (low, high) = self.hull();
        for slab in &self.slabs {
            let pose = self.stands().put(&self.part(slab.part, open));
            for (i, normal) in NORMALS.into_iter().enumerate() {
                let (u, v) = axes(i);
                // From the corner where u and v are least.
                let end = |axis: Vec3, a: Vec3, b: Vec3| {
                    let (a, b) = (a.dot(axis), b.dot(axis));
                    (a.min(b), a.max(b))
                };
                let ((u0, u1), (v0, v1)) = (end(u, slab.min, slab.max), end(v, slab.min, slab.max));
                let out = end(normal, slab.min, slab.max).1;
                let (hull_u, hull_v) = (end(u, low, high), end(v, low, high));
                let cells = |long: f32| ((long / CELL).ceil() as usize).max(1);
                let (wide, tall) = (cells(u1 - u0), cells(v1 - v0));
                let first = shape.positions.len();
                for (row, column) in (0..=tall).flat_map(|row| (0..=wide).map(move |column| (row, column))) {
                    let a = mix(u0, u1, column as f32 / wide as f32);
                    let b = mix(v0, v1, row as f32 / tall as f32);
                    let share = |at: f32, (from, to): (f32, f32)| (at - from) / (to - from);
                    let uv = Vec2::new(share(a, hull_u), share(b, hull_v));
                    let uv = regions.at(slab.prints[i], uv);
                    let at = u * a + v * b + normal * out;
                    shape.add(pose.at(at), pose.rotation * normal, pose.rotation * u, uv);
                }
                for (row, column) in (0..tall).flat_map(|row| (0..wide).map(move |column| (row, column))) {
                    let at = |row: usize, column: usize| (first + row * (wide + 1) + column) as u16;
                    let corners = [at(row, column), at(row + 1, column), at(row, column + 1), at(row + 1, column + 1)];
                    shape.indices.extend([0, 1, 2, 2, 1, 3].map(|corner: usize| corners[corner]));
                }
            }
        }
        shape
    }

    /// How far along a ray, in its own frame, it is when it is `open` of the way.
    pub(super) fn hit(&self, open: f32, ray: Ray) -> Option<f32> {
        let hits = self.slabs.iter().filter_map(|slab| {
            let pose = self.stands().put(&self.part(slab.part, open));
            hit_box(slab.min, slab.max, 0.0, ray.within(&pose))
        });
        hits.min_by(f32::total_cmp)
    }

    /// Where these are in it, and how thick all are of their own thickness to fit.
    pub(super) fn slots(&self, items: &[Item]) -> (Vec<Slot>, f32) {
        let is_simple = self.kind == BoxType::Simple;
        let (low, high) = self.space();
        let inner = (high - low).with_y(self.size.y - 2.0 * (2.0 * WALL + GAP));
        let middle = (low + high) / 2.0;
        let room = Vec2::new(inner.x, inner.z) - 2.0 * MARGIN;
        struct Lying {
            item: usize,
            turned: Bounds,
            size: Vec3,
            scale: f32,
            layer: usize,
            at: Vec2,
        }
        let mut all: Vec<_> = items.iter().enumerate().map(|(item, own)| {
            let corners = (0..8).map(|i| {
                let Bounds { min, max } = own.bounds;
                own.turn * Vec3::select(glam::BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0), max, min)
            });
            let (min, max) = corners.fold((Vec3::MAX, Vec3::MIN), |(a, b), at| (a.min(at), b.max(at)));
            let size = max - min;
            let scale = (room.x / size.x).min(room.y / size.z).min(inner.y / size.y).min(1.0);
            Lying { item, turned: Bounds { min, max }, size: size * scale, scale, layer: 0, at: Vec2::ZERO }
        }).collect();
        all.sort_by(|a, b| (b.size.x * b.size.z).total_cmp(&(a.size.x * a.size.z)));

        // In rows, the largest in the lowest layer.
        let (mut layer, mut at, mut row) = (0, Vec2::ZERO, 0.0_f32);
        for (i, own) in all.iter_mut().enumerate() {
            let size = Vec2::new(own.size.x, own.size.z);
            let fits = |at: Vec2| (at + size).cmple(room + 1e-5).all();
            let next = Vec2::new(0.0, at.y + row + MARGIN);
            if i > 0 && !fits(at) {
                if !is_simple && fits(next) {
                    at = next;
                } else {
                    (layer, at) = (layer + 1, Vec2::ZERO);
                }
                row = 0.0;
            }
            (own.layer, own.at) = (layer, at);
            at.x += size.x + MARGIN;
            row = row.max(size.y);
        }

        let in_layer = |layer: usize| all.iter().filter(move |own| own.layer == layer);
        let count = layer + 1;
        let high: Vec<_> = (0..count).map(|i| in_layer(i).map(|own| own.size.y).fold(0.0, f32::max)).collect();
        let squeeze = (inner.y / high.iter().sum::<f32>().max(1e-6)).min(1.0);
        let spread: Vec<_> = (0..count)
            .map(|i| in_layer(i).fold(Vec2::ZERO, |end, own| end.max(own.at + Vec2::new(own.size.x, own.size.z))))
            .collect();
        let floor = 2.0 * WALL;
        let mut slots: Vec<_> = all.iter().map(|own| {
            let corner = Vec2::new(middle.x, middle.z) + own.at - spread[own.layer] / 2.0;
            let bottom = inner.z / 2.0 - own.size.z;
            let min = Vec3::new(
                corner.x,
                floor + high[..own.layer].iter().sum::<f32>() * squeeze,
                if is_simple { bottom } else { corner.y },
            );
            let position = min - own.turned.min * own.scale;
            let pose = Pose { position, rotation: items[own.item].turn, scale: own.scale };
            // From the top of that to over the top of the box.
            let out = RISE * own.size.z + BEHIND * (count - 1 - own.layer) as f32;
            let rise = if is_simple { bottom + self.size.z / 2.0 + out } else { 0.0 };
            (own.item, Slot { pose, rise })
        }).collect();
        slots.sort_by_key(|(item, _)| *item);
        (slots.into_iter().map(|(_, slot)| slot).collect(), squeeze)
    }

    /// Where what has `slot` is when the box is `open` of the way.
    pub(super) fn held(&self, slot: &Slot, open: f32) -> Pose {
        let up = Vec3::Z * -slot.rise * smooth(0.5, 1.0, open);
        let own = Pose { position: slot.pose.position + up, ..slot.pose };
        self.stands().put(&self.part(Part::Tray, open)).put(&own)
    }
}

fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

#[cfg(test)]
#[path = "tests/game_box_tests.rs"]
mod tests;
