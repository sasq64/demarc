//! The user's hands, as the headset has their shape and how they are bent.

use super::*;

pub(super) const JOINTS: usize = 26;
pub(super) type Joints = [Pose; JOINTS];

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(super) struct Vertex {
    pub(super) position: Vec3,
    pub(super) normal: Vec3,
    /// What it moves with, and how much with each.
    pub(super) joints: [usize; 4],
    pub(super) weights: [f32; 4],
}

pub(super) struct Mesh {
    /// Where the joints are for `vertices`.
    pub(super) rest: Joints,
    pub(super) vertices: Vec<Vertex>,
    pub(super) indices: Vec<u16>,
}

impl Mesh {
    /// Where each vertex is and faces, with the joints at `joints`.
    pub(super) fn bend(&self, joints: &Joints) -> Vec<[Vec3; 2]> {
        let bend = |vertex: &Vertex| {
            let (mut at, mut normal) = (Vec3::ZERO, Vec3::ZERO);
            for (joint, weight) in vertex.joints.into_iter().zip(vertex.weights) {
                let (Some(rest), Some(now)) = (self.rest.get(joint), joints.get(joint)) else {
                    continue;
                };
                at += weight * now.at(rest.find(vertex.position));
                normal += weight * (now.rotation * (rest.rotation.inverse() * vertex.normal));
            }
            [at, normal.normalize_or(Vec3::Y)]
        };
        self.vertices.iter().map(bend).collect()
    }
}

// Of `Joints`, as OpenXR has them: -z of each is along its bone, y out of the back of the hand.
pub(super) const PALM: usize = 0;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
const WRIST: usize = 1;
const THUMB: usize = 2;
/// Each finger has five from here, the thumb four.
const FINGERS: usize = 6;

/// From a fingertip's joint to its skin.
const SKIN: f32 = 0.0065;

/// How a hand holds what is in it. All places are for the right hand, as its palm and the ray have
/// it: x to the right, y up, -z ahead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grip {
    /// Flat between the thumb and the side of the index finger, by the near edge.
    Disk { size: Vec3 },
    /// By the lower end of its spine, with the thumb on the pages.
    Book { size: Vec3 },
    /// By its right end as it is seen, with the first cover to the eyes.
    Holder { size: Vec3 },
    /// By the right side of its base, with the thumb against that.
    Box { size: Vec3 },
    /// By the right side of its base, with the thumb on a button.
    Joystick { size: Vec3 },
    /// From above, with two fingers on its buttons. The places are as the mouse has them.
    Mouse,
    /// From above, with a finger on a button of the joystick, which has the places.
    Buttons,
    /// Around the shaft of the joystick's stick, with the thumb on its ball. The places are as the joystick has them.
    Stick,
}

/// The near edge of a disk's underside.
const DISK: Vec3 = Vec3::new(-0.02, 0.031, -0.045);
/// How far in the thumb is.
const PINCH: f32 = 0.022;
/// How far an open book is turned up to the eyes.
#[cfg(target_os = "android")]
const BOOK_TILT: f32 = 0.95;
#[cfg(not(target_os = "android"))]
const BOOK_TILT: f32 = 1.47;
/// How far a magazine holder leans back, and how high it is held.
const HOLDER_TILT: f32 = -0.25;
const HOLDER_HEIGHT: f32 = 0.1;
/// The middle of the joystick's underside, and its button from there.
const JOYSTICK: Vec3 = Vec3::new(-0.06, 0.02, -0.01);
const BUTTON: Vec3 = Vec3::new(0.0311, 0.041, -0.0324);

/// The palm on the mouse, and how far its front is up.
const ON_MOUSE: Vec3 = Vec3::new(0.007, 0.041, 0.074);
const ON_MOUSE_TILT: f32 = 0.2;
/// The skin of the fingertips there, from the index finger on, and of the thumb's.
const MOUSE_TIPS: [Vec3; 4] = [
    Vec3::new(-0.0125, 0.025, -0.037),
    Vec3::new(0.0125, 0.025, -0.037),
    Vec3::new(0.0348, 0.014, -0.018),
    Vec3::new(0.0348, 0.01, 0.008),
];
const MOUSE_THUMB: Vec3 = Vec3::new(-0.0348, 0.014, 0.014);

