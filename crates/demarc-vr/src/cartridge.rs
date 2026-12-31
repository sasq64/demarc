//! The cartridge in the C64: a BBS on the monitor, while nothing else is there.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};

use ::bbs::{Bbs, CSDB, Host, Key as BbsKey, Screen, font};
use database::emu_file::EmuFile;

use super::floppies::Floppies;
use super::scene::Colors;
use super::terminal::{Terminal, typed};
use super::*;

const COLUMNS: usize = 40;
const ROWS: usize = 25;
const ASPECT: f32 = 4.0 / 3.0;
const FRAME_RATE: f64 = 60.0;
/// How long the cursor is lit, and dark.
const BLINK: Duration = Duration::from_millis(333);

/// What the BBS asked for, and how its last download ended.
#[derive(Default)]
struct Asked {
    start: Option<EmuFile>,
    download: Option<EmuFile>,
    done: Option<Result<String>>,
}

type Shared = Rc<RefCell<Asked>>;

struct RoomHost(Shared);

impl Host for RoomHost {
    fn can_start(&self) -> bool {
        true
    }

    fn start(&mut self, file: &EmuFile) {
        self.0.borrow_mut().start = Some(file.clone());
    }

    fn download(&mut self, file: &EmuFile) {
        self.0.borrow_mut().download = Some(file.clone());
    }

    fn poll(&mut self) -> Option<Result<String>> {
        self.0.borrow_mut().done.take()
    }
}

/// A release that is on its way to floppies, and who gets to know.
pub(super) struct Order {
    floppies: Floppies,
    asked: Shared,
}

type Db = Result<&'static [EmuFile]>;

pub(super) struct Cartridge {
    bbs: Bbs,
    asked: Shared,
    /// Until the database is there.
    db: Option<Sender<Db>>,
    /// What the monitor has, and whether with the cursor lit.
    drawn: Option<(Screen, bool)>,
    since: Instant,
    /// Held on the keyboard in the room.
    shift: bool,
}

impl Cartridge {
    fn new() -> Self {
        let asked = Shared::default();
        let (tx, rx) = channel::<Db>();
        let host = Box::new(RoomHost(asked.clone()));
        Self {
            bbs: Bbs::new(&CSDB, (COLUMNS, ROWS), host, move || rx.recv()?),
            asked,
            db: Some(tx),
            drawn: None,
            since: Instant::now(),
            shift: false,
        }
    }

    /// The picture, if it is another than before.
    fn draw(&mut self) -> Option<((usize, usize), Vec<u32>)> {
        let blink = self.since.elapsed().as_millis() / BLINK.as_millis();
        let screen = self.bbs.screen();
        let lit = blink.is_multiple_of(2) && screen.cursor.is_some();
        if self.drawn.as_ref().is_some_and(|(last, was)| last == screen && *was == lit) {
            return None;
        }
        let mut pixels = font::draw(screen, lit);
        for pixel in &mut pixels {
            let [_, r, g, b] = pixel.to_be_bytes();
            *pixel = u32::from_ne_bytes([r, g, b, 0xff]);
        }
        self.drawn = Some((screen.clone(), lit));
        Some((font::size(screen), pixels))
    }

    fn press(&mut self, code: Option<KeyCode>, text: Option<char>) {
        let key = match code {
            Some(KeyCode::Enter | KeyCode::NumpadEnter) => Some(BbsKey::Enter),
            Some(KeyCode::Escape) => Some(BbsKey::Escape),
            Some(KeyCode::Backspace) => Some(BbsKey::Backspace),
            Some(KeyCode::ArrowUp) => Some(BbsKey::Up),
            Some(KeyCode::ArrowDown) => Some(BbsKey::Down),
            Some(KeyCode::ArrowLeft) => Some(BbsKey::Left),
            Some(KeyCode::ArrowRight) => Some(BbsKey::Right),
            Some(KeyCode::PageUp) => Some(BbsKey::PageUp),
            Some(KeyCode::PageDown) => Some(BbsKey::PageDown),
            Some(KeyCode::Home) => Some(BbsKey::Home),
            Some(KeyCode::End) => Some(BbsKey::End),
            _ => text.filter(|c| !c.is_control()).map(BbsKey::Char),
        };
        if let Some(key) = key {
            self.bbs.key(key);
            self.since = Instant::now();
        }
    }

    /// Press a key of the keyboard in the room, or let it go. The C64 has two for the cursor.
    fn room_key(&mut self, key: libretro::retro_key, down: bool) {
        if matches!(key, libretro::RETROK_LSHIFT | libretro::RETROK_RSHIFT) {
            self.shift = down;
        } else if down {
            let (code, text) = typed(key, self.shift);
            let code = match code {
                Some(KeyCode::ArrowDown) if self.shift => Some(KeyCode::ArrowUp),
                Some(KeyCode::ArrowRight) if self.shift => Some(KeyCode::ArrowLeft),
                code => code,
            };
            self.press(code, text);
        }
    }

