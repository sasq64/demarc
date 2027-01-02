//! Where books, magazine holders and disk boxes stand in the bookcase, the boxes on the shelf over the desk
//! too, and what is in those.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Mat3, Quat, Vec3};

use super::objects::Bounds;
use super::panel::Pose;
use super::room::Shapes;
use crate::made::Kind;

/// How thick the bookcase's boards are.
const BOARD: f32 = 0.018;
/// From one thing to the next, and how far they stand in from the shelf's edge.
const GAP: f32 = 0.003;
const INSET: f32 = 0.012;
/// How high the space over the shelf on the wall is.
const WALL_ROOM: f32 = 0.3;
/// The shelves from the lowest up, the first to be filled first: those of holders, of boxes and of books.
pub(super) const HOLDERS: [usize; 5] = [3, 2, 1, 0, 4];
pub(super) const BOXES: [usize; 5] = [0, 1, 2, 3, 4];
pub(super) const BOOKS: [usize; 5] = [4, 3, 2, 1, 0];

/// How wide, high and deep a holder is.
pub(super) const HOLDER: Vec3 = Vec3::new(0.075, 0.31, 0.245);
/// How thick all that is in it is at most, and how much of that a stand-in for a magazine has.
pub(super) const ROOM: f32 = 0.0705;
pub(super) const STANDIN: f32 = 0.0054;
/// The first one's front, and the edges, as the holder has them, and its floor.
const FIRST: f32 = 0.0352;
const EDGES: f32 = -0.1185;
const FLOOR: f32 = 0.0023;

/// How far the lid of a disk box turns about its hinge.
const LID_TURN: f32 = -100.0 * PI / 180.0;
/// How far a floppy in one leans over.
const LEAN: f32 = 30.0 * PI / 180.0;

/// A model of a disk box, all as that has it.
pub(super) struct BoxModel {
    pub(super) kind: Kind,
    /// Its floppies, and how many it holds.
    pub(super) takes: Kind,
    pub(super) room: usize,
    /// How wide, high and deep it is, shut, and where that is.
    pub(super) size: Vec3,
    pub(super) shut: Bounds,
    /// The low front of its tray and the high back, and the open lid.
    tray: [Bounds; 2],
    lid: [Bounds; 1],
    /// Where the backmost floppy is, how it is turned, and from one to the next.
    slot: Vec3,
    turn: Quat,
    step: f32,
    /// The middle of a floppy's lower edge, which it leans about.
    edge: Vec3,
    /// The end of the line along the middle of its opening, how near that a floppy goes in, and how
    /// high over its place it is then.
    pub(super) opening: Vec3,
    pub(super) reach: f32,
    pub(super) lifted: f32,
    /// How many indices a stand-in has.
    pub(super) standin: u32,
}

pub(super) static BOX_35: BoxModel = BoxModel {
    kind: Kind::DiskBox35,
    takes: Kind::Floppy35,
    room: 40,
    size: Vec3::new(0.1124, 0.112, 0.204),
    shut: Bounds { min: Vec3::new(-0.0562, 0.0, -0.0985), max: Vec3::new(0.0562, 0.112, 0.103) },
    tray: [
        Bounds { min: Vec3::new(-0.0562, 0.0, 0.02), max: Vec3::new(0.0562, 0.034, 0.103) },
        Bounds { min: Vec3::new(-0.0562, 0.0, -0.0985), max: Vec3::new(0.0562, 0.062, 0.02) },
    ],
    lid: [Bounds { min: Vec3::new(-0.055, 0.03, -0.215), max: Vec3::new(0.055, 0.235, -0.1) }],
    slot: Vec3::new(0.0, 0.05055, -0.08443),
    turn: Quat::from_xyzw(0.0, 0.77715, 0.62932, 0.0),
    step: 0.004,
    edge: Vec3::new(0.0, 0.0017, -0.047),
    opening: Vec3::new(0.0, 0.11, 0.075),
    reach: 0.09,
    lifted: 0.06,
    standin: 30,
};

