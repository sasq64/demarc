use database::emu_file::FileSource;
use super::*;
use crate::disks::Disk;

fn settle(cartridge: &mut Cartridge) {
    let end = Instant::now() + Duration::from_secs(20);
    while cartridge.bbs.is_busy() {
        assert!(Instant::now() < end, "still busy:\n{}", cartridge.text());
        std::thread::sleep(Duration::from_millis(1));
        cartridge.bbs.tick();
    }
}

fn press(cartridge: &mut Cartridge, key: libretro::retro_key) {
    cartridge.room_key(key, true);
    cartridge.room_key(key, false);
    settle(cartridge);
}

/// At the entries of All, with `Embryo` first.
fn at_all() -> Cartridge {
    let mut cartridge = Cartridge::new();
    let mut file = EmuFile::new("Embryo", "nowhere".into());
    file.platforms = Box::new(["C64"]);
    file.path = FileSource::Path("nowhere".into());
    let files: &'static [EmuFile] = vec![file, EmuFile::new("Other", "nowhere".into())].leak();
    cartridge.db.take().unwrap().send(Ok(files)).unwrap();
    press(&mut cartridge, libretro::RETROK_RETURN);
    press(&mut cartridge, libretro::RETROK_RETURN);
    assert!(cartridge.text().contains("Embryo") && cartridge.text().contains("Other"), "{}", cartridge.text());
    cartridge
}

#[test]
fn it_waits_for_the_database() {
    let mut cartridge = Cartridge::new();
    cartridge.room_key(libretro::RETROK_RETURN, true);
    cartridge.bbs.tick();
    assert!(cartridge.text().contains("PLEASE WAIT"));
    cartridge.db.take().unwrap().send(Err(anyhow::anyhow!("none"))).unwrap();
    settle(&mut cartridge);
    assert!(cartridge.text().contains("could not be read"));
}

#[test]
fn the_picture_changes_with_the_screen_and_the_cursor_only() {
    let mut cartridge = Cartridge::new();
    let ((width, height), pixels) = cartridge.draw().unwrap();
    assert_eq!((width, height, pixels.len()), (384, 272, 384 * 272));
    assert!(pixels.iter().all(|pixel| pixel.to_ne_bytes()[3] == 0xff));
    assert!(cartridge.draw().is_none());
    cartridge.room_key(libretro::RETROK_a, true);
    assert!(cartridge.draw().is_some() && cartridge.text().contains("LOGON: a"));
    cartridge.since -= BLINK;
    assert!(cartridge.draw().is_some());
}

#[test]
fn the_cursor_keys_of_the_c64_go_back_with_shift() {
    let mut cartridge = at_all();
    let first = cartridge.bbs.screen().clone();
    press(&mut cartridge, libretro::RETROK_DOWN);
    assert_ne!(*cartridge.bbs.screen(), first);
    cartridge.room_key(libretro::RETROK_LSHIFT, true);
    press(&mut cartridge, libretro::RETROK_DOWN);
    cartridge.room_key(libretro::RETROK_LSHIFT, false);
    assert_eq!(*cartridge.bbs.screen(), first);
}

#[test]
fn it_asks_for_a_start_or_a_download_and_hears_of_that() {
    let mut cartridge = at_all();
    press(&mut cartridge, libretro::RETROK_RETURN);
    cartridge.room_key(libretro::RETROK_RETURN, true);
    let file = cartridge.asked.borrow_mut().download.take().unwrap();
    assert_eq!(file.game_info.title, "Embryo");
    cartridge.asked.borrow_mut().done = Some(Ok("On the desk:\nEmbryo".into()));
    settle(&mut cartridge);
    assert!(cartridge.text().contains("On the desk:"));
    press(&mut cartridge, libretro::RETROK_RETURN);
    press(&mut cartridge, libretro::RETROK_RETURN);
    press(&mut cartridge, libretro::RETROK_RIGHT);
    press(&mut cartridge, libretro::RETROK_RETURN);
    assert_eq!(cartridge.asked.borrow().start.as_ref().unwrap().game_info.title, "Embryo");
}

#[test]
fn a_failed_order_is_told_to_who_asked() {
    let mut app = VrApp::new(Vec::new(), None);
    app.put_cartridge(true);
    let first = app.cartridge.as_ref().unwrap().asked.clone();
    app.order(EmuFile::new("Embryo", "/nowhere/at/all.d64".into()));
    // It goes on without the cartridge, and another one does not hear of it.
    app.put_cartridge(false);
    app.put_cartridge(true);
    let end = Instant::now() + Duration::from_secs(20);
    while !app.orders.is_empty() {
        assert!(Instant::now() < end);
        app.finish_orders(|_: &[Disk]| Ok(()));
    }
    assert!(first.borrow().done.as_ref().unwrap().is_err());
    assert!(app.cartridge.as_ref().unwrap().asked.borrow().done.is_none());
}