/// The same on the joystick's right side: the first finger is on the button.
const ON_JOYSTICK: Vec3 = Vec3::new(0.058, 0.062, 0.068);
const JOYSTICK_TIPS: [Vec3; 4] = [
    Vec3::new(0.0311, 0.041, -0.0289),
    Vec3::new(0.0545, 0.03, -0.028),
    Vec3::new(0.0545, 0.024, -0.008),
    Vec3::new(0.0545, 0.02, 0.012),
];
const JOYSTICK_THUMB: Vec3 = Vec3::new(0.024, 0.038, 0.026);

/// The palm behind the joystick's stick, two fingers around its shaft and the others in a fist, and the
/// skin of the thumb on top of its ball.
const ON_STICK: Vec3 = Vec3::new(0.0303, 0.0827, 0.0658);
const ON_STICK_WAY: [Vec3; 2] = [Vec3::new(-0.141, -0.243, -1.0), Vec3::new(1.0, -0.24, 0.0)];
const STICK_BENDS: [Bend; 4] = [
    (0.4, [0.15, 1.12, 0.95]),
    (0.25, [0.11, 1.56, 1.09]),
    (0.0, [1.35, 1.7, 1.19]),
    (0.0, [1.36, 1.7, 1.19]),
];
const STICK_THUMB: Vec3 = Vec3::new(0.0059, 0.114, 0.0062);

/// How a finger is spread to the right, and bent at each knuckle.
type Bend = (f32, [f32; 3]);

fn mirrored(pose: Pose) -> Pose {
    let (p, q) = (pose.position, pose.rotation);
    Pose {
        position: Vec3::new(-p.x, p.y, p.z),
        rotation: Quat::from_xyzw(q.x, -q.y, -q.z, q.w),
        ..pose
    }
}

/// Turns -z to `along`, and y to `back` as far as that goes.
fn look(along: Vec3, back: Vec3) -> Quat {
    let z = -along.normalize_or(Vec3::NEG_Z);
    let x = back.cross(z).normalize_or(Vec3::X);
    Quat::from_mat3(&glam::Mat3::from_cols(x, z.cross(x), z))
}

/// Bend the chain `at` so that it starts where it does and ends at `to`, with its lengths.
fn reach(at: &mut [Vec3; 4], to: Vec3) {
    let start = at[0];
    let lengths = [0, 1, 2].map(|i| at[i].distance(at[i + 1]));
    for _ in 0..12 {
        at[3] = to;
        for i in (0..3).rev() {
            at[i] = at[i + 1] + (at[i] - at[i + 1]).normalize_or(Vec3::Z) * lengths[i];
        }
        at[0] = start;
        for i in 0..3 {
            at[i + 1] = at[i] + (at[i + 1] - at[i]).normalize_or(Vec3::NEG_Z) * lengths[i];
        }
    }
}

/// How a `finger` of a right hand of `own` bones is bent for its tip to be at `to`, as the palm has
/// that, or as near as it gets.
fn curl(own: &Joints, finger: usize, to: Vec3) -> Bend {
    /// How much the last knuckle is bent for each radian of the middle one.
    const LAST: f32 = 0.6;
    let first = FINGERS + 5 * finger + 1;
    let lengths = [0, 1, 2].map(|i| own[first + i].position.distance(own[first + i + 1].position));
    // Ahead and down.
    let chain = |bend: f32| {
        let angles = [0.0, bend, bend * (1.0 + LAST)];
        let bones = lengths.into_iter().zip(angles);
        bones.map(|(length, angle)| Vec2::from_angle(angle) * length).sum::<Vec2>()
    };
    let to = to - own[first].position;
    let (mut least, mut most) = (0.0, 1.9);
    for _ in 0..20 {
        let bend = (least + most) / 2.0;
        if chain(bend).length() > to.length() { least = bend } else { most = bend }
    }
    let down = (-to.y).atan2(to.x.hypot(to.z));
    (to.x.atan2(-to.z), [down - chain(least).to_angle(), least, least * LAST])
}

