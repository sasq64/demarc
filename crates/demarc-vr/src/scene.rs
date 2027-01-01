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

mod bake;
mod light;

pub(super) use bake::*;
pub(super) use light::*;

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

/// The middle of it is where the phone's model starts, which has it facing up.
pub(super) const PHONE_SCREEN: Vec2 = Vec2::new(0.071, 0.1538);
/// How far a button of the mouse turns when it is down.
pub(super) const MOUSE_PRESS: f32 = -1.6 * std::f32::consts::PI / 180.0;
/// How far the joystick's stick leans, how far down its buttons go, and how long both take.
pub(super) const STICK_TILT: f32 = 14.0 * std::f32::consts::PI / 180.0;
pub(super) const FIRE_PRESS: f32 = 0.0018;
pub(super) const STICK_TIME: f32 = 0.1;

impl Shapes {
    /// The drawn furniture that things are put down on, from the undersides of the tops: the desk and the nightstand.
    pub(super) fn tops(&self) -> impl Iterator<Item = Bounds> + use<> {
        let table = self.table();
        let desk = Bounds { min: table.min, max: table.max.with_y(DESK) };
        std::iter::once(desk).chain(self.nightstand).chain(self.tables.clone())
    }

    /// Which of them is nearest to `at`, seen from above.
    pub(super) fn nearest_top(&self, at: Vec3) -> usize {
        let away = |top: &Bounds| (at.clamp(top.min, top.max) - at).with_y(0.0).length_squared();
        let tops = self.tops().map(|top| away(&top)).enumerate();
        tops.min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |(i, _)| i)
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
#[path = "tests/scene_tests.rs"]
mod tests;
