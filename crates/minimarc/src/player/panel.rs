//! The flat panels of the VR room, in metres: y is up, the user looks along -z.

use glam::{Mat3, Quat, Vec2, Vec3};

/// How far from the head the monitor may have been left.
const LEFT_REACH: f32 = 5.0;

/// Where something is, how it is turned, and how many times its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    pub(super) position: Vec3,
    pub(super) rotation: Quat,
    pub(super) scale: f32,
}

impl Pose {
    pub(super) const IDENTITY: Self = Self {
        position: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: 1.0,
    };

    pub(super) fn at(&self, point: Vec3) -> Vec3 {
        self.position + self.rotation * point * self.scale
    }

    /// The point that `at` has at `point`.
    pub(super) fn find(&self, point: Vec3) -> Vec3 {
        self.rotation.inverse() * (point - self.position) / self.scale
    }

    /// Where this is, as `around` sees it.
    pub(super) fn within(&self, around: &Pose) -> Pose {
        Pose {
            position: around.find(self.position),
            rotation: around.rotation.inverse() * self.rotation,
            scale: self.scale / around.scale,
        }
    }

    /// Where something is that this has at `inner`.
    pub(super) fn put(&self, inner: &Pose) -> Pose {
        Pose {
            position: self.at(inner.position),
            rotation: self.rotation * inner.rotation,
            scale: self.scale * inner.scale,
        }
    }

    /// Whether the difference cannot be seen.
    pub(super) fn is_near(&self, other: &Pose) -> bool {
        self.position.abs_diff_eq(other.position, 1e-4)
            && self.rotation.dot(other.rotation).abs() > 1.0 - 1e-6
            && (self.scale - other.scale).abs() < 1e-4
    }

    pub(super) fn panel(&self, panel: &Panel) -> Panel {
        Panel {
            center: self.at(panel.center),
            rotation: self.rotation * panel.rotation,
            size: panel.size * self.scale,
        }
    }

    /// To keep in a file.
    pub(super) fn to_saved(self) -> [f32; 8] {
        let [x, y, z] = self.position.to_array();
        let [a, b, c, w] = self.rotation.to_array();
        [x, y, z, a, b, c, w, self.scale]
    }

    /// Back from `to_saved`, unless that is too far from `head`: another room,
    /// or the boundary was drawn anew.
    pub(super) fn from_saved(saved: &[f32], head: Vec3) -> Option<Self> {
        let (position, rotation, scale) = match *saved {
            // Older files have the yaw alone.
            [x, y, z, yaw, scale] => (Vec3::new(x, y, z), Quat::from_rotation_y(yaw), scale),
            [x, y, z, a, b, c, w, scale] => {
                let rotation = Quat::from_xyzw(a, b, c, w);
                if rotation.length_squared() < 1e-6 {
                    return None;
                }
                (Vec3::new(x, y, z), rotation.normalize(), scale)
            }
            _ => return None,
        };
        let (small, large) = Grab::SCALE;
        (saved.iter().all(|v| v.is_finite()) && position.distance(head) < LEFT_REACH).then(|| {
            Self {
                position,
                rotation,
                scale: scale.clamp(small, large),
            }
        })
    }

    /// The same without pitch and roll.
    pub(super) fn upright(self) -> Self {
        Self {
            rotation: upright(self.rotation),
            ..self
        }
    }
}

/// The part of `q` that turns around y.
fn upright(q: Quat) -> Quat {
    let twist = Quat::from_xyzw(0.0, q.y, 0.0, q.w);
    if twist.length_squared() < 1e-6 {
        Quat::IDENTITY
    } else {
        twist.normalize()
    }
}

/// Something in a hand.
#[derive(Clone, Copy, Debug)]
pub(super) struct Grab {
    /// The point held, in what is held.
    pivot: Vec3,
    /// And as the hand sees it.
    offset: Vec3,
    hand: Quat,
    rotation: Quat,
    scale: f32,
    /// It turns every way with the hand, else it stays upright.
    free: bool,
    /// How far apart the hands were when the second one took hold, and the
    /// scale then.
    stretch: Option<(f32, f32)>,
}

impl Grab {
    const REACH: (f32, f32) = (0.3, 8.0);
    const SCALE: (f32, f32) = (0.4, 4.0);
    /// Hands closer than this count as this far apart.
    const APART: f32 = 0.05;

    pub(super) fn new(hand: &Pose, held: &Pose, pivot: Vec3) -> Self {
        Self {
            pivot,
            offset: hand.rotation.inverse() * (held.at(pivot) - hand.position),
            hand: hand.rotation,
            rotation: held.rotation,
            scale: held.scale,
            free: false,
            stretch: None,
        }
    }

    /// `held` in the hand turned by `turn`, with its `pivot` at `offset` from the palm.
    pub(super) fn in_hand(held: &Pose, pivot: Vec3, offset: Vec3, turn: Quat) -> Self {
        Self {
            pivot,
            offset,
            hand: Quat::IDENTITY,
            rotation: turn,
            scale: held.scale,
            free: true,
            stretch: None,
        }
    }

