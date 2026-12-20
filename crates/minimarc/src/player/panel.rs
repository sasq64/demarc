//! The flat panels of the VR room, in metres: y is up, the user looks along -z.

use glam::{Mat3, Quat, Vec2, Vec3};

#[derive(Clone, Copy, Debug)]
pub(super) struct Panel {
    pub(super) center: Vec3,
    /// Turns +z to where the panel faces.
    pub(super) rotation: Quat,
    pub(super) size: Vec2,
}

impl Panel {
    /// Centred at `center` and facing the eyes, at the origin.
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

    /// The point a hit's `uv` is at.
    pub(super) fn at(&self, uv: Vec2) -> Vec3 {
        let p = Vec2::new(uv.x - 0.5, 0.5 - uv.y) * self.size;
        self.center + self.rotation * p.extend(0.0)
    }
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
