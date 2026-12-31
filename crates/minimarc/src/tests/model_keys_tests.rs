use super::*;

#[test]
fn a_c64_key_moves_for_what_presses_it() {
    use libretro::*;
    assert_eq!(c64_key("Q"), Some(RETROK_q));
    assert_eq!(c64_key("0"), Some(RETROK_0));
    assert_eq!(c64_key("RESTORE"), Some(RETROK_PAGEUP));
    assert_eq!(c64_key("Body"), None);
    // Typing goes to the key with that legend.
    for (c, name) in [
        ('+', "PLUS"),
        ('-', "MINUS"),
        (':', "COLON"),
        ('=', "EQUALS"),
    ] {
        let (key, shift) = release_io::c64::char_key(c).unwrap();
        assert_eq!((c64_key(name), shift), (Some(key), false));
    }
    assert_eq!(Some(unshifted(RETROK_UP)), c64_key("CRSR_UD"));
    assert_eq!(Some(unshifted(RETROK_F8)), c64_key("F7"));
}

#[test]
fn an_a1200_key_is_what_amiberry_takes() {
    use libretro::*;
    assert_eq!(a1200_key("A"), Some(RETROK_a));
    assert_eq!(a1200_key("F1"), Some(RETROK_F1));
    assert_eq!(a1200_key("F10"), Some(RETROK_F10));
    assert_eq!(a1200_key("KP_7"), Some(RETROK_KP7));
    assert_eq!(a1200_key("LAMIGA"), Some(RETROK_LSUPER));
    assert_eq!(a1200_key("LED_Power"), None);
}

#[test]
fn an_st_key_is_what_hatari_takes() {
    use libretro::*;
    assert_eq!(st_key("A"), Some(RETROK_a));
    assert_eq!(st_key("F10"), Some(RETROK_F10));
    assert_eq!(st_key("MINUS"), Some(RETROK_UNDERSCORE));
    assert_eq!(st_key("UNDO"), Some(RETROK_UNDO));
    assert_eq!(st_key("KP_LPAREN"), Some(RETROK_PAGEUP));
    assert_eq!(st_key("LED_Power"), None);
}

#[test]
fn an_atari_key_is_what_atari800_takes() {
    use libretro::*;
    assert_eq!(atari_key("Q"), Some(RETROK_q));
    assert_eq!(atari_key("DELETE"), Some(RETROK_BACKSPACE));
    assert_eq!(atari_key("BREAK"), Some(RETROK_PAUSE));
    assert_eq!(atari_key("START"), Some(RETROK_F4));
    assert_eq!(atari_key("RESET"), Some(RETROK_F5));
    assert_eq!(atari_key("LED_Power"), None);
}

#[test]
fn a_spectrum_key_is_what_fuse_takes() {
    use libretro::*;
    assert_eq!(spectrum_key("Q"), Some(RETROK_q));
    assert_eq!(spectrum_key("0"), Some(RETROK_0));
    assert_eq!(spectrum_key("CAPS_SHIFT"), Some(RETROK_LSHIFT));
    assert_eq!(spectrum_key("SYMBOL_SHIFT"), Some(RETROK_LCTRL));
}
