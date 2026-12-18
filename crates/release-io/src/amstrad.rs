//! Finding the disks to start in an Amstrad CPC release.

use std::collections::HashMap;

use anyhow::Result;

use crate::release::{collect_disk_images, walk_dir};
use crate::workfile::WorkFile;

pub const CORE_NAME_CAP32: &str = "cap32";

/// Point `file` at the disks to load. False when there are none.
pub fn prepare(file: &mut WorkFile) -> Result<bool> {
    let mut images = vec![];
    walk_dir(&file.path.clone(), 4, |path, ext, _| {
        if ext == "dsk" {
            images.push(path.to_owned());
        }
        Ok(())
    })?;
    if images.is_empty() {
        return Ok(false);
    }
    collect_disk_images(file, &mut images)?;
    Ok(true)
}

pub fn default_meta() -> HashMap<&'static str, &'static str> {
    [("cap32_statusbar", "disabled")].into()
}

#[cfg(test)]
#[path = "tests/amstrad_tests.rs"]
mod tests;
