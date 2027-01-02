//! Where what is let go over the desk comes to lie. Things are boxes, and all places are as the
//! scene has them.

use glam::{Quat, Vec2, Vec3};

use super::objects::Bounds;
use super::panel::Pose;

/// What still counts as beside each other.
const TOUCH: f32 = 0.001;
/// How far apart the spots are that are tried.
const STEP: f32 = 0.02;
/// How far away they are at most: from end to end of a table, and on one without an end.
const REACH: f32 = 2.0;
const ENDLESS_REACH: f32 = 1.0;

/// How far something may stick out over the edge of the desk or a desktop.
pub(super) const OVERHANG: f32 = 0.05;

const GRAVITY: f32 = 9.8;
const FALL_TIME: (f32, f32) = (0.1, 0.35);

/// `rotation` turned the shortest way to stand on its underside, or with `either_side` on the
/// one that is nearer.
pub(super) fn flat(rotation: Quat, either_side: bool) -> Quat {
    let up = rotation * Vec3::Y;
    let to = if either_side && up.y < 0.0 { Vec3::NEG_Y } else { Vec3::Y };
    (Quat::from_rotation_arc(up, to) * rotation).normalize()
}

/// What a box covers of the desk, as x and z.
#[derive(Clone, Copy, Debug)]
pub(super) struct Footprint {
    pub(super) center: Vec2,
    /// Its own x.
    along: Vec2,
    half: Vec2,
}

impl Footprint {
    pub(super) fn new(pose: &Pose, bounds: &Bounds) -> Self {
        let along = pose.rotation * Vec3::X;
        let half = (bounds.max - bounds.min) / 2.0 * pose.scale;
        Self {
            center: flatten(pose.at(bounds.middle())),
            along: flatten(along).normalize_or(Vec2::X),
            half: flatten(half),
        }
    }

    pub(super) fn at(&self, center: Vec2) -> Self {
        Self { center, ..*self }
    }

    /// With `more` on every side.
    pub(super) fn grown(&self, more: f32) -> Self {
        Self { half: self.half + more, ..*self }
    }

    /// The least it has to turn, around y, for its sides to be along those of `other`.
    pub(super) fn turn_to(&self, other: &Self) -> f32 {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
        let turn = other.along.angle_to(self.along);
        (turn + FRAC_PI_4).rem_euclid(FRAC_PI_2) - FRAC_PI_4
    }

    fn axes(&self) -> [Vec2; 2] {
        [self.along, self.along.perp()]
    }

    /// How far it goes from its middle along `axis`.
    fn extent(&self, axis: Vec2) -> f32 {
        let [x, z] = self.axes().map(|own| own.dot(axis).abs());
        x * self.half.x + z * self.half.y
    }

    pub(super) fn overlaps(&self, other: &Self) -> bool {
        let between = other.center - self.center;
        let mut axes = self.axes().into_iter().chain(other.axes());
        axes.all(|axis| between.dot(axis).abs() < self.extent(axis) + other.extent(axis) - TOUCH)
    }

    pub(super) fn contains(&self, point: Vec2) -> bool {
        let from = point - self.center;
        from.dot(self.along).abs() <= self.half.x && from.dot(self.along.perp()).abs() <= self.half.y
    }

    /// The nearest place for its middle with no more than `over` of it over the edges of `top`,
    /// or as little as must be.
    pub(super) fn onto(&self, top: &Self, over: f32) -> Vec2 {
        let from = self.center - top.center;
        let sides = top.axes().into_iter().zip(top.half.to_array());
        sides.fold(top.center, |at, (axis, half)| {
            let free = (half - self.extent(axis) + over).max(0.0);
            at + axis * from.dot(axis).clamp(-free, free)
        })
    }

    /// The nearest place for its middle with all of it on `top` and clear of `others`.
    pub(super) fn spot_on(&self, top: &Self, others: &[Self]) -> Option<Vec2> {
        let [x, z] = top.axes();
        let free = top.half - Vec2::new(self.extent(x), self.extent(z));
        if free.min_element() < 0.0 {
            return None;
        }
        let wanted = self.onto(top, 0.0);
        let steps = |free: f32| (free / STEP).ceil() as i32;
        let grid = (-steps(free.x)..=steps(free.x)).flat_map(|i| (-steps(free.y)..=steps(free.y)).map(move |j| (i, j)));
        let along = |step: i32, free: f32| (step as f32 * STEP).clamp(-free, free);
        let spots = grid.map(|(i, j)| top.center + x * along(i, free.x) + z * along(j, free.y));
        let is_free = |at: &Vec2| !others.iter().any(|other| self.at(*at).overlaps(other));
        let spots = std::iter::once(wanted).chain(spots).filter(is_free);
        spots.min_by(|a, b| a.distance(wanted).total_cmp(&b.distance(wanted)))
    }

    /// Whether all of it is on the `table`.
    fn is_inside(&self, table: &Bounds) -> bool {
        let reach = Vec2::new(self.extent(Vec2::X), self.extent(Vec2::Y)) - TOUCH;
        (self.center - reach).cmpge(flatten(table.min)).all()
            && (self.center + reach).cmple(flatten(table.max)).all()
    }

    /// Whether it is on the `table`, if that has an end, and clear of all `others`.
    pub(super) fn fits(&self, table: Option<&Bounds>, others: &[Self]) -> bool {
        table.is_none_or(|table| self.is_inside(table)) && !others.iter().any(|o| self.overlaps(o))
    }

    /// The nearest place for its middle where it `fits`.
    pub(super) fn free_spot(&self, table: Option<&Bounds>, others: &[Self]) -> Option<Vec2> {
        let mut wanted = self.center;
        if let Some(table) = table {
            let reach = Vec2::new(self.extent(Vec2::X), self.extent(Vec2::Y));
            let (min, max) = (flatten(table.min) + reach, flatten(table.max) - reach);
            if min.cmpgt(max + TOUCH).any() {
                return None;
            }
            wanted = wanted.min(max).max(min);
        }
        let reach = if table.is_some() { REACH } else { ENDLESS_REACH };
        let steps = (reach / STEP) as i32;
        let mut best = None;
        let mut nearest = i32::MAX;
        for (x, z) in std::iter::once((0, 0))
            .chain((-steps..=steps).flat_map(|z| (-steps..=steps).map(move |x| (x, z))))
        {
            let away = x * x + z * z;
            let center = wanted + Vec2::new(x as f32, z as f32) * STEP;
            if away < nearest && self.at(center).fits(table, others) {
                (best, nearest) = (Some(center), away);
            }
        }
        best
    }
}

/// x and z.
fn flatten(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// What is on its way to where it will lie.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fall {
    from: Pose,
    age: f32,
    time: f32,
}

impl Fall {
    pub(super) fn new(from: Pose, to: &Pose) -> Self {
        let time = (2.0 * from.position.distance(to.position) / GRAVITY).sqrt();
        Self { from, age: 0.0, time: time.clamp(FALL_TIME.0, FALL_TIME.1) }
    }

    /// Whether it goes on after `seconds` more.
    pub(super) fn advance(&mut self, seconds: f32) -> bool {
        self.age += seconds;
        self.age < self.time
    }

    pub(super) fn pose(&self, to: &Pose) -> Pose {
        let part = (self.age / self.time).min(1.0).powi(2);
        Pose {
            position: self.from.position.lerp(to.position, part),
            rotation: self.from.rotation.slerp(to.rotation, part),
            scale: self.from.scale + (to.scale - self.from.scale) * part,
        }
    }
}

#[cfg(test)]
#[path = "tests/drop_tests.rs"]
mod tests;