/// A right hand of `own` bones with the palm at `palm`, and the tip of its thumb at `thumb`, if that
/// is to be somewhere, by way of `knuckle`.
fn bent(own: &Joints, palm: Pose, fingers: [Bend; 4], thumb: Option<(Vec3, Vec3)>) -> Joints {
    let mut joints = own.map(|joint| palm.put(&joint));
    for (finger, (spread, bends)) in fingers.into_iter().enumerate() {
        let first = FINGERS + 5 * finger + 1;
        let mut bend = 0.0;
        for i in 0..4 {
            let joint = first + i;
            if i > 0 {
                let from = own[joint - 1].find(own[joint].position);
                joints[joint].position = joints[joint - 1].at(from);
            }
            bend += bends.get(i).copied().unwrap_or(0.0);
            let turn = Quat::from_rotation_y(-spread) * Quat::from_rotation_x(-bend);
            joints[joint].rotation = palm.rotation * turn;
        }
    }
    if let Some((tip, knuckle)) = thumb {
        let mut at = [0, 1, 2, 3].map(|i| joints[THUMB + i].position);
        at[1] = at[1].lerp(knuckle, 0.5);
        at[2] = knuckle;
        let lengths = [0, 1, 2].map(|i| own[THUMB + i].position.distance(own[THUMB + i + 1].position));
        for i in 0..3 {
            at[i + 1] = at[i] + (at[i + 1] - at[i]).normalize_or(Vec3::NEG_Z) * lengths[i];
        }
        reach(&mut at, tip);
        for i in 0..4 {
            let bone = i.min(2);
            let rest = own[THUMB + i].rotation;
            let was = own[THUMB + bone + 1].position - own[THUMB + bone].position;
            let was = look(was, rest * Vec3::Y);
            let now = look(at[bone + 1] - at[bone], Vec3::Y);
            joints[THUMB + i] = Pose {
                position: at[i],
                rotation: (now * was.inverse() * rest).normalize(),
                scale: 1.0,
            };
        }
    }
    joints
}

/// The right hand of `shape`, or the left one mirrored, as its palm has it.
fn right(shape: &Joints, side: usize) -> Joints {
    let own = shape.map(|joint| joint.within(&shape[PALM]));
    if side == LEFT { own.map(mirrored) } else { own }
}

fn to_side(joints: Joints, side: usize) -> Joints {
    if side == LEFT { joints.map(mirrored) } else { joints }
}

/// Of `Actions::hands`.
const LEFT: usize = 1;

fn holder_turn() -> Quat {
    Quat::from_rotation_x(HOLDER_TILT)
}

impl Grip {
    pub(super) fn of(object: &Object, held: &Pose) -> Self {
        let bounds = object.bounds();
        let size = (bounds.max - bounds.min) * held.scale;
        match object.role {
            Role::Joystick => Self::Joystick { size },
            _ if object.is_document() => Self::Book { size },
            _ if object.is_holder() => Self::Holder { size },
            _ if object.is_disk_box() || object.is_game_box() => Self::Box { size },
            _ => Self::Disk { size },
        }
    }

    /// Where the middle of what is held is.
    pub(super) fn middle(self, side: usize) -> Vec3 {
        if let Self::Holder { size } = self {
            let out = if side == LEFT { Vec3::new(-1.0, 1.0, 1.0) } else { Vec3::ONE };
            let held = Vec3::new(size.z / 2.0, HOLDER_HEIGHT - size.y / 2.0, size.x / 2.0 - PINCH);
            return DISK * out - holder_turn() * (held * out);
        }
        let at = match self {
            Self::Disk { size } => DISK + Vec3::new(0.0, size.y, -size.z) / 2.0,
            Self::Book { size } => {
                DISK + Quat::from_rotation_x(BOOK_TILT) * Vec3::new(0.0, size.y, -size.z) / 2.0
            }
            Self::Joystick { size } | Self::Box { size } => JOYSTICK + Vec3::Y * size.y / 2.0,
            Self::Mouse | Self::Buttons | Self::Stick | Self::Holder { .. } => Vec3::ZERO,
        };
        if side == LEFT { at * Vec3::new(-1.0, 1.0, 1.0) } else { at }
    }

    /// `held` in the hand at that `side`.
    pub(super) fn grab(self, object: &Object, held: &Pose, side: usize) -> Grab {
        let turn = object.to_seat(held.rotation);
        let turn = match self {
            Self::Book { .. } => Quat::from_rotation_x(BOOK_TILT) * turn,
            Self::Holder { .. } => holder_turn() * turn,
            _ => turn,
        };
        Grab::in_hand(held, object.bounds().middle(), self.middle(side), turn)
    }

