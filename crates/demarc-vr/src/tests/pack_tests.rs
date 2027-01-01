use super::*;
use crate::objects::{Role, chosen};
use crate::settings::{Keyboard, Monitor};

#[test]
fn every_object_has_a_whole_model() {
    for (monitor, keyboard) in Monitor::ALL
        .into_iter()
        .zip(Keyboard::ALL.into_iter().cycle())
    {
        for object in chosen(monitor, keyboard) {
            let mesh = Mesh::new(object).unwrap();
            let count = mesh.positions.len();
            assert_eq!(mesh.surface.len(), count * SURFACE_SIZE);
            assert_eq!(mesh.indices.len() % 3, 0);
            assert!(count > 0 && mesh.indices.iter().all(|i| (*i as usize) < count));
            let unit = |n: &Vec3| (n.length() - 1.0).abs() < 1e-3;
            assert!(mesh.normals.iter().all(unit), "{}", object.id);
        }
    }
}

#[test]
fn textures_have_all_of_their_levels() {
    for (model, _) in *FILES {
        let Some(images) = Images::new(model).unwrap() else {
            assert_eq!(model, "phone");
            continue;
        };
        for texture in images.textures() {
            let levels = (0..=texture.size.ilog2()).map(|level| texture.size >> level);
            let blocks: u32 = levels.map(|size| size.div_ceil(texture.block).pow(2)).sum();
            assert_eq!(texture.data.len(), blocks as usize * 16, "{model}");
            // As wgpu wants it.
            assert_eq!(texture.size % texture.block, 0);
        }
    }
}

#[test]
fn the_c64s_keys_are_on_its_case() {
    let objects = chosen(Monitor::Commodore, Keyboard::C64);
    let object = objects.iter().find(|o| o.role == Role::Keys).unwrap();
    let c64 = Mesh::new(object).unwrap();
    assert_eq!((c64.positions.len(), c64.parts.len()), (19622, 68));
    let space = c64.parts.iter().find(|p| p.name == "Key_SPACE").unwrap();
    assert!((space.rotation * Vec3::Y).z > 0.1);
    // The number row, on the tilted plate.
    let top = c64.positions.iter().map(|p| p.y - object.origin.y);
    assert!((top.fold(0.0, f32::max) - 0.0804).abs() < 1e-3);
}

#[test]
fn the_computers_lamps_are_packed_lit() {
    for (keyboard, lamps) in [
        (Keyboard::C64, &["LED_Power"][..]),
        (Keyboard::A1200, &["LED_Power", "LED_Floppy", "LED_HardDisk"]),
        (Keyboard::AtariSt, &["LED_Power", "LED_Floppy"]),
    ] {
        let objects = chosen(Monitor::Commodore, keyboard);
        let object = objects.iter().find(|o| o.role == Role::Keys).unwrap();
        let mesh = Mesh::new(object).unwrap();
        for lamp in lamps {
            let part = mesh.parts.iter().find(|p| p.name == *lamp).unwrap();
            for i in part.range() {
                let vertex = &mesh.surface[i * SURFACE_SIZE..][..SURFACE_SIZE];
                assert!(vertex[GLOW].iter().any(|b| *b != 0), "{lamp}");
            }
        }
    }
}

#[test]
fn a_switch_is_a_part_of_its_computer() {
    let objects = chosen(Monitor::Commodore, Keyboard::AtariXl);
    let object = objects.iter().find(|o| o.switch.is_some()).unwrap();
    let (switch, power) = (object.switch.as_ref().unwrap(), object.power.unwrap());
    let mesh = Mesh::new(object).unwrap();
    let part = mesh.parts.iter().find(|part| part.name == switch.node).unwrap();
    for turn in [Quat::IDENTITY, switch.on] {
        for at in &mesh.positions[part.range()] {
            let at = part.position + turn * (*at - part.position);
            assert!(at.cmpge(power.min).all() && at.cmple(power.max).all(), "{at}");
        }
    }
}

#[test]
fn a_broken_pack_is_an_error() {
    let file = FILES[0].1;
    for file in [&file[..3], &file[..6], &file[..100]] {
        assert!(open::<Head>(file, b"MODL").is_err());
    }
    assert!(open::<Head>(file, b"ROOM").is_err());
}