    #[cfg(test)]
    pub(super) fn text(&self) -> String {
        self.bbs.screen().text()
    }
}

impl VrApp {
    /// The cartridge is in the port, or not.
    pub(super) fn put_cartridge(&mut self, is_in: bool) {
        if is_in == self.cartridge.is_some() {
            return;
        }
        if is_in {
            self.player.unload();
            self.sync();
            self.player.ui.playing = None;
            self.player.ui.info("");
            self.player.ui.emulator_keys = true;
            self.cartridge = Some(Cartridge::new());
        } else {
            let shows = self.shows_cartridge();
            self.cartridge = None;
            if shows {
                self.player.stop();
                self.sync();
            }
        }
    }

    /// Nothing else has the monitor.
    pub(super) fn shows_cartridge(&self) -> bool {
        self.cartridge.is_some()
            && self.player.core.is_none()
            && self.player.picture.is_none()
            && self.terminal.as_ref().is_none_or(Terminal::floats)
    }

    pub(super) fn step_cartridge(&mut self) {
        let shows = self.shows_cartridge();
        let Some(cartridge) = self.cartridge.as_mut() else { return };
        if cartridge.db.is_some()
            && let Some(files) = self.player.ui.db(CSDB.name)
            && let Some(db) = cartridge.db.take()
        {
            let _ = db.send(files);
        }
        cartridge.bbs.tick();
        let start = cartridge.asked.borrow_mut().start.take();
        if !shows {
            cartridge.drawn = None;
        } else {
            if !self.player.gfx.as_ref().is_some_and(|gfx| gfx.has_frame) {
                cartridge.drawn = None;
            }
            self.player.frame_time = Duration::from_secs_f64(1.0 / FRAME_RATE);
            if let Some(((width, height), pixels)) = cartridge.draw() {
                self.player.show((width as u32, height as u32), ASPECT, &pixels);
                self.colors = Some(Colors::new(width, height, &pixels));
            }
        }
        if let Some(file) = start {
            self.player.picked = true;
            self.player.load(file);
        }
    }

    /// What the BBS asked for next to be put on floppies.
    pub(super) fn take_order(&mut self) -> Option<EmuFile> {
        self.cartridge.as_ref()?.asked.borrow_mut().download.take()
    }

    /// Tell the BBS how its download ended.
    pub(super) fn answer_order(&self, done: Result<String>) {
        if let Some(cartridge) = &self.cartridge {
            cartridge.asked.borrow_mut().done = Some(done);
        }
    }

    pub(super) fn order(&mut self, file: EmuFile) {
        if let Some(cartridge) = &self.cartridge {
            let floppies = Floppies::new();
            floppies.create(file);
            self.orders.push(Order { floppies, asked: cartridge.asked.clone() });
        }
    }

    /// Have `put` do something with the disks of the orders that are done.
    pub(super) fn finish_orders(&mut self, mut put: impl FnMut(&[crate::disks::Disk]) -> Result<()>) {
        self.orders.retain(|order| {
            let Some(made) = order.floppies.poll() else { return true };
            let done = made.and_then(|made| {
                put(&made.disks)?;
                let names: Vec<_> = made.disks.iter().map(|disk| disk.name.as_str()).collect();
                Ok(format!("On the desk:\n{}", names.join("\n")))
            });
            order.asked.borrow_mut().done = Some(done);
            false
        });
    }

    /// Whether a key was for the BBS.
    pub(super) fn cartridge_key(&mut self, code: Option<KeyCode>, logical: &Key, text: Option<char>, down: bool) -> bool {
        let back = *logical == Key::Named(NamedKey::BrowserBack);
        if back || media::from_key(logical).is_some() || self.player.ui.takes_input() || !self.shows_cartridge() {
            return false;
        }
        if let Some(cartridge) = self.cartridge.as_mut().filter(|_| down) {
            let typed = match logical {
                Key::Character(c) => c.chars().next(),
                _ => None,
            };
            cartridge.press(code, text.or(typed));
        }
        true
    }

    /// Whether a key of the keyboard in the room was for the BBS.
    pub(super) fn cartridge_room_key(&mut self, key: libretro::retro_key, down: bool) -> bool {
        if !self.shows_cartridge() {
            return false;
        }
        self.cartridge.as_mut().map(|cartridge| cartridge.room_key(key, down)).is_some()
    }
}

#[cfg(test)]
#[path = "tests/cartridge_tests.rs"]
mod tests;