    /// The joints of a hand of that `shape` around it.
    pub(super) fn joints(self, shape: &Joints, side: usize) -> Joints {
        if let Self::Holder { size } = self {
            return Self::Disk { size: size.with_y(0.002) }.joints(shape, side);
        }
        let own = right(shape, side);
        let tilt = Quat::from_rotation_x(if matches!(self, Self::Book { .. }) { BOOK_TILT } else { 0.0 });
        let (palm, fingers, thumb) = match self {
            Self::Disk { size } | Self::Book { size } => (
                // The palm to the left, as around the controller.
                Quat::from_rotation_z(-1.45),
                [
                    (0.0, [0.55, 1.25, 0.6]),
                    (0.0, [0.8, 1.3, 0.7]),
                    (0.0, [0.95, 1.3, 0.7]),
                    (0.0, [1.05, 1.25, 0.7]),
                ],
                (
                    DISK + tilt * Vec3::new(0.0, size.y + SKIN, -PINCH),
                    DISK + tilt * Vec3::new(0.012, size.y + SKIN + 0.012, 0.015),
                ),
            ),
            Self::Joystick { .. } | Self::Holder { .. } | Self::Box { .. } => (
                // The palm up, under the edge, and the fingers to the left.
                look(Vec3::new(-0.85, -0.05, -0.5), Vec3::new(0.25, -1.0, 0.0)),
                [
                    (-0.1, [0.05, 0.2, 0.15]),
                    (0.0, [0.05, 0.2, 0.15]),
                    (0.08, [0.05, 0.2, 0.15]),
                    (0.18, [0.05, 0.2, 0.15]),
                ],
                if let Self::Box { size } = self {
                    let side = JOYSTICK + Vec3::new(size.x / 2.0 + SKIN, 0.02, -0.03);
                    (side, side + Vec3::new(0.012, 0.0, 0.03))
                } else {
                    (
                        JOYSTICK + BUTTON + Vec3::Y * SKIN,
                        JOYSTICK + BUTTON + Vec3::new(0.04, 0.02, -0.005),
                    )
                },
            ),
            Self::Mouse => {
                let turn = Quat::from_rotation_x(ON_MOUSE_TILT);
                let palm = Pose { position: ON_MOUSE, rotation: turn, scale: 1.0 };
                // The first two lie on top, the others against the side.
                let out = [Vec3::Y, Vec3::Y, Vec3::X, Vec3::X];
                let fingers = std::array::from_fn(|i| {
                    curl(&own, i, palm.find(MOUSE_TIPS[i] + out[i] * SKIN))
                });
                let thumb = MOUSE_THUMB - Vec3::X * SKIN;
                let knuckle = thumb + Vec3::new(-0.008, 0.006, 0.03);
                return to_side(bent(&own, palm, fingers, Some((thumb, knuckle))), side);
            }
            Self::Buttons => {
                let turn = Quat::from_rotation_x(ON_MOUSE_TILT);
                let palm = Pose { position: ON_JOYSTICK, rotation: turn, scale: 1.0 };
                let out = [Vec3::Y, Vec3::X, Vec3::X, Vec3::X];
                let fingers = std::array::from_fn(|i| {
                    curl(&own, i, palm.find(JOYSTICK_TIPS[i] + out[i] * SKIN))
                });
                let thumb = JOYSTICK_THUMB + Vec3::Y * SKIN;
                let knuckle = thumb + Vec3::new(0.004, 0.012, 0.03);
                return to_side(bent(&own, palm, fingers, Some((thumb, knuckle))), side);
            }
            Self::Stick => {
                let turn = look(ON_STICK_WAY[0], ON_STICK_WAY[1]);
                let palm = Pose { position: ON_STICK, rotation: turn, scale: 1.0 };
                let thumb = STICK_THUMB + Vec3::new(0.33, 0.87, 0.35) * SKIN;
                let knuckle = thumb + Vec3::new(0.012, 0.01, 0.025);
                return to_side(bent(&own, palm, STICK_BENDS, Some((thumb, knuckle))), side);
            }
        };
        let palm = Pose { rotation: palm, ..Pose::IDENTITY };
        to_side(bent(&own, palm, fingers, Some(thumb)), side)
    }
}

/// A hand of that `shape` around a controller, when nothing tells how it is bent.
pub(super) fn idle(shape: &Joints, side: usize, trigger: bool, grip: bool) -> Joints {
    let bend = |closed| if closed { [1.1, 1.4, 0.8] } else { [0.35, 0.5, 0.3] };
    let palm = Pose { rotation: Quat::from_rotation_z(-1.45), ..Pose::IDENTITY };
    let fingers = [trigger, grip, grip, grip].map(|closed| (0.0, bend(closed)));
    to_side(bent(&right(shape, side), palm, fingers, None), side)
}

/// `part` of the way from `a` to `b`.
pub(super) fn between(a: &Joints, b: &Joints, part: f32) -> Joints {
    std::array::from_fn(|i| Pose {
        position: a[i].position.lerp(b[i].position, part),
        rotation: a[i].rotation.slerp(b[i].rotation, part),
        scale: 1.0,
    })
}

