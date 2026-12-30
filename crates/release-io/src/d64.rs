//! C64 disk images: the directory of one, and both sides of a floppy in a `.dd64`.

use std::path::Path;

use anyhow::{Result, bail, ensure};

const SECTOR: usize = 256;
/// The sectors of an image with 35, 40 and 42 tracks. One with error info has a byte more for each.
const SECTORS: [usize; 3] = [683, 768, 802];

/// How many sectors an image of `size` bytes has.
fn sectors(size: usize) -> Option<usize> {
    SECTORS.into_iter().find(|&count| size == count * SECTOR || size == count * (SECTOR + 1))
}

/// The two D64 images in a `.dd64`.
pub fn split(data: &[u8]) -> Result<[&[u8]; 2]> {
    let (front, back) = data.split_at(data.len() / 2);
    ensure!(front.len() == back.len() && sectors(front.len()).is_some(), "not two D64 images of the same size");
    Ok([front, back])
}

/// A `.dd64` of two D64 images. When their sizes differ they lose their error info, and the shorter one gets empty tracks.
pub fn join(front: &[u8], back: &[u8]) -> Result<Vec<u8>> {
    let (Some(a), Some(b)) = (sectors(front.len()), sectors(back.len())) else {
        bail!("not a D64 image");
    };
    if front.len() == back.len() {
        return Ok([front, back].concat());
    }
    let size = a.max(b) * SECTOR;
    let mut both = front[..a * SECTOR].to_vec();
    both.resize(size, 0);
    both.extend_from_slice(&back[..b * SECTOR]);
    both.resize(2 * size, 0);
    Ok(both)
}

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
