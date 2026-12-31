//! A gamepad, by Android's keycodes and axes, as libretro's RetroPad.

use retro_core::libretro::*;

/// How far a stick or a trigger is pushed to count.
const PUSH: f32 = 0.5;

/// Bits are `RETRO_DEVICE_ID_JOYPAD_*`.
#[derive(Default)]
pub(in crate::player) struct Gamepad {
    buttons: u16,
    axes: u16,
}

pub(super) struct Axes {
    /// Right and down.
    pub(super) stick: (f32, f32),
    pub(super) hat: (f32, f32),
    /// Left and right.
    pub(super) triggers: (f32, f32),
}

impl Gamepad {
    /// Whether `keycode` is one of the buttons, which have their RetroPad places, not letters.
    pub(super) fn button(&mut self, keycode: u32, down: bool) -> bool {
        let id = match keycode {
            96 => RETRO_DEVICE_ID_JOYPAD_B,
            97 => RETRO_DEVICE_ID_JOYPAD_A,
            99 => RETRO_DEVICE_ID_JOYPAD_Y,
            100 => RETRO_DEVICE_ID_JOYPAD_X,
            102 => RETRO_DEVICE_ID_JOYPAD_L,
            103 => RETRO_DEVICE_ID_JOYPAD_R,
            104 => RETRO_DEVICE_ID_JOYPAD_L2,
            105 => RETRO_DEVICE_ID_JOYPAD_R2,
            106 => RETRO_DEVICE_ID_JOYPAD_L3,
            107 => RETRO_DEVICE_ID_JOYPAD_R3,
            108 => RETRO_DEVICE_ID_JOYPAD_START,
            109 => RETRO_DEVICE_ID_JOYPAD_SELECT,
            _ => return false,
        };
        if down {
            self.buttons |= 1 << id;
        } else {
            self.buttons &= !(1 << id);
        }
        true
    }

    pub(super) fn set_axes(&mut self, axes: &Axes) {
        let Axes { stick, hat, triggers } = axes;
        let either = |a: f32, b: f32| a > PUSH || b > PUSH;
        self.axes = [
            (RETRO_DEVICE_ID_JOYPAD_UP, either(-stick.1, -hat.1)),
            (RETRO_DEVICE_ID_JOYPAD_DOWN, either(stick.1, hat.1)),
            (RETRO_DEVICE_ID_JOYPAD_LEFT, either(-stick.0, -hat.0)),
            (RETRO_DEVICE_ID_JOYPAD_RIGHT, either(stick.0, hat.0)),
            (RETRO_DEVICE_ID_JOYPAD_L2, triggers.0 > PUSH),
            (RETRO_DEVICE_ID_JOYPAD_R2, triggers.1 > PUSH),
        ]
        .into_iter()
        .fold(0, |bits, (id, on)| bits | (on as u16) << id);
    }

    pub(super) fn state(&self) -> u16 {
        self.buttons | self.axes
    }
}

#[cfg(test)]
#[path = "../../tests/gamepad_tests.rs"]
mod tests;
