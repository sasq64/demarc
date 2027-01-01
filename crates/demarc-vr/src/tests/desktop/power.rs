//! Computers that are started without a release.

use super::*;

const EYES: Vec3 = Vec3::new(0.0, 0.0, -0.1);

struct Desk<'a> {
    world: World<'a>,
    shot: Shot,
}

impl Desk<'_> {
    fn run(&mut self, frames: u32) {
        for _ in 0..frames {
            self.world.frame(&self.shot.view, PERIOD).unwrap();
            std::thread::sleep(PERIOD);
        }
    }

    fn save(&self, name: &str) {
        if let Some(dir) = std::env::var_os("MINIMARC_SHOTS") {
            self.shot.read(&self.world.device).save(Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    }

    /// Look at the power switch of the computer from the seat.
    fn look_at_switch(&mut self) {
        let room = &self.world.vr.room;
        let place = room.place.unwrap();
        let own = |i: &ThingId| room.is_there(*i) && room.things[*i].object.power.is_some();
        let computer = room.things.ids().find(own).unwrap();
        let power = room.things[computer].object.power.unwrap();
        let at = room.pose(&place, computer).at(power.min.lerp(power.max, 0.8).with_y(power.max.y - 0.003));
        // The ST's is under the edge of its case.
        let lean = if self.world.vr.room.keyboard_model == Keyboard::AtariSt { 0.4 } else { 0.0 };
        self.world.flight.position = EYES + Vec3::X * lean;
        look_at(&mut self.world.flight, at);
        self.run(2);
    }

    /// How far on the switch that moves is drawn.
    fn switched(&self) -> Option<f32> {
        let room = &self.world.vr.room;
        let moves = |i: &ThingId| room.is_there(*i) && room.things[*i].object.switch.is_some();
        room.renderer.switched(room.things.ids().find(moves)?)
    }

    fn look_from_behind(&mut self) {
        let room = &self.world.vr.room;
        let place = room.place.unwrap();
        let own = |i: &ThingId| room.is_there(*i) && room.things[*i].object.switch.is_some();
        let computer = room.things.ids().find(own).unwrap();
        let power = room.things[computer].object.power.unwrap();
        let pose = room.pose(&place, computer);
        let at = pose.at(power.middle().with_z(power.middle().z + 0.02));
        self.world.flight.position = pose.at(power.middle() + Vec3::new(-0.1, 0.06, -0.12));
        look_at(&mut self.world.flight, at);
        self.run(2);
    }

    fn click(&mut self) {
        self.world.flight.select = true;
        self.run(2);
        self.world.flight.select = false;
        self.run(2);
    }

    fn look_at_screen(&mut self) {
        self.world.flight.position = Vec3::new(0.0, -0.2, -0.3);
        look_at(&mut self.world.flight, Vec3::new(0.0, -0.27, -0.8));
        self.run(3);
    }

    /// Run until a core has shown `frames`.
    fn wait_for(&mut self, frames: u64) {
        for _ in 0..1500 {
            self.run(1);
            let player = &self.world.app.player;
            assert!(!player.ui.load_failed);
            if player.core.is_some() && player.core_frames >= frames {
                return;
            }
        }
        panic!("the core did not get to frame {frames}");
    }

    fn thing(&self, id: &str) -> ThingId {
        self.world.vr.room.things.find(|thing| thing.object.id == id).unwrap()
    }

    fn type_keys(&mut self, keys: &[(libretro::retro_key, bool)]) {
        for &(key, shifted) in keys {
            let mods = [(libretro::RETROK_LSHIFT, shifted), (key, true)];
            for down in [true, false] {
                for (key, _) in mods.into_iter().filter(|(_, is_used)| *is_used) {
                    self.world.app.player.press(key, down, 0);
                    self.run(3);
                }
            }
        }
    }
}

fn with_desk(keyboard: Keyboard, test: impl FnOnce(&mut Desk)) {
    let (device, shot) = device().expect("no GPU");
    let mut settings = crate::settings::get();
    (settings.mixed_reality, settings.location, settings.keyboard) = (false, Location::Room, keyboard);
    crate::settings::set(settings);
    retro_core::set_system_dir(Path::new(env!("DEMARC_ROOT")).join("system"));
    let dir = tempfile::tempdir().unwrap();
    crate::paths::set_local_dir(dir.path().join("local"));
    let mut app = VrApp::new(vec![Path::new(env!("DEMARC_ROOT")).join("testdata/demos.txt")], None);
    let world = World::new(&mut app, device, FORMAT).unwrap();
    let mut desk = Desk { world, shot };
    desk.run(10);
    test(&mut desk);
}

/// Needs a GPU and the VICE core. `MINIMARC_SHOTS` is a directory for pictures of it.
#[test]
#[ignore]
fn a_c64_starts_by_its_switch_and_reads_the_disks_put_in() {
    with_desk(Keyboard::C64, |desk| {
        let release = EmuFile { platforms: Box::new(["C64"]), ..EmuFile::new("The Violators", "nowhere".into()) };
        let image = Path::new(env!("DEMARC_ROOT")).join("testdata/c64/cd/The_Violators-CD_s1.d64");
        let image = image.to_str().unwrap();
        desk.world.vr.room.add_disk(&desk.world.device, &disk("violators", release, image)).unwrap();
        let (floppy, drive, c64) = (last(&desk.world), desk.thing("1541"), desk.thing("c64"));

        desk.look_at_switch();
        desk.save("c64_switch");
        assert_eq!(icon(&mut desk.world), Some(Icon::Power));
        desk.click();
        assert!(desk.world.app.player.booted);
        desk.wait_for(200);
        desk.look_at_screen();
        desk.save("c64_basic");

        // Another cartridge restarts it.
        let cartridge = desk.thing("retroreplay");
        desk.world.vr.room.insert(c64, cartridge, false);
        desk.run(60);
        assert!(desk.world.app.player.booted && desk.world.app.cartridge.is_none());
        desk.wait_for(200);
        desk.save("c64_retro_replay");
        desk.type_keys(&[(libretro::RETROK_F7, false)]);
        desk.run(150);

        // VICE would reset with a program, and lose the cartridge.
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("intro.prg");
        std::fs::write(&program, b"\x01\x08\x0b\x08\x0a\0\x9e2061\0\0\0\x60").unwrap();
        let release = EmuFile { platforms: Box::new(["C64"]), ..EmuFile::new("Intro", "nowhere".into()) };
        let intro = disk("intro", release, program.to_str().unwrap());
        desk.world.vr.room.add_disk(&desk.world.device, &intro).unwrap();
        let intro = last(&desk.world);
        desk.world.vr.room.insert(drive, intro, false);
        desk.run(80);
        desk.type_keys(&[(libretro::RETROK_4, true), (libretro::RETROK_RETURN, false)]);
        desk.run(200);
        desk.save("c64_program");
        desk.world.vr.room.things[drive].slot.toggle();
        desk.run(60);

        desk.world.vr.room.insert(drive, floppy, false);
        desk.run(80);
        assert!(desk.world.app.player.booted && desk.world.app.player.ui.playing.is_none());
        assert_eq!(desk.world.app.player.first, Some((image.into(), false)));
        desk.type_keys(&[(libretro::RETROK_4, true), (libretro::RETROK_RETURN, false)]);
        desk.run(300);
        desk.save("c64_directory");

        // Off and on, with the disk in the drive.
        for _ in 0..2 {
            desk.look_at_switch();
            desk.click();
        }
        assert!(desk.world.app.player.booted);
        desk.wait_for(200);
        desk.look_at_screen();
        desk.type_keys(&[(libretro::RETROK_F7, false)]);
        desk.run(150);
        desk.type_keys(&[(libretro::RETROK_4, true), (libretro::RETROK_RETURN, false)]);
        desk.run(300);
        desk.save("c64_again");

        desk.world.vr.room.things[drive].slot.toggle();
        desk.run(60);
        assert_eq!(desk.world.app.player.first, None);

        desk.look_at_switch();
        desk.click();
        assert!(!desk.world.app.player.is_on() && desk.world.app.player.core.is_none());
        // Off, a floppy starts its release.
        desk.world.vr.room.insert(drive, floppy, false);
        desk.run(60);
        assert!(!desk.world.app.player.booted);
        assert_eq!(desk.world.app.player.ui.playing.as_ref().unwrap().game_info.title, "The Violators");
        desk.look_at_switch();
        desk.click();
        assert!(!desk.world.app.player.is_on());
    });
}

/// Needs a GPU and an Amiberry core with `amiberry_set_floppy`.
#[test]
#[ignore]
fn the_eject_button_of_an_amiga_is_its_power_switch() {
    with_desk(Keyboard::A1200, |desk| {
        let release = EmuFile { platforms: Box::new(["Amiga AGA"]), ..EmuFile::new("Desert Dream", "nowhere".into()) };
        let image = Path::new(env!("DEMARC_ROOT")).join("testdata/amiga/desert/disk1.adf");
        let image = image.to_str().unwrap();
        desk.world.vr.room.add_disk(&desk.world.device, &disk("desert", release, image)).unwrap();
        let (floppy, a1200) = (last(&desk.world), desk.thing("a1200"));

        desk.look_at_switch();
        desk.save("a1200_switch");
        assert_eq!(icon(&mut desk.world), Some(Icon::Power));
        desk.click();
        assert!(desk.world.vr.room.things[a1200].slot.is_open());
        desk.wait_for(400);
        desk.look_at_screen();
        desk.save("a1200_waits");

        desk.world.vr.room.insert(a1200, floppy, false);
        desk.run(60);
        assert!(desk.world.app.player.booted && desk.world.app.player.ui.playing.is_none());
        desk.look_at_switch();
        assert_eq!(icon(&mut desk.world), Some(Icon::Eject));
        desk.run(600);
        desk.look_at_screen();
        desk.save("a1200_boots");
        desk.look_at_switch();
        desk.click();
        desk.run(60);
        assert_eq!(desk.world.app.player.first, None);
        assert!(desk.world.app.player.booted);
        assert_eq!(icon(&mut desk.world), Some(Icon::Power));
        desk.click();
        assert!(!desk.world.app.player.is_on());
    });
}

/// Needs a GPU and the cores.
#[test]
#[ignore]
fn the_other_computers_start_and_go_off_with_the_keyboard() {
    let others = [
        (Keyboard::Spectrum, "spectrum"),
        (Keyboard::AtariXl, "atari800xl"),
        (Keyboard::AtariSt, "atarist"),
        (Keyboard::Pc, "ps2"),
    ];
    with_desk(Keyboard::C64, |desk| {
        for (keyboard, name) in others {
            let mut settings = crate::settings::get();
            settings.keyboard = keyboard;
            crate::settings::set(settings);
            desk.run(5);
            assert!(!desk.world.app.player.is_on(), "{name}");
            desk.look_at_switch();
            desk.save(&format!("{name}_switch"));
            assert_eq!(icon(&mut desk.world), Some(Icon::Power), "{name}");
            let moves = keyboard == Keyboard::AtariXl;
            assert_eq!(desk.switched(), moves.then_some(0.0), "{name}");
            desk.click();
            desk.run(20);
            assert_eq!(desk.switched(), moves.then_some(1.0), "{name}");
            if moves {
                desk.look_from_behind();
                desk.save(&format!("{name}_on"));
            }
            desk.wait_for(400);
            desk.look_at_screen();
            desk.save(name);
            if moves {
                desk.look_at_switch();
                desk.click();
                desk.run(20);
                assert!(!desk.world.app.player.is_on() && desk.switched() == Some(0.0));
                desk.look_from_behind();
                desk.save(&format!("{name}_off"));
            }
        }
    });
}
