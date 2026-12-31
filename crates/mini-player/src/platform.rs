//! What each machine needs, from its core to its key bar.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Result;
use database::emu_file::EmuFile;
use release_io::workfile::WorkFile;
use release_io::{amiga, amstrad, atari_st, atari_xl, c64, dos, spectrum, tic80};
use retro_core::libretro::{RETROK_RETURN, RETROK_SPACE, retro_key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    C64,
    Amiga,
    Dos,
    AtariSt,
    AtariXl,
    Spectrum,
    Cpc,
    Tic80,
    /// A picture, shown without a core.
    Picture,
    /// A module, played by the tracker core named.
    Tracker(&'static str),
}

const DOS_PLATFORM: &str = "MS-Dos";
pub const FALCON_PLATFORM: &str = "Atari Falcon";
const ATARI_PLATFORMS: [&str; 2] = ["Atari ST", FALCON_PLATFORM];
const ATARI_XL_PLATFORM: &str = "Atari XL";
const SPECTRUM_PLATFORM: &str = "ZX Spectrum";
const CPC_PLATFORM: &str = "Amstrad CPC";
const TIC80_PLATFORM: &str = "Tic-80";
pub const PROTRACKER_CORE: &str = "pt2clone";
pub const FASTTRACKER_CORE: &str = "ft2clone";

/// The first row of the key bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyBar {
    C64,
    /// With the mouse's buttons.
    Mouse,
    Dos,
    Spectrum,
    AtariXl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medium {
    Floppy525,
    Floppy35,
    Cassette,
}

pub struct PlatformInfo {
    pub core: &'static str,
    pub system_dir: fn(&WorkFile) -> Result<PathBuf>,
    /// What the release does not say.
    pub default_meta: fn() -> HashMap<&'static str, &'static str>,
    pub key_bar: KeyBar,
    /// The key that types a character, and whether it needs shift.
    pub typing: fn(char) -> Option<(retro_key, bool)>,
    /// What a tap presses with the key bar locked. None is the mouse's left button.
    pub tap: Option<retro_key>,
    pub medium: Medium,
    /// A pinch fills the screen, and does not cut the borders off.
    pub plain_zoom: bool,
    /// Its programs change the frame rate.
    pub changes_fps: bool,
}

fn system_dir(_: &WorkFile) -> Result<PathBuf> {
    Ok(retro_core::system_dir().to_owned())
}

const C64: PlatformInfo = PlatformInfo {
    core: "vice_x64sc",
    system_dir,
    default_meta: HashMap::new,
    key_bar: KeyBar::C64,
    typing: c64::char_key,
    tap: Some(RETROK_SPACE),
    medium: Medium::Floppy525,
    plain_zoom: false,
    changes_fps: false,
};

const TRACKER: PlatformInfo =
    PlatformInfo { tap: Some(RETROK_RETURN), medium: Medium::Floppy35, ..C64 };

const DOS: PlatformInfo = PlatformInfo {
    core: dos::CORE_NAME_DOSBOX,
    // dosbox-pure searches all of it for sound fonts and ROMs.
    system_dir: |_| Ok(retro_core::system_dir().join("dos")),
    default_meta: dos::default_meta,
    key_bar: KeyBar::Dos,
    typing: dos::char_key,
    tap: Some(RETROK_RETURN),
    medium: Medium::Floppy35,
    plain_zoom: true,
    changes_fps: true,
};

impl Platform {
    pub fn of(file: &EmuFile) -> Self {
        let is = |cats: &[&str]| file.categories.iter().any(|c| cats.contains(c));
        if file.platforms.contains(&"C64") {
            Platform::C64
        } else if is(&["Music", "Tracked Music"]) {
            // Settled once the module is unpacked, see `unpack_for`.
            Platform::Tracker(PROTRACKER_CORE)
        } else if is(&["Graphics"]) {
            Platform::Picture
        } else if amiga_platform(file).is_some() {
            Platform::Amiga
        } else if file.platforms.contains(&DOS_PLATFORM) {
            Platform::Dos
        } else if atari_platform(file).is_some() {
            Platform::AtariSt
        } else if file.platforms.contains(&SPECTRUM_PLATFORM) {
            Platform::Spectrum
        } else if file.platforms.contains(&ATARI_XL_PLATFORM) {
            Platform::AtariXl
        } else if file.platforms.contains(&CPC_PLATFORM) {
            Platform::Cpc
        } else if file.platforms.contains(&TIC80_PLATFORM) {
            Platform::Tic80
        } else {
            Platform::C64
        }
    }

    pub fn info(self) -> PlatformInfo {
        match self {
            Platform::C64 => C64,
            Platform::Amiga => PlatformInfo {
                core: amiga::CORE_NAME_AMIBERRY,
                system_dir: |_| Ok(amiga::amiga_system_dir()),
                default_meta: amiga::default_meta,
                key_bar: KeyBar::Mouse,
                tap: None,
                medium: Medium::Floppy35,
                plain_zoom: true,
                ..C64
            },
            Platform::Dos => DOS,
            Platform::AtariSt => PlatformInfo {
                core: atari_st::CORE_NAME_HATARI,
                system_dir: |work| crate::tos::system_dir(&machine(work)),
                default_meta: atari_st::default_meta,
                key_bar: KeyBar::Mouse,
                tap: None,
                ..DOS
            },
            Platform::AtariXl => PlatformInfo {
                core: atari_xl::CORE_NAME_ATARIXL,
                system_dir,
                default_meta: atari_xl::default_meta,
                key_bar: KeyBar::AtariXl,
                medium: Medium::Floppy525,
                changes_fps: false,
                ..DOS
            },
            Platform::Spectrum => PlatformInfo {
                core: spectrum::CORE_NAME_FUSE,
                default_meta: spectrum::default_meta,
                key_bar: KeyBar::Spectrum,
                typing: spectrum::char_key,
                medium: Medium::Cassette,
                plain_zoom: true,
                ..C64
            },
            Platform::Cpc => PlatformInfo {
                core: amstrad::CORE_NAME_CAP32,
                system_dir,
                default_meta: amstrad::default_meta,
                medium: Medium::Floppy525,
                changes_fps: false,
                ..DOS
            },
            Platform::Tic80 => PlatformInfo {
                core: tic80::CORE_NAME_TIC80,
                system_dir,
                default_meta: HashMap::new,
                medium: Medium::Floppy525,
                changes_fps: false,
                ..DOS
            },
            Platform::Picture => TRACKER,
            Platform::Tracker(core) => PlatformInfo { core, ..TRACKER },
        }
    }

    /// What `file`, which is for this one, says it is for.
    pub fn name(self, file: &EmuFile) -> &'static str {
        match self {
            Platform::C64 => "C64",
            Platform::Dos => "MS-DOS",
            Platform::AtariSt => atari_platform(file).unwrap_or(""),
            Platform::AtariXl => ATARI_XL_PLATFORM,
            Platform::Spectrum => SPECTRUM_PLATFORM,
            Platform::Cpc => CPC_PLATFORM,
            Platform::Tic80 => "TIC-80",
            _ => amiga_platform(file).unwrap_or(""),
        }
    }
}

/// "Amiga" or "Amiga AGA", when that is what `file` is for.
fn amiga_platform(file: &EmuFile) -> Option<&'static str> {
    file.platforms
        .iter()
        .copied()
        .find(|p| p.starts_with("Amiga"))
}

/// "Atari ST" or "Atari Falcon", when that is what `file` is for.
pub fn atari_platform(file: &EmuFile) -> Option<&'static str> {
    ATARI_PLATFORMS
        .into_iter()
        .find(|p| file.platforms.contains(p))
}

/// The Atari `work` runs on.
pub fn machine(work: &WorkFile) -> String {
    work.get_meta_or("hatari_machinetype", "")
}
