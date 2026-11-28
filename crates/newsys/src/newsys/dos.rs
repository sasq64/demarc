use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use release_io::dos::{self, Accept, CORE_NAME_DOSBOX};

use super::{System, get_ext};
use crate::backend::Backend;
use crate::libloader;
use crate::retro_emu::RetroCoreThreaded;
use crate::system_dir;
use crate::workfile::WorkFile;

const CORE_NAME_86BOX: &str = "86box";

/// PC/DOS through 86Box or DOSBox.
///
/// Two very different ways of running a PC, picked by what the release is:
///
/// - An 86Box machine `.cfg` — the same file the desktop emulator writes and
///   takes on the command line — goes to 86Box. It names the machine, CPU,
///   video and sound cards and the disc images to mount, so it is the whole of
///   the configuration; the core has no machine picker.
/// - A bare DOS program (`.exe`, `.com`) goes to DOSBox Pure, which
///   brings its own DOS and mounts the directory the program sits in as C:.
///   Nothing else is needed, which is what most DOS releases arrive as.
///
/// A `.exe` with a `PE` image behind its DOS stub is a Windows program and
/// none of this business — see [`super::windows`], which reads the same header
/// from the other side.
///
/// A DOS release is often missing the extender it was linked against, since
/// that came with the compiler rather than the demo. `dos4gw=true` on an entry
/// says so: the release is copied somewhere writable and a `DOS4GW.EXE` is put
/// beside the program — see [`dos::prepare`].
///
/// No core ships BIOS ROMs — DOSBox needs none, and 86Box's are copyrighted, so
/// they must be placed under `<system dir>/86box/roms/` in that emulator's own
/// layout; `docs/86BOX.md` says what goes where. Everything the machine writes
/// — NVR, logs — goes under `<save dir>/`.
pub struct DosSystem {}

impl System for DosSystem {
    fn extensions(&self) -> &'static [&'static str] {
        dos::EXTENSIONS
    }

    fn can_load(&self, path: &Path) -> bool {
        dos::can_load(path, Accept::MachineConfigs)
    }

    fn load(&self, file: &mut WorkFile) -> Result<bool> {
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if super::windows::is_windows_bat(file) {
            return Ok(false);
        }
        dos::prepare(file, Accept::MachineConfigs)
    }

    fn default_meta(&self) -> HashMap<&str, &str> {
        dos::default_meta()
    }

    fn name(&self) -> &'static str {
        "MS/DOS"
    }

    fn create(&self, path: &WorkFile) -> Result<Box<dyn Backend + Send + Sync>> {
        let core = libloader::get_libretro(core_for(&path.path)).context("Could not load core")?;
        Ok(Box::new(RetroCoreThreaded::new(
            &core,
            system_dir(),
            Some(path),
            path.get_all_meta(),
            false,
        )?))
    }
}

/// Which core runs this file: a machine config goes to 86Box, anything else to
/// DOSBox and its own DOS.
fn core_for(path: &Path) -> &'static str {
    if get_ext(path) == "cfg" {
        CORE_NAME_86BOX
    } else {
        CORE_NAME_DOSBOX
    }
}

#[cfg(test)]
#[path = "tests/dos_tests.rs"]
mod tests;

/// Reading the emulated screen back as text.
///
/// A pixel hash would say the frame changed, not that the machine booted, and
/// it would go stale on any cosmetic change in 86Box. Decoding the text instead
/// lets the test assert on what the BIOS actually printed.
#[cfg(test)]
#[path = "tests/dos_screen.rs"]
mod screen;
