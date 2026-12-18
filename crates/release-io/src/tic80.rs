//! Finding the cartridge in a TIC-80 release.

use anyhow::Result;

use crate::release::walk_dir_find;
use crate::workfile::WorkFile;

pub const CORE_NAME_TIC80: &str = "tic80";
pub const EXTENSIONS: [&str; 2] = ["tic", "tic80"];

/// Point `file` at the cartridge to load. False when there is none.
pub fn prepare(file: &mut WorkFile) -> Result<bool> {
    let found = walk_dir_find(&file.path.clone(), 0, |path, ext, _| {
        Ok(EXTENSIONS.contains(&ext).then(|| path.to_owned()))
    })?;
    let Some(path) = found else {
        return Ok(false);
    };
    file.path = path;
    Ok(true)
}

#[cfg(test)]
#[path = "tests/tic80_tests.rs"]
mod tests;
