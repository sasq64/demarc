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
    for object in ALL.iter().filter(|o| o.slot.is_some() && o.mixed) {
        // Only higher, by what its picture is higher over its foot.
        let start = object.start();
        assert_eq!(Pose { position: start.position * Vec3::X + start.position * Vec3::Z, ..start }, Pose::IDENTITY);
        assert!((0.0..0.05).contains(&start.position.y), "{}", object.id);
        // Its foot is on the desk, under it.
        let foot = object.foot(Quat::IDENTITY);
        assert!(object.hit(0.0, Ray::new(foot + Vec3::Y, Vec3::NEG_Y)).is_some());
        assert!((start.at(foot).y + 0.45).abs() < 1e-5, "{}", object.id);
    }
}

#[test]
fn the_party_has_its_screen_in_the_monitors_place() {
    use super::super::scene::{SCREEN_CENTER, SCREEN_SIZE};
    let room = chosen(Monitor::Commodore, Keyboard::C64);
    for location in [Location::Tower, Location::Floor] {
        let objects = chosen_at(location, Monitor::Tv, Keyboard::C64);
        assert_eq!(objects.len(), room.len());
        for (object, other) in objects.iter().zip(&room) {
            assert_eq!(object.name(), other.name());
            assert_eq!(object.role, other.role);
        }
        let screen = objects.iter().find(|o| o.role == Role::Screen).unwrap();
        assert!(screen.party && !screen.mixed && !screen.blocks.is_empty());
        // Not to be taken.
        assert!(screen.hit(0.1, Ray::new(Vec3::ZERO, Vec3::NEG_Z)).is_none());
        // 12 m wide, ahead and above.
        let start = screen.start();
        assert!((SCREEN_SIZE.x * start.scale - 12.0).abs() < 1e-3);
        let middle = start.at(SCREEN_CENTER);
        assert!(middle.x.abs() < 1e-3 && middle.y > 4.0 && middle.z < -13.0, "{middle}");
        assert!((screen.scale * start.scale - 1.0).abs() < 1e-5);
        // What types and points is there.
        for role in [Role::Ui, Role::Keys, Role::Mouse, Role::Joystick] {
            assert!(objects.iter().any(|o| o.role == role && o.party));
        }
    }
}

#[test]
fn the_drive_and_the_mouse_come_with_their_computers() {
    for keyboard in Keyboard::ALL {
        let objects = chosen(Monitor::Commodore, keyboard);
        let there = |id: &str, mixed| {
            objects.iter().find(|o| o.id == id).unwrap().is_there(Location::Room, mixed, keyboard.id())
        };
        assert_eq!(there("1541", false), keyboard == Keyboard::C64);
        assert!(!there("1541", true));
        assert_eq!(there("csdb", false), keyboard == Keyboard::C64);
        assert_eq!(there("csdb", true), keyboard == Keyboard::C64);
        assert_eq!(there("atari1050", false), keyboard == Keyboard::AtariXl);
        assert_eq!(there("a1010", false), keyboard == Keyboard::A1200);
        assert_eq!(there("rq2102", false), keyboard == Keyboard::Spectrum);
        for mixed in [false, true] {
            assert_eq!(there("mouse", mixed), matches!(keyboard, Keyboard::C64 | Keyboard::A1200 | Keyboard::AtariSt | Keyboard::Pc));
            assert_eq!(there("ps2_55sx", mixed), keyboard == Keyboard::Pc);
            assert!(there(keyboard.id(), mixed) && there("phone", mixed));
        }
    }
}

#[test]
fn a_stack_gets_smaller_upwards() {
    let sized = |kind: Kind, size: Vec3| Object::made(String::new(), kind, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, size);
    let made = |kind: Kind| sized(kind, Vec3::ONE);
    let [disks, game, book, large, small, tape, prop, holder] = [
        Kind::DiskBox35, Kind::GameBox, Kind::Document, Kind::Floppy525, Kind::Floppy35, Kind::Cassette, Kind::Prop, Kind::Holder,
    ].map(made);
    let narrow = sized(Kind::GameBox, Vec3::new(0.18, 0.23, 0.035));
    let find = |role: Role| ALL.iter().find(|o| o.role == role).unwrap();
    let (mouse, stick, screen) = (find(Role::Mouse), find(Role::Joystick), find(Role::Screen));
    let desktop = ALL.iter().find(|o| o.top.is_some()).unwrap();
    let all = [&disks, &game, &narrow, &book, &large, &small, &tape, mouse, stick, &prop, &holder, screen, desktop];
    let carried = |own: &Object| -> String { all.map(|other| if own.carries(other) { 'x' } else { '.' }).iter().collect() };
    assert_eq!(carried(&disks), "xxxxxxxxxx...");
    assert_eq!(carried(&game), carried(&disks));
    assert_eq!(carried(&book), "...xxxxxxx...");
    assert_eq!(carried(&large), "....xxx......");
    assert_eq!(carried(&small), ".....xx......");
    assert_eq!(carried(&tape), carried(&small));
    assert_eq!(carried(desktop), "...........x.");
    for own in [&narrow, mouse, stick, &prop, &holder, screen] {
        assert_eq!(carried(own), ".............");
    }
    let stacked = all.map(|own| own.is_stacked());
    assert_eq!(stacked, [true, true, true, true, true, true, true, true, true, false, false, false, false]);
}
