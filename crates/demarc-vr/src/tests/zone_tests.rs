use super::super::objects::chosen;
use super::super::pack::Mesh;
use super::super::panel::Ray;
use super::super::scene::hit_box;
use super::*;
use crate::settings::{Keyboard, Monitor};

fn id() -> ThingId {
    [()].into_iter().collect::<super::super::things::Things<_>>().ids().next().unwrap()
}

fn run(slot: &mut Slot, seconds: f32) -> Option<ThingId> {
    (0..(seconds / 0.01) as usize).find_map(|_| slot.advance(0.01))
}

#[test]
fn a_slot_slides_in_and_shuts_then_opens_and_lets_go() {
    let mut slot = Slot::default();
    assert!(slot.is_open());
    slot.take(id(), false);
    assert!(!slot.is_open());
    slot.advance(SLIDE_TIME / 2.0);
    // The latch waits for it.
    assert!(slot.slide > 0.4 && slot.shut == 0.0);
    assert_eq!(slot.locked(), None);
    assert_eq!(run(&mut slot, 1.0), None);
    assert_eq!((slot.slide, slot.shut), (1.0, 1.0));
    assert_eq!(slot.locked(), Some(id()));
    slot.toggle();
    slot.advance(LATCH_TIME / 2.0);
    assert!(slot.shut > 0.4 && slot.slide == 1.0);
    assert_eq!(run(&mut slot, 1.0), Some(id()));
    assert_eq!((slot.slide, slot.shut), (0.0, 0.0));
    assert!(slot.is_open());
    assert_eq!(run(&mut slot, 1.0), None);
}

#[test]
fn an_empty_latch_turns_and_takes_nothing_while_shut() {
    let mut slot = Slot::default();
    slot.toggle();
    assert!(!slot.is_open());
    run(&mut slot, 1.0);
    assert_eq!((slot.slide, slot.shut), (0.0, 1.0));
    slot.toggle();
    assert_eq!(run(&mut slot, 1.0), None);
    assert!(slot.is_open());
}

#[test]
fn the_drive_takes_a_floppy_at_its_slot() {
    let objects = chosen(Monitor::Commodore, Keyboard::C64);
    let drive = objects.iter().find(|object| object.id == "1541").unwrap();
    let zone = drive.zone.as_ref().unwrap();
    assert_eq!(zone.takes, Kind::Floppy525);
    let lock = zone.lock.as_ref().unwrap();
    assert!(Mesh::new(drive).unwrap().parts.iter().any(|part| Some(&part.name) == lock.node.as_ref()));
    let owner = Pose {
        position: Vec3::X,
        ..Pose::IDENTITY
    };
    let (out, inside) = (zone.pose(&owner, 0.0, false), zone.pose(&owner, 1.0, false));
    // Straight back, the label up and last.
    assert!((out.position - inside.position).abs_diff_eq(Vec3::Z * 0.13935, 1e-5));
    assert!((out.position.x - 1.00325).abs() < 1e-5);
    assert!((out.rotation * Vec3::Z).abs_diff_eq(Vec3::NEG_Z, 1e-5));
    assert!((out.rotation * Vec3::Y).abs_diff_eq(Vec3::Y, 1e-5));
    // The lever is in front of the case, which a ray takes the drive by.
    assert!(lock.hit.min.z >= 0.187 && drive.hit(0.0, Ray::new(Vec3::new(0.0, 0.05, 1.0), Vec3::NEG_Z)).is_some());
}

#[test]
fn a_floppy_goes_in_with_the_side_up_that_is_nearest() {
    let objects = chosen(Monitor::Commodore, Keyboard::A1200);
    for (id, thick) in [("1541", 0.0016), ("a1200", 0.0033)] {
        let owner = objects.iter().find(|object| object.id == id).unwrap();
        let zone = owner.zone.as_ref().unwrap();
        let at = Pose {
            position: Vec3::X,
            rotation: Quat::from_rotation_y(0.7),
            ..Pose::IDENTITY
        };
        let (up, down) = (zone.pose(&at, 0.0, false), zone.pose(&at, 0.0, true));
        // Turned around too, which is not its other side.
        let tilt = Quat::from_rotation_x(0.6) * Quat::from_rotation_y(3.0);
        assert!(!zone.flipped(&at, up.rotation * tilt) && zone.flipped(&at, down.rotation * tilt), "{id}");
        // The same way in, its back where its front was.
        assert!((up.rotation * Vec3::Z).abs_diff_eq(down.rotation * Vec3::Z, 1e-5));
        assert!((up.rotation * Vec3::Y).abs_diff_eq(down.rotation * Vec3::NEG_Y, 1e-5));
        assert!(up.at(Vec3::Y * thick).abs_diff_eq(down.position, 1e-5), "{id}");
        let (out, inside) = (zone.pose(&at, 0.0, true), zone.pose(&at, 1.0, true));
        assert!((out.rotation * Vec3::Z).dot(inside.position - out.position).abs() > 0.09, "{id}");
    }
}