pub(super) static BOX_525: BoxModel = BoxModel {
    kind: Kind::DiskBox525,
    takes: Kind::Floppy525,
    room: 100,
    size: Vec3::new(0.159, 0.1432, 0.359),
    shut: Bounds { min: Vec3::new(-0.0795, 0.0, -0.1725), max: Vec3::new(0.0795, 0.1432, 0.1795) },
    tray: [
        Bounds { min: Vec3::new(-0.0795, 0.0, 0.0025), max: Vec3::new(0.0795, 0.05, 0.176) },
        Bounds { min: Vec3::new(-0.0795, 0.0, -0.1725), max: Vec3::new(0.0795, 0.104, 0.0025) },
    ],
    lid: [Bounds { min: Vec3::new(-0.078, 0.02, -0.305), max: Vec3::new(0.078, 0.385, -0.173) }],
    slot: Vec3::new(0.0, 0.070703, -0.151939),
    turn: Quat::from_xyzw(0.608761, 0.0, 0.0, 0.793353),
    step: 0.0028125,
    edge: Vec3::new(0.0, 0.0008, 0.066675),
    opening: Vec3::new(0.0, 0.145, 0.135),
    reach: 0.11,
    lifted: 0.08,
    standin: 36,
};

pub(super) fn disk_box(kind: Kind) -> Option<&'static BoxModel> {
    [&BOX_35, &BOX_525].into_iter().find(|own| own.kind == kind)
}

/// The bookcase, if there is one.
pub(super) fn bookcase(shapes: &Shapes) -> Option<Bounds> {
    shapes.rests.len().checked_sub(2)?;
    let block = shapes.blocks.last()?;
    Some(Bounds { min: block.min, max: block.max })
}

/// The free place furthest to the left, on the first shelf of `order` with one, for what is so deep, high and wide along the shelf: its front,
/// its underside and its left side. `taken` is what stands there.
pub(super) fn free(shapes: &Shapes, order: &[usize], size: Vec3, taken: &[Bounds]) -> Option<Vec3> {
    let case = bookcase(shapes)?;
    let is_inside = |b: &&Bounds| {
        let at = b.middle();
        at.cmpge(case.min).all() && at.cmple(case.max).all() && at.y < case.max.y - BOARD
    };
    let mut shelves: Vec<_> = shapes.rests.iter().filter(is_inside).collect();
    shelves.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
    let lights = shapes.lights.iter().filter_map(|light| light.hit);
    let taken: Vec<_> = taken.iter().copied().chain(lights).collect();
    order.iter().find_map(|&i| {
        let shelf = shelves.get(i)?;
        let floor = shelf.min.y;
        let above = shelves.get(i + 1).map_or(case.max.y, |next| next.min.y) - BOARD;
        if floor + size.y > above || size.x > shelf.max.x - shelf.min.x {
            return None;
        }
        // Seen from the room, left is +z.
        let on = |b: &&Bounds| {
            let at = b.middle();
            at.y > floor && at.y < above && at.x > case.min.x && at.x < case.max.x
        };
        let there: Vec<_> = taken.iter().filter(on).collect();
        let lefts = std::iter::once(shelf.max.z).chain(there.iter().map(|b| b.min.z)).map(|z| z - GAP);
        let fits = |left: &f32| {
            left - size.z >= shelf.min.z
                && left + GAP <= shelf.max.z + 1e-4
                && there.iter().all(|b| b.min.z >= *left || b.max.z <= left - size.z)
        };
        let left = lefts.filter(fits).max_by(f32::total_cmp)?;
        Some(Vec3::new(shelf.max.x - INSET, floor, left))
    })
}

/// The space over the shelf on the wall, which only boxes stand on.
pub(super) fn wall(shapes: &Shapes) -> Option<Bounds> {
    let top = shapes.box_shelf?;
    Some(Bounds { min: top.min - Vec3::Y * BOARD, max: top.max + Vec3::Y * WALL_ROOM })
}

/// The free place furthest to the left on that shelf for a box that is `own` around itself, its front to the room.
pub(super) fn on_wall(shapes: &Shapes, own: &Bounds, taken: &[Bounds]) -> Option<Pose> {
    let top = shapes.box_shelf?;
    let (size, room) = (own.max - own.min, wall(shapes)?);
    let on = |b: &&Bounds| {
        let at = b.middle();
        at.cmpge(room.min).all() && at.cmple(room.max).all()
    };
    let there: Vec<_> = taken.iter().filter(on).collect();
    let lefts = std::iter::once(top.min.x + INSET).chain(there.iter().map(|b| b.max.x + GAP));
    let fits = |left: &f32| {
        left + size.x <= top.max.x - INSET
            && there.iter().all(|b| b.max.x <= *left || b.min.x >= left + size.x)
    };
    let left = lefts.filter(fits).min_by(f32::total_cmp)?;
    let front = top.max.z - INSET;
    let position = Vec3::new(left - own.min.x, top.min.y - own.min.y, front - own.max.z);
    (front - size.z >= top.min.z).then_some(Pose { position, rotation: Quat::IDENTITY, scale: 1.0 })
}

