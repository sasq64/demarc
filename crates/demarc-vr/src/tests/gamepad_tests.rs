use super::*;

const REST: Axes = Axes { stick: (0.0, 0.0), hat: (0.0, 0.0), triggers: (0.0, 0.0) };

#[test]
fn buttons_are_held_until_let_go() {
    let mut pad = Gamepad::default();
    assert!(pad.button(96, true) && pad.button(97, true));
    assert_eq!(pad.state(), 1 << RETRO_DEVICE_ID_JOYPAD_B | 1 << RETRO_DEVICE_ID_JOYPAD_A);
    assert!(pad.button(96, false));
    assert_eq!(pad.state(), 1 << RETRO_DEVICE_ID_JOYPAD_A);
    // Back, and the letter A.
    assert!(!pad.button(4, true) && !pad.button(29, true));
}

#[test]
fn stick_and_hat_give_directions() {
    let mut pad = Gamepad::default();
    pad.set_axes(&Axes { stick: (0.9, -0.9), ..REST });
    let up_right = 1 << RETRO_DEVICE_ID_JOYPAD_UP | 1 << RETRO_DEVICE_ID_JOYPAD_RIGHT;
    assert_eq!(pad.state(), up_right);
    pad.set_axes(&Axes { hat: (-1.0, 1.0), ..REST });
    let down_left = 1 << RETRO_DEVICE_ID_JOYPAD_DOWN | 1 << RETRO_DEVICE_ID_JOYPAD_LEFT;
    assert_eq!(pad.state(), down_left);
    pad.set_axes(&Axes { stick: (0.2, 0.2), ..REST });
    assert_eq!(pad.state(), 0);
}

#[test]
fn a_trigger_is_an_axis_or_a_button() {
    let mut pad = Gamepad::default();
    pad.set_axes(&Axes { triggers: (0.0, 1.0), ..REST });
    pad.button(104, true);
    assert_eq!(pad.state(), 1 << RETRO_DEVICE_ID_JOYPAD_L2 | 1 << RETRO_DEVICE_ID_JOYPAD_R2);
}
