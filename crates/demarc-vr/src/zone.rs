//! Where an object takes another: carried close, that snaps to the zone, and one with a lock
//! slides in when it is let go there.

use std::f32::consts::PI;

use glam::{Quat, Vec3};
use serde::Deserialize;

use super::objects::Bounds;
use super::panel::Pose;
use super::things::ThingId;

/// How long a thing takes to slide in, and the latch to turn.
const SLIDE_TIME: f32 = 0.4;
const LATCH_TIME: f32 = 0.25;

/// All places are in the object's own frame.
#[derive(Debug, Deserialize)]
pub(super) struct Zone {
    /// The model of what it takes.
    pub(super) takes: String,
    at: Vec3,
    turn: Quat,
    /// How near that has to be.
    pub(super) reach: f32,
    /// How thick what it takes is, when that goes in either way up.
    #[serde(default)]
    flip: Option<f32>,
    pub(super) lock: Option<Lock>,
    /// Which of the emulated machine's drives it is. Only the first starts what is put in it.
    #[serde(default)]
    pub(super) unit: u32,
}

#[derive(Debug, Deserialize)]
pub(super) struct Lock {
    /// Where what is taken slides to.
    at: Vec3,
    /// The node that is its latch, if any, how that is turned when open and when shut, and what a ray hits it by.
    pub(super) node: Option<String>,
    #[serde(default)]
    open: Quat,
    shut: Quat,
    pub(super) hit: Bounds,
    /// What the latch turns about, when what is taken turns with it.
    #[serde(default)]
    hinge: Option<Vec3>,
}

impl Lock {
    /// How the latch is turned, `shut` of the way.
    pub(super) fn turn(&self, shut: f32) -> Quat {
        self.open.normalize().slerp(self.shut.normalize(), shut)
    }
}

impl Zone {
    /// Where what it takes is with its owner at `owner`, `slide` of the way in, `flipped` when
    /// its back is up.
    pub(super) fn pose(&self, owner: &Pose, slide: f32, flipped: bool) -> Pose {
        self.shut_pose(owner, slide, 0.0, flipped)
    }

    /// The same for what is in `slot`.
    pub(super) fn held(&self, owner: &Pose, slot: &Slot) -> Pose {
        self.shut_pose(owner, slot.slide, slot.shut, slot.flipped)
    }

    fn shut_pose(&self, owner: &Pose, slide: f32, shut: f32, flipped: bool) -> Pose {
        let to = self.lock.as_ref().map_or(self.at, |lock| lock.at);
        let turn = self.turn.normalize();
        let (lift, turn) = match self.flip.filter(|_| flipped) {
            Some(thick) => (turn * Vec3::Y * thick, turn * Quat::from_rotation_z(PI)),
            None => (Vec3::ZERO, turn),
        };
        let at = self.at.lerp(to, slide) + lift;
        let carried = self.lock.as_ref().and_then(|lock| Some((lock, lock.hinge?)));
        let (at, turn) = carried.map_or((at, turn), |(lock, hinge)| {
            let with = lock.turn(shut) * lock.open.normalize().inverse();
            (hinge + with * (at - hinge), with * turn)
        });
        Pose {
            position: owner.at(at),
            rotation: owner.rotation * turn,
            scale: owner.scale,
        }
    }

    /// Whether what is held turned by `held` has its back nearer to up, as the zone has that.
    pub(super) fn flipped(&self, owner: &Pose, held: Quat) -> bool {
        let up = owner.rotation * self.turn.normalize() * Vec3::Y;
        self.flip.is_some() && (held * Vec3::Y).dot(up) < 0.0
    }
}

/// What a zone with a lock has in it.
#[derive(Debug, Default)]
pub(super) struct Slot {
    /// Which of the room's things.
    holds: Option<ThingId>,
    /// How far in that is, and how far shut the latch, each of 1.
    pub(super) slide: f32,
    pub(super) shut: f32,
    /// What it holds has its back up.
    pub(super) flipped: bool,
    want_shut: bool,
}

impl Slot {
    /// Something can be put in.
    pub(super) fn is_open(&self) -> bool {
        self.holds.is_none() && self.shut == 0.0 && !self.want_shut
    }

    pub(super) fn holds(&self) -> Option<ThingId> {
        self.holds
    }

    pub(super) fn take(&mut self, thing: ThingId, flipped: bool) {
        *self = Self {
            holds: Some(thing),
            flipped,
            want_shut: true,
            ..Self::default()
        };
    }

    /// What it is shut on.
    pub(super) fn locked(&self) -> Option<ThingId> {
        self.holds.filter(|_| self.shut == 1.0)
    }

    /// The latch lets go of something when it is opened.
    pub(super) fn ejects(&self) -> bool {
        self.holds.is_some() && self.want_shut
    }

    /// Open the latch, or shut it.
    pub(super) fn toggle(&mut self) {
        self.want_shut ^= true;
    }

    /// Move on by `seconds`. What it lets go of, once that is all the way out.
    pub(super) fn advance(&mut self, seconds: f32) -> Option<ThingId> {
        let (slide, turn) = (seconds / SLIDE_TIME, seconds / LATCH_TIME);
        if self.want_shut {
            if self.holds.is_some() && self.slide < 1.0 {
                self.slide = (self.slide + slide).min(1.0);
            } else {
                self.shut = (self.shut + turn).min(1.0);
            }
        } else if self.shut > 0.0 {
            self.shut = (self.shut - turn).max(0.0);
        } else if self.holds.is_some() {
            self.slide = (self.slide - slide).max(0.0);
            if self.slide == 0.0 {
                return self.holds.take();
            }
        }
        None
    }
}

#[cfg(test)]
#[path = "tests/zone_tests.rs"]
mod tests;