/// Whether a place is on that shelf.
pub(super) fn is_on_wall(shapes: &Shapes, at: &Pose) -> bool {
    wall(shapes).is_some_and(|wall| at.position.cmpge(wall.min).all() && at.position.cmple(wall.max).all())
}

/// What is aimed at to put something at its place `at`: that shelf's space, or the bookcase.
pub(super) fn target(shapes: &Shapes, at: Option<&Pose>) -> Option<Bounds> {
    let wall = wall(shapes).filter(|_| at.is_some_and(|at| is_on_wall(shapes, at)));
    wall.or_else(|| bookcase(shapes))
}

/// A place on the shelves of the room `from`, in the bookcase of the room `to`.
pub(super) fn moved(from: &Shapes, to: &Shapes, at: &Pose) -> Pose {
    let by = bookcase(from).zip(bookcase(to)).map_or(Vec3::ZERO, |(from, to)| to.min - from.min);
    Pose { position: at.position + by, ..*at }
}

/// A holder or a box of that `size` at a place of `free`, its label to the room.
pub(super) fn holder(at: Vec3, size: Vec3) -> Pose {
    Pose {
        position: at - Vec3::new(size.z, 0.0, size.x) / 2.0,
        rotation: Quat::from_rotation_y(FRAC_PI_2),
        scale: 1.0,
    }
}

/// How big a book of that `size` is on a shelf, as `free` has it.
pub(super) fn standing(size: Vec3) -> Vec3 {
    Vec3::new(size.x, size.z, size.y)
}

/// A book of that `size`, which is as it lies, at a place of `free`: its spine to the room and its front to the right.
pub(super) fn book(at: Vec3, size: Vec3) -> Pose {
    Pose {
        position: at + Vec3::new(-size.x, size.z, 0.0) / 2.0,
        rotation: Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_X, Vec3::NEG_Z, Vec3::NEG_Y)),
        scale: 1.0,
    }
}

/// The box around what is at `pose`.
pub(super) fn around(pose: &Pose, own: &Bounds) -> Bounds {
    let (a, b) = (pose.rotation * own.min * pose.scale, pose.rotation * own.max * pose.scale);
    Bounds { min: pose.position + a.min(b), max: pose.position + a.max(b) }
}

/// Where magazines of these sizes are in their holder, the first at its right side, and how thick each is of
/// its own thickness for all to fit in `room`.
pub(super) fn stand(sizes: &[Vec3], room: f32) -> (Vec<Pose>, f32) {
    let thick: f32 = sizes.iter().map(|size| size.y).sum();
    let squeeze = (room / thick.max(1e-6)).min(1.0);
    let mut at = FIRST;
    let poses = sizes.iter().map(|size| {
        at -= size.y * squeeze;
        let position = Vec3::new(at, FLOOR + size.z / 2.0, EDGES + size.x / 2.0);
        let rotation = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y));
        Pose { position, rotation, scale: 1.0 }
    });
    (poses.collect(), squeeze)
}

/// How the lid of a box is turned when it is `open` of the way.
pub(super) fn lid(open: f32) -> Quat {
    Quat::from_rotation_x(LID_TURN * open * open * (3.0 - 2.0 * open))
}

impl BoxModel {
    /// Where the `n`th of `count` floppies is, the first at the front, `lean` of the way forward.
    pub(super) fn slot(&self, n: usize, count: usize, lean: f32) -> Pose {
        let back = count.saturating_sub(n + 1) as f32;
        let position = self.slot + Vec3::Z * self.step * back;
        let rest = Pose { position, rotation: self.turn.normalize(), scale: 1.0 };
        let edge = rest.at(self.edge);
        let turn = Quat::from_rotation_x(LEAN * lean);
        Pose { position: edge + turn * (rest.position - edge), rotation: turn * rest.rotation, scale: 1.0 }
    }

    /// What a ray hits of it when it is `open` of the way, and what of that is its lid.
    pub(super) fn hits(&self, open: f32) -> (&[Bounds], &[Bounds]) {
        if open == 0.0 {
            (&[], std::slice::from_ref(&self.shut))
        } else if open == 1.0 {
            (&self.tray, &self.lid)
        } else {
            (&self.tray, &[])
        }
    }
}

#[cfg(test)]
#[path = "tests/shelf_tests.rs"]
mod tests;
