//! The [`Player`] of the VR app, and what it has besides.

use super::cartridge::{Cartridge, Order};
use super::floppies::Floppies;
use super::gamepad::Gamepad;
use super::pages::VrPages;
use super::scene::Colors;
use super::terminal::{Layout, Terminal};
use super::*;

/// The headset holds the picture back less than a phone.
const DELAYS: Delays = if cfg!(target_os = "android") {
    Delays { video: Duration::from_millis(100), latency: Duration::from_millis(25) }
} else {
    Delays::PHONE
};

pub struct VrApp {
    pub(super) player: Player,
    pub(super) touch: TouchInput,
    pub(super) pages: VrPages,
    /// Shown in place of a core, or in a window.
    pub(super) terminal: Option<Terminal>,
    /// Not a terminal yet.
    pub(super) connecting: Option<(crate::ssh::Connection, &'static Layout)>,
    /// The left and the right button of the mouse in the room are down.
    pub(super) clicks: [bool; 2],
    /// What the joystick in the room has: up, down, left, right and fire.
    pub(super) pad: [bool; 5],
    pub(super) gamepad: Gamepad,
    /// What the core's joypad has, as bits.
    pub(super) joypad: u16,
    /// Of the picture, for its light on the room.
    pub(super) colors: Option<Colors>,
    pub(super) floppies: Floppies,
    /// The BBS, while its cartridge is in the port of the C64.
    pub(super) cartridge: Option<Cartridge>,
    pub(super) retro_replay: bool,
    /// What it asked to be put on floppies.
    pub(super) orders: Vec<Order>,
}

impl VrApp {
    /// An app browsing the databases at `dbs`, see [`Player::new`].
    pub fn new(dbs: Vec<PathBuf>, db_dir: Option<PathBuf>) -> Self {
        let mut player = Player::new(dbs, db_dir, DELAYS);
        player.ui.one_page = true;
        Self {
            player,
            touch: TouchInput::default(),
            pages: VrPages::default(),
            terminal: None,
            connecting: None,
            clicks: [false; 2],
            pad: [false; 5],
            gamepad: Gamepad::default(),
            joypad: 0,
            colors: None,
            floppies: Floppies::new(),
            cartridge: None,
            retro_replay: false,
            orders: Vec::new(),
        }
    }

    /// Tell the player what is held, and drop what went with its core.
    pub(super) fn sync(&mut self) {
        if self.player.unloaded && !self.terminal.as_ref().is_some_and(Terminal::floats) {
            self.terminal = None;
            self.pages.ssh_open = false;
        }
        self.touch.sync(&mut self.player, self.clicks);
    }

    /// Step the core if it is time to.
    pub(super) fn tick(&mut self) {
        if self.player.is_due() {
            self.step();
        }
    }

    pub(super) fn step(&mut self) {
        if self.player.visible {
            self.touch.check_long_press(&mut self.player);
        }
        if self.player.step()
            && let Some((width, height, pixels)) = self.player.pixels()
        {
            self.colors = Some(Colors::new(width as usize, height as usize, pixels));
        }
        self.sync();
        self.step_terminal();
        self.step_cartridge();
    }

    pub(super) fn key(&mut self, code: KeyCode, text: Option<char>, down: bool) {
        self.touch.cancel(&mut self.player);
        self.player.key(code, text, down);
        self.sync();
    }

    /// Whether a key was for the app itself.
    pub(super) fn ui_key(
        &mut self,
        physical: PhysicalKey,
        logical: &Key,
        down: bool,
        repeat: bool,
    ) -> bool {
        let ui = &mut self.player.ui;
        if self.pages.is_open() && !ui.has_menu() && ui.setup.is_none() {
            if is_back(physical, logical) {
                if down && !repeat {
                    self.pages.close(ui);
                    self.player.redraw();
                }
                return true;
            }
            // The page's own.
            if self.pages.has_ssh()
                && let PhysicalKey::Code(KeyCode::ArrowLeft | KeyCode::ArrowRight) = physical
            {
                return false;
            }
        }
        self.player.ui_key(physical, logical, down, repeat)
    }
}
