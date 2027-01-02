//! What stands in the room and is not baked into it, as `models/objects.py` has it.

use std::sync::LazyLock;

use glam::{BVec3, Quat, Vec3};
use serde::Deserialize;

use super::panel::{Pose, Ray};
use super::scene::{Block, hit_box};
use super::shelf::BoxModel;
use super::stacking::{Layer, Loose, Seat};
use super::zone::Zone;
use crate::made::Kind;
use crate::note::Click;
use crate::settings::{Keyboard, Location, Monitor};

const FILE: &str = include_str!("../../../models/objects.json");
static ALL: LazyLock<Vec<Object>> =
    LazyLock::new(|| serde_json::from_str(FILE).expect("the embedded objects"));

/// What an object does besides being carried.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Role {
    /// Shows the emulator's picture.
    Screen,
    /// Shows the UI.
    Ui,
    Keys,
    Mouse,
    Joystick,
    Plain,
}

/// How it is carried.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Hold {
    Upright,
    /// It turns every way with the hand.
    Free,
    /// In the hand itself, and turns every way with it.
    Hand,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) struct Bounds {
    pub(super) min: Vec3,
    pub(super) max: Vec3,
}

impl Bounds {
    pub(super) fn middle(&self) -> Vec3 {
        (self.min + self.max) / 2.0
    }
}

#[derive(Debug, Deserialize)]
struct Start {
    at: Vec3,
    turn: Quat,
    scale: f32,
}

/// A node that is off as the model has it.
#[derive(Debug, Deserialize)]
pub(super) struct Switch {
    pub(super) node: String,
    /// How it is turned when on.
    pub(super) on: Quat,
}

#[derive(Debug, Deserialize)]
pub(super) struct Object {
    pub(super) id: String,
    /// The file it is in, and which of its nodes, if not all.
    pub(super) model: String,
    pub(super) node: Option<String>,
    /// One of those with the same is there, as the settings have it.
    pub(super) slot: Option<String>,
    pub(super) role: Role,
    pub(super) kind: Option<Kind>,
    /// What is on the label of a cartridge.
    pub(super) label: Option<String>,
    start: Start,
    /// Where the model is from there, and its size.
    pub(super) origin: Vec3,
    pub(super) scale: f32,
    /// What a ray hits.
    hits: Vec<Bounds>,
    /// For the shadows and bounces.
    pub(super) blocks: Vec<Block>,
    /// Where it is held.
    pub(super) pivot: Vec3,
    /// What it stands on, else its lowest corner.
    foot: Option<Vec3>,
    pub(super) grab: Hold,
    /// Let go, it falls onto the desk.
    pub(super) rests: bool,
    /// It is there in mixed reality too.
    pub(super) mixed: bool,
    /// And in the party's hall.
    party: bool,
    /// The keyboards it is there with, if not all.
    pub(super) computers: Option<Vec<String>>,
    /// Where it takes another.
    pub(super) zone: Option<Zone>,
    /// Where a monitor can stand on it.
    pub(super) top: Option<Bounds>,
    /// What a ray hits its power switch by.
    pub(super) power: Option<Bounds>,
    /// The part of it that moves with that.
    pub(super) switch: Option<Switch>,
    /// Of a waste bin, what is thrown in it: its mouth is the top.
    pub(super) bin: Option<Bounds>,
    /// Of a notice board, its cork.
    pub(super) notes: Option<Bounds>,
    /// Of a note, what a click on it does.
    #[serde(skip)]
    pub(super) click: Option<Click>,
    /// The one of `Shapes::drawers` that it starts in, where there are any.
    pub(super) drawer: Option<usize>,
}

/// What is in the room with these settings, always as many and in the same order.
#[cfg(test)]
pub(super) fn chosen(monitor: Monitor, keyboard: Keyboard) -> Vec<&'static Object> {
    chosen_at(Location::Room, monitor, keyboard)
}

/// The same at `location`, whose screen takes the monitor's place.
pub(super) fn chosen_at(
    location: Location,
    monitor: Monitor,
    keyboard: Keyboard,
) -> Vec<&'static Object> {
    let ids = [location.screen().unwrap_or(monitor.id()), keyboard.id()];
    let chosen = |o: &&Object| o.slot.is_none() || ids.contains(&o.id.as_str());
    ALL.iter().filter(chosen).collect()
}

