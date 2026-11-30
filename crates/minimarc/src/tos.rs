//! The TOS images hatari boots: telling them from other files, and choosing
//! one for the machine a release runs on.

use std::path::{Path, PathBuf};

use anyhow::Result;
use release_io::atari_st;
use tracing::info;

use crate::roms::{MAX_ROM_SIZE, MissingRoms, RomKind, for_each_rom};

const GEM_MAGIC: u32 = 0x87654321;

/// The version of the TOS image `data` is, or `None` when it is not one.
fn tos_version(data: &[u8]) -> Option<u16> {
    let word = |at: usize| {
        Some(u16::from_be_bytes(
            data.get(at..at + 2)?.try_into().unwrap(),
        ))
    };
    let long = |at: usize| {
        Some(u32::from_be_bytes(
            data.get(at..at + 4)?.try_into().unwrap(),
        ))
    };
    let version = word(2)?;
    let base = long(8)?;
    let versions = match (base, data.len()) {
        (0xfc0000, 0x30000) => 0x100..0x105,
        (0xe00000, 0x40000) => 0x106..0x207,
        (0xe00000, 0x80000) => 0x300..0x405,
        _ => return None,
    };
    // `os_magic` points at the GEM memory usage block.
    let magic = long(usize::try_from(long(0x14)?.checked_sub(base)?).ok()?);
    (data[0] == 0x60 && versions.contains(&version) && magic == Some(GEM_MAGIC)).then_some(version)
}

/// The TOS versions that run on `machine`, best first. hatari switches to
/// another machine for a TOS that does not run on the one asked for.
fn versions_for(machine: &str) -> &'static [u16] {
    match machine {
        "falcon" => &[0x404, 0x402, 0x401, 0x400],
        "tt" => &[0x306, 0x305, 0x301],
        "ste" => &[0x206, 0x162, 0x205, 0x106],
        // The last two make it an STE, which plays much of what an ST does.
        _ => &[0x104, 0x102, 0x206, 0x100, 0x205, 0x162, 0x106],
    }
}

fn file_version(path: &Path) -> Option<u16> {
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_ROM_SIZE {
        return None;
    }
    tos_version(&std::fs::read(path).ok()?)
}

/// The TOS images in `dir`, by version.
fn images_in(dir: &Path) -> Vec<(u16, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter_map(|p| Some((file_version(&p)?, p)))
        .collect()
}

/// Copy the TOS versions `dest` lacks out of `from`. Returns how many.
pub fn import_tos(from: &Path, dest: &Path) -> Result<usize> {
    let mut have: Vec<u16> = images_in(dest).into_iter().map(|(v, _)| v).collect();
    let mut written = 0;
    for_each_rom(from, |data, source| {
        if let Some(version) = tos_version(data)
            && !have.contains(&version)
        {
            std::fs::create_dir_all(dest)?;
            std::fs::write(dest.join(format!("tos{version:03x}.img")), data)?;
            info!("Installed TOS {version:03x} from {source:?}");
            have.push(version);
            written += 1;
        }
        Ok(())
    })?;
    Ok(written)
}

/// Every TOS image there is; on the desktop that includes demarc's.
fn installed() -> Vec<(u16, PathBuf)> {
    let mut images = images_in(&atari_st::tos_dir());
    let main = retro_core::system_dir().join("tos.img");
    images.extend(file_version(&main).map(|v| (v, main)));
    images
}

fn pick_image(images: &[(u16, PathBuf)], machine: &str) -> Result<PathBuf, MissingRoms> {
    let found = versions_for(machine)
        .iter()
        .find_map(|v| images.iter().find(|(version, _)| version == v));
    if let Some((_, path)) = found {
        return Ok(path.clone());
    }
    let names = match machine {
        "falcon" => "4.04 (Falcon)",
        "tt" => "3.06 (TT)",
        "ste" => "2.06 or 1.62 (STE)",
        _ => "1.04 or 2.06 (ST)",
    };
    Err(MissingRoms {
        kind: RomKind::Tos,
        names: names.into(),
    })
}

/// Fail when there is no TOS for `machine`, after importing the user's.
pub fn check_tos(machine: &str) -> Result<()> {
    if let Err(e) = RomKind::Tos.import() {
        tracing::warn!("Could not import TOS: {e:#}");
    }
    pick_image(&installed(), machine)?;
    Ok(())
}

/// The system dir to boot `machine` from.
pub fn system_dir(machine: &str) -> Result<PathBuf> {
    let image = pick_image(&installed(), machine)?;
    info!("TOS: {image:?}");
    atari_st::machine_system_dir(if machine.is_empty() { "st" } else { machine }, &image)
}

#[cfg(test)]
#[path = "tests/tos_tests.rs"]
mod tests;
