//! The cartridge and its BBS.

use super::*;

/// Needs a GPU. `MINIMARC_SHOTS` is a directory for pictures of it, and `MINIMARC_DB`
/// a `csdb.txt` in place of a small one.
#[test]
#[ignore]
fn the_cartridge_starts_the_bbs_and_comes_out_again() {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    settings.mixed_reality = false;
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let dir = tempfile::tempdir().unwrap();
    let db = std::env::var_os("MINIMARC_DB").map_or(dir.path().join("csdb.txt"), PathBuf::from);
    if !db.exists() {
        let text = "# CSDb database\n# Platform:C64\n\
            id:1\ttitle:Embryo\tauthor:Padua\tdate:2001\tcategory:Demo\trating:7.31\tdownload:http://a.b/1.zip\n";
        std::fs::write(&db, text).unwrap();
    }
    let mut app = VrApp::new(vec![db], None);
    let mut world = World::new(&mut app, device, FORMAT).unwrap();
    let run = |world: &mut World, frames: u32| {
        for _ in 0..frames {
            world.frame(&shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    };
    let save = |world: &World, name: &str| {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            shot.read(&world.device).save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    };
    let seat = |world: &mut World, at: Vec3| {
        world.flight.position = Vec3::new(0.0, 0.0, -0.2);
        look_at(&mut world.flight, at);
    };
    let type_key = |world: &mut World, key: libretro::retro_key| {
        for down in [true, false] {
            assert!(world.app.cartridge_room_key(key, down));
        }
    };
    run(&mut world, 10);
    let place = world.vr.room.place.unwrap();
    let (cartridge, c64) = (world.vr.room.things.find(|thing| thing.object.kind == Some(Kind::Cartridge)).unwrap(), world.vr.room.index(Role::Keys));
    let at = |world: &World, thing: ThingId| world.vr.room.pose(&place, thing);
    let zone = world.vr.room.things[c64].object.zone.as_ref().unwrap();
    let mouth = zone.pose(&at(&world, c64), 0.0, false);
    let inside = zone.pose(&at(&world, c64), 1.0, false);

    let start = at(&world, cartridge).position;
    let hand = Vec3::new(0.0, 0.25, 0.3);
    seat(&mut world, start);
    run(&mut world, 5);
    save(&world, "cart_seat");
    world.flight.position = start + hand;
    look_at(&mut world.flight, start);
    run(&mut world, 3);
    save(&world, "cart_near");
    world.flight.grip = true;
    run(&mut world, 2);
    assert_eq!(held(&world), Some(cartridge));
    // Over the keys at the front of the C64.
    bring(&mut world, &shot, cartridge, mouth.position + Vec3::new(-0.03, 0.02, 0.09));
    run(&mut world, 2);
    assert!(at(&world, cartridge).is_near(&mouth), "{:?} {mouth:?}", at(&world, cartridge));
    save(&world, "cart_snapped");
    drop_it(&mut world, &shot);
    assert!(world.app.cartridge.is_none());
    run(&mut world, 50);
    assert!(at(&world, cartridge).is_near(&inside));
    assert!(world.app.shows_cartridge() && world.vr.room.picture);
    seat(&mut world, Vec3::new(0.0, -0.3, -0.8));
    run(&mut world, 3);
    save(&world, "bbs_seat");
    type_key(&mut world, libretro::RETROK_RETURN);
    run(&mut world, 30);
    assert!(world.app.cartridge.as_ref().unwrap().text().contains("Parties"), "{}", world.app.cartridge.as_ref().unwrap().text());
    type_key(&mut world, libretro::RETROK_RETURN);
    run(&mut world, 30);
    world.flight.position = Vec3::new(0.0, -0.27, -0.45);
    look_at(&mut world.flight, Vec3::new(0.0, -0.27, -0.8));
    run(&mut world, 3);
    save(&world, "bbs_near");
    // From behind.
    world.flight.position = inside.position + Vec3::new(0.25, 0.3, -0.12);
    look_at(&mut world.flight, inside.position);
    run(&mut world, 5);
    save(&world, "cart_inside");

    // The rear of the case, from the front.
    let hit = zone.lock.as_ref().unwrap().hit;
    let rear = at(&world, c64).at(Vec3::new((hit.min.x + hit.max.x) / 2.0, hit.max.y, hit.max.z - 0.03));
    seat(&mut world, rear);
    run(&mut world, 3);
    save(&world, "cart_eject");
    assert_eq!(icon(&mut world), Some(Icon::Eject));
    assert_eq!(world.vr.room.renderer.pointed, Some(cartridge));
    world.flight.select = true;
    run(&mut world, 2);
    world.flight.select = false;
    run(&mut world, 50);
    assert!(at(&world, cartridge).is_near(&mouth));
    assert!(world.app.cartridge.is_none() && !world.vr.room.picture);
    save(&world, "cart_out");
    // An empty port is only a part of the case.
    let hidden = Ray::new(at(&world, c64).at(hit.max + Vec3::Y * 0.01), Vec3::NEG_Y);
    assert!(world.vr.room.hit_control(&place, hidden).is_none());

    // Another computer gives it back.
    world.vr.room.insert(c64, cartridge, false);
    run(&mut world, 50);
    assert!(world.app.shows_cartridge());
    settings.keyboard = Keyboard::A1200;
    crate::settings::set(settings);
    run(&mut world, 3);
    assert!(world.app.cartridge.is_none() && world.vr.room.things[c64].slot.is_open());
    settings.keyboard = Keyboard::C64;
    crate::settings::set(settings);
    run(&mut world, 3);
    assert!(at(&world, cartridge).position.distance(start) < 0.05);
}
