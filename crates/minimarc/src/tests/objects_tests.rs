use super::*;

#[test]
fn a_choice_only_changes_what_is_in_its_slot() {
    let first = chosen(Monitor::Commodore, Keyboard::C64);
    for monitor in Monitor::ALL {
        for keyboard in Keyboard::ALL {
            let objects = chosen(monitor, keyboard);
            for role in [Role::Screen, Role::Ui, Role::Keys, Role::Mouse] {
                assert_eq!(objects.iter().filter(|o| o.role == role).count(), 1);
            }
            assert_eq!(objects.len(), first.len());
            let pairs = objects.iter().zip(&first);
            assert!(pairs.into_iter().all(|(a, b)| a.name() == b.name()));
        }
    }
}

#[test]
fn what_is_in_a_slot_starts_where_the_scene_is() {
    for object in ALL.iter().filter(|o| o.slot.is_some()) {
        assert_eq!(object.start(), Pose::IDENTITY);
        // Its foot is on the desk, under it.
        let foot = object.foot(Quat::IDENTITY);
        assert!(object.hit(0.0, foot + Vec3::Y, Vec3::NEG_Y).is_some());
        assert!((foot.y + 0.45).abs() < 1e-5, "{}", object.id);
    }
}
