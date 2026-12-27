//! The platform picker's place: nothing but the computer it shows, and its buttons.

use super::*;

/// The box that the computers stand on, in metres.
pub(super) const BOX: Vec3 = Vec3::new(0.5, 1.0, 0.5);
/// Where the middle of its top is from the head, and the buttons, behind the computer.
const TOP: Vec3 = Vec3::new(0.0, -0.38, -0.5);
const BUTTONS: Vec3 = Vec3::new(0.0, -0.16, -0.8);
const BUTTONS_WIDTH: f32 = 0.34;
/// How far the buttons lean to the eyes.
const BUTTONS_TILT: f32 = -0.2;
/// How long it takes to go around, in seconds.
const TURN_TIME: f32 = 16.0;

/// The part of the UI with the buttons, in pixels.
pub(super) const PIXELS: (u32, u32) =
    (UI_PIXELS.0, (crate::ui::PLATFORM_HEIGHT * UI_POINT) as u32);

pub(super) struct Void {
    /// Where the head was.
    pub(super) place: Pose,
    pub(super) shown: Keyboard,
    /// How far around it is, of 1.
    pub(super) turn: f32,
}

impl Void {
    pub(super) fn new(head: Pose, shown: Keyboard) -> Self {
        Self { place: head.upright(), shown, turn: 0.0 }
    }

    pub(super) fn advance(&mut self, seconds: f32) {
        self.turn = (self.turn + seconds / TURN_TIME).fract();
    }

    pub(super) fn object(&self) -> &'static Object {
        let objects = objects::chosen_at(Location::Room, Monitor::Commodore, self.shown);
        objects.into_iter().find(|object| object.role == Role::Keys).expect("one of each")
    }

    /// Where the computer is, turned around its middle.
    pub(super) fn computer(&self) -> Pose {
        let bounds = self.object().bounds();
        let foot = bounds.middle().with_y(bounds.min.y);
        let rotation = Quat::from_rotation_y(self.turn * std::f32::consts::TAU);
        self.place.put(&Pose { position: TOP - rotation * foot, rotation, scale: 1.0 })
    }

    /// Where the middle of the box's top is.
    pub(super) fn stand(&self) -> Pose {
        self.place.put(&Pose { position: TOP, ..Pose::IDENTITY })
    }

    pub(super) fn buttons(&self) -> Panel {
        let height = BUTTONS_WIDTH * PIXELS.1 as f32 / PIXELS.0 as f32;
        self.place.panel(&Panel {
            center: BUTTONS,
            rotation: Quat::from_rotation_x(BUTTONS_TILT),
            size: Vec2::new(BUTTONS_WIDTH, height),
        })
    }
}