impl Object {
    /// What the id of one that was made at runtime starts with.
    pub(super) const MADE: &str = "made";

    /// One that is carried every way, of all of its model, with one box.
    pub(super) fn made(id: String, kind: Kind, at: Vec3, turn: Quat, min: Vec3, max: Vec3) -> Self {
        Self {
            id,
            model: kind.model().to_owned(),
            node: None,
            slot: None,
            role: Role::Plain,
            kind: Some(kind),
            label: None,
            start: Start { at, turn, scale: 1.0 },
            origin: Vec3::ZERO,
            scale: 1.0,
            hits: vec![Bounds { min, max }],
            blocks: Vec::new(),
            pivot: Vec3::ZERO,
            foot: None,
            grab: Hold::Hand,
            rests: true,
            mixed: true,
            party: true,
            computers: None,
            zone: None,
            top: None,
            power: None,
            switch: None,
            bin: None,
            notes: None,
            click: None,
            drawer: None,
        }
    }

    /// A magazine holder, whose magazines can be pointed at over its low end, which is to the right.
    pub(super) fn holder(id: String) -> Self {
        let half = super::shelf::HOLDER.with_y(0.0) / 2.0;
        let high = super::shelf::HOLDER.y;
        let end = Bounds { min: Vec3::new(-half.x, 0.0, half.z - 0.022), max: half.with_y(high) };
        let low = Bounds { min: -half, max: half.with_y(0.126) };
        let at = Vec3::new(-0.3, super::scene::DESK, -0.5);
        Self {
            hits: vec![end, low],
            mixed: false,
            party: false,
            ..Self::made(id, Kind::Holder, at, Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2), -half, half)
        }
    }

    /// A box for floppies. See `BoxModel::hits` for what is hit.
    pub(super) fn disk_box(id: String, own: &BoxModel) -> Self {
        let at = Vec3::new(-0.3, super::scene::DESK, -0.5);
        let Bounds { min, max } = own.shut;
        Self {
            mixed: false,
            party: false,
            ..Self::made(id, own.kind, at, Quat::IDENTITY, min, max)
        }
    }

    /// A box of a game. See `GameBox::hit` for what is hit.
    pub(super) fn game_box(id: String, Bounds { min, max }: Bounds) -> Self {
        let at = Vec3::new(-0.3, super::scene::DESK, -0.5);
        Self {
            mixed: false,
            party: false,
            ..Self::made(id, Kind::GameBox, at, Quat::IDENTITY, min, max)
        }
    }

    /// A note on the notice board, at `pose`. It is not carried.
    pub(super) fn note(id: String, pose: Pose, click: Option<Click>) -> Self {
        Self {
            hits: Vec::new(),
            click,
            grab: Hold::Upright,
            rests: false,
            mixed: false,
            party: false,
            ..Self::made(id, Kind::Note, pose.position, pose.rotation, Vec3::ZERO, Vec3::ZERO)
        }
    }

    /// On the wall, for good.
    pub(super) fn hangs(&self) -> bool {
        self.notes.is_some() || self.kind == Some(Kind::Note)
    }

    pub(super) fn is_made(&self) -> bool {
        self.id.starts_with(Self::MADE)
    }

    pub(super) fn start(&self) -> Pose {
        Pose {
            position: self.start.at,
            rotation: self.start.turn.normalize(),
            scale: self.start.scale,
        }
    }

    /// How it is turned to the seat, a medium with the side up that `rotation` has.
    pub(super) fn to_seat(&self, rotation: Quat) -> Quat {
        let over = self.is_medium() && (rotation * Vec3::Y).y < 0.0;
        let over = Quat::from_rotation_z(if over { std::f32::consts::PI } else { 0.0 });
        self.start().rotation * over
    }

    /// Whether it is drawn and taken at `location`, with the keyboard `computer`.
    pub(super) fn is_there(&self, location: Location, mixed: bool, computer: &str) -> bool {
        if self.computers.as_ref().is_some_and(|own| !own.iter().any(|id| id == computer)) {
            return false;
        }
        if mixed {
            self.mixed
        } else {
            self.party || location.has_desk()
        }
    }

    /// What its place is kept as.
    pub(super) fn name(&self) -> &str {
        self.slot.as_ref().unwrap_or(&self.id)
    }

    /// How far along a ray it is, with `margin` around it.
    pub(super) fn hit(&self, margin: f32, ray: Ray) -> Option<f32> {
        let hits = self.hits.iter();
        hits.filter_map(|b| hit_box(b.min, b.max, margin, ray))
            .min_by(f32::total_cmp)
    }

    /// One box around all of it.
    pub(super) fn bounds(&self) -> Bounds {
        let hits = self.hits.iter().copied();
        let around = |a: Bounds, b: Bounds| Bounds { min: a.min.min(b.min), max: a.max.max(b.max) };
        hits.reduce(around).unwrap_or(Bounds { min: self.pivot, max: self.pivot })
    }

    /// Its eject button is the power switch when there is no disk to eject.
    pub(super) fn ejects_by_power(&self) -> bool {
        let lock = self.zone.as_ref().and_then(|zone| zone.lock.as_ref());
        lock.zip(self.power).is_some_and(|(lock, power)| (lock.hit.min, lock.hit.max) == (power.min, power.max))
    }

    /// A floppy or a tape.
    pub(super) fn is_medium(&self) -> bool {
        matches!(self.kind, Some(Kind::Cassette | Kind::Floppy525 | Kind::Floppy35))
    }

    /// A PDF.
    pub(super) fn is_document(&self) -> bool {
        self.kind == Some(Kind::Document)
    }

    pub(super) fn is_holder(&self) -> bool {
        self.kind == Some(Kind::Holder)
    }

    pub(super) fn is_game_box(&self) -> bool {
        self.kind == Some(Kind::GameBox)
    }

    pub(super) fn is_disk_box(&self) -> bool {
        self.box_model().is_some()
    }

    pub(super) fn box_model(&self) -> Option<&'static BoxModel> {
        super::shelf::disk_box(self.kind?)
    }

    pub(super) fn layer(&self) -> Option<Layer> {
        match self.role {
            Role::Mouse | Role::Joystick => return Some(Layer::Controller),
            Role::Screen => return self.rests.then_some(Layer::Monitor),
            _ if self.top.is_some() => return Some(Layer::Desktop),
            _ => {}
        }
        match self.kind? {
            Kind::Document => Some(Layer::Document),
            Kind::Floppy525 => Some(Layer::Floppy525),
            Kind::Floppy35 | Kind::Cassette => Some(Layer::Small),
            Kind::DiskBox35 | Kind::DiskBox525 => Some(Layer::Box),
            Kind::GameBox => {
                let size = self.bounds().max - self.bounds().min;
                Some(if size.y > size.x.min(size.z) { Layer::NarrowBox } else { Layer::Box })
            }
            Kind::Prop => Some(Layer::Prop),
            Kind::Cartridge | Kind::Holder | Kind::Note => None,
        }
    }

    /// Whether it lies on a stack with others.
    pub(super) fn is_stacked(&self) -> bool {
        self.layer().is_some_and(|layer| layer.seat() == Seat::Stacked)
    }

    /// How it is on others, if not in a stack.
    pub(super) fn loose(&self) -> Option<Loose> {
        match self.layer()?.seat() {
            Seat::Loose(own) => Some(own),
            Seat::Stacked => None,
        }
    }

    /// Whether `other` may be on it.
    pub(super) fn carries(&self, other: &Self) -> bool {
        self.layer().zip(other.layer()).is_some_and(|(own, other)| other.goes_on(own))
    }

    /// What others are on.
    pub(super) fn surface(&self) -> Bounds {
        self.top.unwrap_or_else(|| self.bounds())
    }

    /// What it stands on when it is turned by `rotation`.
    pub(super) fn foot(&self, rotation: Quat) -> Vec3 {
        let corners = self.hits.iter().flat_map(|b| {
            (0..8).map(|i| Vec3::select(BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0), b.max, b.min))
        });
        let height = |p: &Vec3| (rotation * *p).y;
        let lowest = || corners.min_by(|a, b| height(a).total_cmp(&height(b)));
        self.foot.or_else(lowest).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tests/objects_tests.rs"]
mod tests;
