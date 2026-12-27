//! The platform picker's place: nothing but the computer it shows, and its buttons.

use super::*;

/// How large the computers are in it, all as wide, in metres.
const WIDTH: f32 = 0.5;
/// Where the middle of one is from the head, and the buttons.
const CENTER: Vec3 = Vec3::new(0.0, -0.04, -0.75);
const BUTTONS: Vec3 = Vec3::new(0.0, -0.37, -0.66);
const BUTTONS_WIDTH: f32 = 0.34;
/// How far the computer leans to the eyes, and the buttons.
const TILT: f32 = 0.8;
const BUTTONS_TILT: f32 = -0.45;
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
        let scale = WIDTH / (bounds.max.x - bounds.min.x);
        let turn = Quat::from_rotation_y(self.turn * std::f32::consts::TAU);
        let rotation = Quat::from_rotation_x(TILT) * turn;
        self.place.put(&Pose {
            position: CENTER - rotation * bounds.middle() * scale,
            rotation,
            scale,
        })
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
