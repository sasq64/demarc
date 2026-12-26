//! Reading the directory of a C64 disk image.

use std::path::Path;

use anyhow::{Result, bail};

const SECTOR: usize = 256;

fn sectors_in(track: usize) -> usize {
    match track {
        1..=17 => 21,
        18..=24 => 19,
        25..=30 => 18,
        _ => 17,
    }
}

fn offset(track: u8, sector: u8) -> Option<usize> {
    let track = track as usize;
    if !(1..=40).contains(&track) || sector as usize >= sectors_in(track) {
        return None;
    }
    let before: usize = (1..track).map(sectors_in).sum();
    Some((before + sector as usize) * SECTOR)
}

/// A file name as it can be typed: PETSCII outside plain ASCII becomes `?`.
fn name(raw: &[u8]) -> String {
    raw.iter()
        .take_while(|&&b| b != 0xa0)
        .map(|&b| match b {
            0x20..=0x5f => b as char,
            _ => '?',
        })
        .collect()
}

/// The names of the non-empty programs in the D64 image at `path`, in
/// directory order.
pub fn prg_names(path: &Path) -> Result<Vec<String>> {
    let data = std::fs::read(path)?;
    let mut names = vec![];
    let (mut track, mut sector) = (18, 1);
    let mut visited = vec![];
    while track != 0 {
        let Some(at) = offset(track, sector).filter(|at| at + SECTOR <= data.len()) else {
            bail!("Bad directory sector {track}/{sector} in {}", path.display());
        };
        if visited.contains(&at) {
            break;
        }
        visited.push(at);
        let block = &data[at..at + SECTOR];
        for entry in block.as_chunks::<32>().0 {
            // Directory art is empty PRGs.
            let blocks = u16::from_le_bytes([entry[30], entry[31]]);
            if entry[2] & 0x87 == 0x82 && blocks > 0 {
                names.push(name(&entry[5..21]));
            }
        }
        (track, sector) = (block[0], block[1]);
    }
    Ok(names)
}

#[cfg(test)]
#[path = "tests/d64_tests.rs"]
mod tests;
