//! The setup picker's place: nothing but the computer or monitor it shows, and its buttons.

use super::*;

/// The box that they stand on, in metres.
pub(super) const BOX: Vec3 = Vec3::new(0.5, 1.0, 0.5);
/// Where the middle of its top is from the head, for a monitor or a computer in two parts, and the
/// buttons, behind the computer and over the monitor.
const TOP: Vec3 = Vec3::new(0.0, -0.38, -0.5);
const FAR_TOP: Vec3 = Vec3::new(0.0, -0.62, -0.9);
const BUTTONS: Vec3 = Vec3::new(0.0, -0.16, -0.8);
const FAR_BUTTONS: Vec3 = Vec3::new(0.0, -0.08, -0.8);
const BUTTONS_WIDTH: f32 = 0.34;
/// How much larger the box is under a computer in two parts.
const WIDE: f32 = 1.4;
/// How far the buttons lean to the eyes.
const BUTTONS_TILT: f32 = -0.2;
/// How long it takes to go around, in seconds.
const TURN_TIME: f32 = 16.0;

/// The part of the UI with the buttons, in pixels.
pub(super) const PIXELS: (u32, u32) =
    (UI_PIXELS.0, (crate::ui::SETUP_HEIGHT * UI_POINT) as u32);

pub(super) struct Void {
    /// Where the head was.
    pub(super) place: Pose,
    pub(super) shown: Setup,
    /// How far around it is, of 1.
    pub(super) turn: f32,
}

impl Void {
    pub(super) fn new(head: Pose, shown: Setup) -> Self {
        Self { place: head.upright(), shown, turn: 0.0 }
    }

    pub(super) fn advance(&mut self, seconds: f32) {
        self.turn = (self.turn + seconds / TURN_TIME).fract();
    }

    /// The one that was chosen, and what else it comes with.
    pub(super) fn objects(&self) -> Vec<&'static Object> {
        let (monitor, keyboard, role) = match self.shown {
            Setup::Monitor(monitor) => (monitor, Keyboard::C64, Role::Screen),
            Setup::Keyboard(keyboard) => (Monitor::Commodore, keyboard, Role::Keys),
        };
        let objects = objects::chosen_at(Location::Room, monitor, keyboard);
        let is_part = |object: &Object| {
            role == Role::Keys && object.top.is_some() && object.is_there(Location::Room, false, keyboard.id())
        };
        let mut own: Vec<_> =
            objects.into_iter().filter(|object| object.role == role || is_part(object)).collect();
        own.sort_by_key(|object| object.role != role);
        own
    }

    /// Where the box's top and the buttons are.
    fn places(&self) -> (Vec3, Vec3) {
        match self.shown {
            Setup::Keyboard(_) if !self.is_wide() => (TOP, BUTTONS),
            _ => (FAR_TOP, FAR_BUTTONS),
        }
    }

    fn is_wide(&self) -> bool {
        self.objects().len() > 1
    }

    /// Where the scene is for what it shows to be there, turned around its middle.
    pub(super) fn thing(&self) -> Pose {
        let objects = self.objects().into_iter();
        let around = objects.map(|object| {
            let (start, bounds) = (object.start(), object.bounds());
            // They start turned by nothing.
            Bounds { min: start.at(bounds.min), max: start.at(bounds.max) }
        });
        let bounds = around.reduce(|a, b| Bounds { min: a.min.min(b.min), max: a.max.max(b.max) });
        let bounds = bounds.expect("one of each");
        let foot = bounds.middle().with_y(bounds.min.y);
        let rotation = Quat::from_rotation_y(self.turn * std::f32::consts::TAU);
        self.place.put(&Pose { position: self.places().0 - rotation * foot, rotation, scale: 1.0 })
    }

    /// Where the middle of the box's top is.
    pub(super) fn stand(&self) -> Pose {
        self.place.put(&Pose {
            position: self.places().0,
            scale: if self.is_wide() { WIDE } else { 1.0 },
            ..Pose::IDENTITY
        })
    }

    pub(super) fn buttons(&self) -> Panel {
        let height = BUTTONS_WIDTH * PIXELS.1 as f32 / PIXELS.0 as f32;
        self.place.panel(&Panel {
            center: self.places().1,
            rotation: Quat::from_rotation_x(BUTTONS_TILT),
            size: Vec2::new(BUTTONS_WIDTH, height),
        })
    }
}
