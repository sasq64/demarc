use super::*;

#[test]
fn override_key_names_resolve_to_retro_keys() {
    assert_eq!(key_by_name("Enter"), Some(libretro::RETROK_RETURN));
    assert_eq!(key_by_name("NumpadEnter"), Some(libretro::RETROK_RETURN));
    assert_eq!(key_by_name("KeyA"), Some(libretro::RETROK_a));
    assert_eq!(key_by_name("1"), Some(libretro::RETROK_1));
    assert_eq!(key_by_name("b"), Some(libretro::RETROK_b));
    assert_eq!(key_by_name("NoSuchKey"), None);
    assert_eq!(retro_key(KeyCode::F7), Some(libretro::RETROK_F7));
}