    pub(super) fn free(self) -> Self {
        Self { free: true, ..self }
    }

    /// Resize it by how far `apart` the hands are, with both holding it.
    pub(super) fn stretch(&mut self, apart: Option<f32>) {
        self.stretch = apart.map(|apart| {
            let apart = apart.max(Self::APART);
            let (from, scale) = self.stretch.unwrap_or((apart, self.scale));
            let (small, large) = Self::SCALE;
            self.scale = (scale * apart / from).clamp(small, large);
            (from, scale)
        });
    }

    /// Turn it around, and have it `factor` times as far away.
    pub(super) fn adjust(&mut self, angle: f32, factor: f32) {
        self.rotation = Quat::from_rotation_y(angle) * self.rotation;
        let distance = self.offset.length();
        let (near, far) = Self::REACH;
        let to = (distance * factor).clamp(near.min(distance), far.max(distance));
        self.offset *= to / distance.max(1e-3);
    }

    /// Where what is held is now.
    pub(super) fn follow(&self, hand: &Pose) -> Pose {
        let turn = hand.rotation * self.hand.inverse();
        let turn = if self.free { turn } else { upright(turn) };
        let rotation = turn * self.rotation;
        Pose {
            position: hand.at(self.offset) - rotation * self.pivot * self.scale,
            rotation,
            scale: self.scale,
        }
    }
}

/// A bit less than a pixel of the display covers, in radians.
const PIXEL_ANGLE: f32 = 0.0006;
/// An eye may be this much closer than the middle of the head was.
const EYE_MARGIN: f32 = 0.06;

#[derive(Clone, Copy, Debug)]
pub(super) struct Panel {
    pub(super) center: Vec3,
    /// Turns +z to where the panel faces.
    pub(super) rotation: Quat,
    pub(super) size: Vec2,
}

impl Panel {
    /// Centred at `center` and facing the eyes, at the origin.
    #[cfg(test)]
    pub(super) fn facing_eyes(center: Vec3, size: Vec2) -> Self {
        let pitch = center.y.atan2(center.x.hypot(center.z));
        let yaw = (-center.x).atan2(-center.z);
        Self {
            center,
            rotation: Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch),
            size,
        }
    }

    /// Where a ray goes through the panel's plane from the front: how far
    /// along, and the point, (0, 0) at the top left and (1, 1) at the bottom
    /// right.
    pub(super) fn hit(&self, from: Vec3, dir: Vec3) -> Option<(f32, Vec2)> {
        let inverse = self.rotation.inverse();
        let (from, dir) = (inverse * (from - self.center), inverse * dir);
        if dir.z > -1e-3 || from.z <= 0.0 {
            return None;
        }
        let distance = -from.z / dir.z;
        let p = from + dir * distance;
        let uv = Vec2::new(p.x / self.size.x + 0.5, 0.5 - p.y / self.size.y);
        Some((distance, uv))
    }

    /// What `point` is over, as `hit` has it, and how far in front of that.
    pub(super) fn find(&self, point: Vec3) -> (Vec2, f32) {
        let p = self.rotation.inverse() * (point - self.center);
        let uv = Vec2::new(p.x / self.size.x + 0.5, 0.5 - p.y / self.size.y);
        (uv, p.z)
    }

    /// The point a hit's `uv` is at.
    pub(super) fn at(&self, uv: Vec2) -> Vec3 {
        let p = Vec2::new(uv.x - 0.5, 0.5 - uv.y) * self.size;
        self.center + self.rotation * p.extend(0.0)
    }

    /// How many times a picture `pixels` wide can be halved before `eye`
    /// misses any of it.
    pub(super) fn halvings(&self, eye: Vec3, pixels: u32) -> f32 {
        let at = (self.rotation.inverse() * (eye - self.center)).abs();
        let away = (at - (self.size * 0.5).extend(0.0)).max(Vec3::ZERO);
        let distance = (away.length() - EYE_MARGIN).max(0.01);
        (distance * PIXEL_ANGLE * pixels as f32 / self.size.x).log2()
    }
}

/// Whether all of `a` is in front of the plane `b` is in.
pub(super) fn in_front(a: &Panel, b: &Panel) -> bool {
    let normal = b.rotation * Vec3::Z;
    [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE]
        .into_iter()
        .all(|uv| (a.at(uv) - b.center).dot(normal) > 0.0)
}

pub(super) fn inside(uv: Vec2) -> bool {
    uv.cmpge(Vec2::ZERO).all() && uv.cmple(Vec2::ONE).all()
}

/// A strip `width` wide between two points, turned to `eye`.
pub(super) fn beam(from: Vec3, to: Vec3, width: f32, eye: Vec3) -> Option<Panel> {
    let along = (to - from).try_normalize()?;
    let center = (from + to) * 0.5;
    let normal = (eye - center).reject_from(along).try_normalize()?;
    let axes = Mat3::from_cols(along.cross(normal), along, normal);
    Some(Panel {
        center,
        rotation: Quat::from_mat3(&axes),
        size: Vec2::new(width, from.distance(to)),
    })
}

#[cfg(test)]
#[path = "../tests/panel_tests.rs"]
mod tests;