#[test]
fn the_a1200_takes_a_floppy_at_its_right_side() {
    let objects = chosen(Monitor::Commodore, Keyboard::A1200);
    let amiga = objects.iter().find(|object| object.id == "a1200").unwrap();
    let zone = amiga.zone.as_ref().unwrap();
    assert_eq!(zone.takes, Kind::Floppy35);
    let lock = zone.lock.as_ref().unwrap();
    assert!(Mesh::new(amiga).unwrap().parts.iter().any(|part| Some(&part.name) == lock.node.as_ref()));
    let (out, inside) = (zone.pose(&Pose::IDENTITY, 0.0, false), zone.pose(&Pose::IDENTITY, 1.0, false));
    // In from the right, the shutter first, and all of it outside before that.
    assert!((out.position - inside.position).abs_diff_eq(Vec3::X * 0.104, 1e-5));
    assert!((out.rotation * Vec3::NEG_Z).abs_diff_eq(Vec3::NEG_X, 1e-5));
    assert!((out.rotation * Vec3::Y).y > 0.9);
    let edge = out.at(Vec3::NEG_Z * 0.047);
    assert!(amiga.hit(0.0, Ray::new(edge + Vec3::Y, Vec3::NEG_Y)).is_none());
    // A ray gets to the button before the case, from the right and from above.
    let button = (lock.hit.min + lock.hit.max) / 2.0;
    for from in [Vec3::X, Vec3::Y] {
        let box_at = hit_box(lock.hit.min, lock.hit.max, 0.0, Ray::new(button + from, -from)).unwrap();
        assert!(amiga.hit(0.0, Ray::new(button + from, -from)).is_some_and(|case| box_at < case), "{from}");
    }
}

#[test]
fn the_st_takes_a_floppy_at_its_right_side() {
    let objects = chosen(Monitor::Commodore, Keyboard::AtariSt);
    let st = objects.iter().find(|object| object.id == "atarist").unwrap();
    let zone = st.zone.as_ref().unwrap();
    assert_eq!(zone.takes, Kind::Floppy35);
    let lock = zone.lock.as_ref().unwrap();
    let mesh = Mesh::new(st).unwrap();
    assert!(mesh.parts.iter().any(|part| Some(&part.name) == lock.node.as_ref()));
    let (out, inside) = (zone.pose(&Pose::IDENTITY, 0.0, false), zone.pose(&Pose::IDENTITY, 1.0, false));
    // In from the right, the shutter first and flat, and all of it outside before that.
    assert!((out.position - inside.position).abs_diff_eq(Vec3::X * 0.104, 1e-5));
    assert!((out.rotation * Vec3::NEG_Z).abs_diff_eq(Vec3::NEG_X, 1e-5));
    assert!((out.rotation * Vec3::Y).abs_diff_eq(Vec3::Y, 1e-5));
    let side = mesh.positions.iter().map(|p| p.x).fold(f32::MIN, f32::max);
    assert!(out.at(Vec3::NEG_Z * 0.047).x > side && inside.at(Vec3::Z * 0.047).x < side - 0.002);
    // A ray from the right gets to the button before the case.
    let button = (lock.hit.min + lock.hit.max) / 2.0;
    let box_at = hit_box(lock.hit.min, lock.hit.max, 0.0, Ray::new(button + Vec3::X, Vec3::NEG_X)).unwrap();
    assert!(st.hit(0.0, Ray::new(button + Vec3::X, Vec3::NEG_X)).is_some_and(|case| box_at < case));
}

