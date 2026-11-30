//! Finding the tape or disk to start in a ZX Spectrum release.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use retro_core::libretro::retro_key;

use crate::release::walk_dir_find;
use crate::utils::get_ext;
use crate::workfile::WorkFile;

pub const CORE_NAME_FUSE: &str = "fuse";

pub const EXTENSIONS: &[&str] = &["tap", "scl", "trd"];

fn can_load(path: &Path) -> bool {
    EXTENSIONS.contains(&get_ext(path).as_str())
}

/// Point `file` at the tape or disk to load. False when there is none.
pub fn prepare(file: &mut WorkFile) -> Result<bool> {
    if !file.is_dir() {
        return Ok(can_load(file));
    }
    let found = walk_dir_find(file, 0, |path, _, _| {
        Ok(can_load(path).then(|| path.to_owned()))
    })?;
    let Some(path) = found else {
        return Ok(false);
    };
    file.path = path;
    Ok(true)
}

/// Fuse moves to a Scorpion by itself for a TR-DOS disk.
pub fn default_meta() -> HashMap<&'static str, &'static str> {
    [("fuse_machine", "Spectrum 128K")].into()
}

/// The key that types `c`, and whether caps shift has to be down.
pub fn char_key(c: char) -> Option<(retro_key, bool)> {
    match c {
        'a'..='z' | '0'..='9' => Some((c as retro_key, false)),
        'A'..='Z' => Some((c.to_ascii_lowercase() as retro_key, true)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "tests/spectrum_tests.rs"]
mod tests;