impl Mesh {
    /// A plain one, for want of the headset's: a round bar for each bone.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) fn plain(side: usize) -> Self {
        let mut rest = [Pose::IDENTITY; JOINTS];
        rest[WRIST].position = Vec3::new(0.002, 0.0, 0.05);
        let thumb = [
            Vec3::new(-0.018, -0.012, 0.034),
            Vec3::new(-0.042, -0.022, 0.002),
            Vec3::new(-0.056, -0.028, -0.026),
            Vec3::new(-0.064, -0.031, -0.05),
        ];
        for i in 0..4 {
            let along = thumb[(i + 1).min(3)] - thumb[(i + 1).min(3) - 1];
            rest[THUMB + i] = Pose {
                position: thumb[i],
                rotation: look(along, Vec3::new(-0.6, 0.8, 0.0)),
                scale: 1.0,
            };
        }
        let fingers = [
            (-0.014, Vec3::new(-0.026, 0.0, -0.04), [0.04, 0.025, 0.021]),
            (-0.003, Vec3::new(-0.004, 0.002, -0.043), [0.045, 0.028, 0.022]),
            (0.008, Vec3::new(0.016, 0.0, -0.038), [0.041, 0.027, 0.022]),
            (0.018, Vec3::new(0.034, -0.004, -0.03), [0.032, 0.02, 0.02]),
        ];
        for (finger, (from, knuckle, lengths)) in fingers.into_iter().enumerate() {
            let first = FINGERS + 5 * finger;
            rest[first].position = Vec3::new(from, 0.0, 0.035);
            rest[first].rotation = look(knuckle - rest[first].position, Vec3::Y);
            rest[first + 1].position = knuckle;
            for (i, length) in lengths.into_iter().enumerate() {
                rest[first + i + 2].position = rest[first + i + 1].position + Vec3::NEG_Z * length;
            }
        }

        let mut mesh = Self { rest, vertices: Vec::new(), indices: Vec::new() };
        let bones = (0..3).map(|i| (THUMB + i, [0.014, 0.011, 0.009, 0.007][i..i + 2].to_vec()));
        let bones = bones.chain((0..4).flat_map(|finger| {
            let radii = [0.012, 0.0095, 0.0085, 0.0075, 0.0065];
            (0..4).map(move |i| (FINGERS + 5 * finger + i, radii[i..i + 2].to_vec()))
        }));
        for (joint, radii) in bones.collect::<Vec<_>>() {
            mesh.add_bar(joint, radii[0], radii[1]);
        }
        if side == LEFT {
            mesh.rest = mesh.rest.map(mirrored);
            for vertex in &mut mesh.vertices {
                vertex.position.x *= -1.0;
                vertex.normal.x *= -1.0;
            }
        }
        mesh
    }

    /// From `joint` to the next one.
    fn add_bar(&mut self, joint: usize, from: f32, to: f32) {
        use std::f32::consts::{FRAC_PI_2, TAU};
        const AROUND: usize = 14;
        const CAP: usize = 4;
        let (a, b) = (self.rest[joint].position, self.rest[joint + 1].position);
        let turn = look(b - a, Vec3::Y);
        let first = self.vertices.len();
        let rings = 2 * (CAP + 1);
        for ring in 0..rings {
            let end = ring > CAP;
            let slant = (ring - end as usize) as f32 / (2 * CAP) as f32 * 2.0 * FRAC_PI_2 - FRAC_PI_2;
            let (center, radius) = if end { (b, to) } else { (a, from) };
            for i in 0..AROUND {
                let angle = i as f32 / AROUND as f32 * TAU;
                let out = Vec3::new(angle.cos(), angle.sin(), 0.0) * slant.cos();
                let normal = turn * (out + Vec3::NEG_Z * slant.sin());
                self.vertices.push(Vertex {
                    position: center + normal * radius,
                    normal,
                    joints: [joint, 0, 0, 0],
                    weights: [1.0, 0.0, 0.0, 0.0],
                });
            }
        }
        for ring in 0..rings - 1 {
            for i in 0..AROUND {
                let at = |ring: usize, i: usize| (first + ring * AROUND + i % AROUND) as u16;
                let corners = [at(ring, i), at(ring, i + 1), at(ring + 1, i), at(ring + 1, i + 1)];
                self.indices.extend([0, 1, 2, 2, 1, 3].map(|corner: usize| corners[corner]));
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/hands_tests.rs"]
mod tests;