#[test]
fn the_pc_takes_a_floppy_at_its_front() {
    let objects = chosen(Monitor::Commodore, Keyboard::Pc);
    let pc = objects.iter().find(|object| object.id == "ps2_55sx").unwrap();
    let zone = pc.zone.as_ref().unwrap();
    assert_eq!(zone.takes, Kind::Floppy35);
    let lock = zone.lock.as_ref().unwrap();
    let mesh = Mesh::new(pc).unwrap();
    assert!(mesh.parts.iter().any(|part| Some(&part.name) == lock.node.as_ref()));
    let (out, inside) = (zone.pose(&Pose::IDENTITY, 0.0, false), zone.pose(&Pose::IDENTITY, 1.0, false));
    // The shutter first and flat, and all of it in the case after that.
    assert!((out.position - inside.position).abs_diff_eq(Vec3::Z * 0.094, 1e-5));
    assert!(out.rotation.abs_diff_eq(Quat::IDENTITY, 1e-5));
    assert!(inside.at(Vec3::Z * 0.047).z < 0.1985);
    // A ray from the front gets to the button before the case.
    let button = (lock.hit.min + lock.hit.max) / 2.0;
    let box_at = hit_box(lock.hit.min, lock.hit.max, 0.0, Ray::new(button + Vec3::Z, Vec3::NEG_Z)).unwrap();
    assert!(pc.hit(0.0, Ray::new(button + Vec3::Z, Vec3::NEG_Z)).is_some_and(|case| box_at < case));
}

#[test]
fn the_recorder_shuts_its_door_on_a_cassette() {
    let objects = chosen(Monitor::Commodore, Keyboard::Spectrum);
    let recorder = objects.iter().find(|object| object.id == "rq2102").unwrap();
    let zone = recorder.zone.as_ref().unwrap();
    assert_eq!(zone.takes, Kind::Cassette);
    let lock = zone.lock.as_ref().unwrap();
    assert!(Mesh::new(recorder).unwrap().parts.iter().any(|part| Some(&part.name) == lock.node.as_ref()));
    // The door is up at the front until it shuts.
    assert!((lock.turn(0.0) * Vec3::Z).y > 0.5 && lock.turn(1.0).abs_diff_eq(Quat::IDENTITY, 1e-5));
    for (flipped, up, lift) in [(false, Vec3::Y, 0.0), (true, Vec3::NEG_Y, 0.01205)] {
        let mut slot = Slot::default();
        let out = zone.held(&Pose::IDENTITY, &slot);
        assert!(out.is_near(&zone.pose(&Pose::IDENTITY, 0.0, false)));
        // Out of the open door, over the keys.
        assert!(out.position.y > 0.09 && out.position.z > 0.09);
        slot.take(id(), flipped);
        assert_eq!(run(&mut slot, 2.0), None);
        // Flat in the well, where rq2102/README.md has `Tape_Slot`.
        let shut = zone.held(&Pose::IDENTITY, &slot);
        assert!(shut.position.abs_diff_eq(Vec3::new(0.0, 0.035 + lift, 0.04), 1e-5), "{:?}", shut.position);
        assert!((shut.rotation * Vec3::Y).abs_diff_eq(up, 1e-5) && (shut.rotation * Vec3::Z).abs_diff_eq(Vec3::Z, 1e-5));
    }
}

#[test]
fn the_c64_takes_the_cartridge_from_over_its_rear() {
    let objects = chosen(Monitor::Commodore, Keyboard::C64);
    let find = |id: &str| *objects.iter().find(|object| object.id == id).unwrap();
    let (c64, cartridge) = (find("c64"), find("csdb"));
    let zone = c64.zone.as_ref().unwrap();
    assert_eq!(Some(zone.takes), cartridge.kind);
    let (out, inside) = (zone.pose(&c64.start(), 0.0, false), zone.pose(&c64.start(), 1.0, false));
    let part = |pose: &Pose| {
        let Bounds { min, max } = cartridge.bounds();
        (pose.at(min), pose.at(max))
    };
    let case = c64.bounds();
    // Outside it is over the case, and inside it sticks out of the rear, before the monitor.
    assert!(part(&out).0.y > case.max.y);
    let (low, _) = part(&inside);
    let monitor = find("1084").bounds().max.z;
    assert!(low.z < case.min.z - 0.02 && low.z > monitor && low.y > case.min.y, "{low} {monitor}");
    // It is not taken from where it starts.
    assert!(cartridge.start().position.distance(out.position) > zone.reach + 0.1);
    // Seen from the seat, what takes it out is before the case.
    let hit = zone.lock.as_ref().unwrap().hit;
    let eyes = Vec3::new(0.0, 0.0, -0.2);
    let to = Vec3::new(hit.middle().x, hit.max.y, -0.71);
    let ray = Ray::new(eyes, (to - eyes).normalize());
    let own = hit_box(hit.min, hit.max, 0.0, ray).unwrap();
    assert!(own < c64.hit(0.0, ray).unwrap());
}
