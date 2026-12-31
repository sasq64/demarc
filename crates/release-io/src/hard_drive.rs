//! The hard drive of an Amiga that is started without a release.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::Path;

use anyhow::{Context, Result};

const BLOCK: usize = 512;
const HEADS: u32 = 16;
const SECTORS: u32 = 32;
const CYLINDERS: u32 = 400;
/// The first is for the partition table.
const FIRST: u32 = 1;
const PARTITION: u64 = (FIRST * HEADS * SECTORS) as u64 * BLOCK as u64;
/// What the drive says it is, and how we know our own.
const VENDOR: &[u8; 8] = b"DEMARC  ";
const VENDOR_AT: usize = 40;
/// Of the partition's blocks, for booting.
const RESERVED: u32 = 2;
const FLAGS_AT: usize = 5;
const BOOTABLE: u32 = 1;
const END: u32 = u32::MAX;

type Block = [u32; BLOCK / 4];

/// Make the drive at `path` if there is none, with one partition that is not formatted, and say whether it is
/// bootable. Kickstart only waits for a floppy when nothing is, so without anything to boot that is for a start
/// with a floppy: Workbench's installer looks for a bootable drive.
pub fn prepare(path: &Path, has_floppy: bool) -> Result<bool> {
    let text = || format!("The Amiga's hard drive {}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(text)?;
    }
    match File::create_new(path) {
        Ok(mut file) => create(&mut file).with_context(text)?,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e).with_context(text),
    }
    update(path, has_floppy).with_context(text)
}

fn create(file: &mut File) -> Result<()> {
    file.set_len(CYLINDERS as u64 * PARTITION)?;
    let mut disk: Block = [0; BLOCK / 4];
    let id = |id: &[u8; 4]| u32::from_be_bytes(*id);
    // `RigidDiskBlock` and `PartitionBlock` of devices/hardblocks.h, by long.
    disk[0] = id(b"RDSK");
    disk[1] = 64;
    disk[3] = 7;
    disk[4] = BLOCK as u32;
    // The last drive, and it has a name.
    disk[5] = 0x17;
    disk[6..16].fill(END);
    disk[7] = 1;
    disk[16..21].copy_from_slice(&[CYLINDERS, SECTORS, HEADS, 1, CYLINDERS]);
    disk[24..27].copy_from_slice(&[CYLINDERS, CYLINDERS, 3]);
    disk[33] = FIRST * HEADS * SECTORS - 1;
    disk[34] = FIRST;
    disk[35] = CYLINDERS - 1;
    disk[36] = HEADS * SECTORS;
    disk[38] = 1;
    let name: Vec<u8> = [&VENDOR[..], b"HARD DRIVE      1.0 "].concat();
    put_bytes(&mut disk[VENDOR_AT..], &name);

    let mut partition: Block = [0; BLOCK / 4];
    partition[0] = id(b"PART");
    partition[1] = 64;
    partition[3] = 7;
    partition[4] = END;
    put_bytes(&mut partition[9..], b"\x03DH0\0\0\0\0");
    let environment = [
        16, 128, 0, HEADS, 1, SECTORS, RESERVED, 0, 0, FIRST, CYLINDERS - 1, 30, 0, 0x1fe00, 0x7fff_fffe, 0, id(b"DOS\x03"),
    ];
    partition[32..32 + environment.len()].copy_from_slice(&environment);
    write(file, 0, &mut disk)?;
    write(file, 1, &mut partition)
}

/// One that is not ours stays as it is.
fn update(path: &Path, has_floppy: bool) -> Result<bool> {
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    if file.metadata()?.len() < PARTITION + BLOCK as u64 {
        return Ok(true);
    }
    let disk = read(&mut file, 0)?;
    let mut partition = read(&mut file, BLOCK as u64)?;
    let ours = disk[0].to_be_bytes() == *b"RDSK"
        && disk[VENDOR_AT..VENDOR_AT + 2] == [*b"DEMA", *b"RC  "].map(u32::from_be_bytes)
        && partition[0].to_be_bytes() == *b"PART";
    if !ours || partition[41] != FIRST {
        return Ok(true);
    }
    let bootable = has_floppy || has_startup(&mut file)?;
    let flags = if bootable { partition[FLAGS_AT] | BOOTABLE } else { partition[FLAGS_AT] & !BOOTABLE };
    if flags != partition[FLAGS_AT] {
        partition[FLAGS_AT] = flags;
        write(&mut file, 1, &mut partition)?;
    }
    Ok(bootable)
}

/// Whether there is an `S` in its root directory.
fn has_startup(file: &mut File) -> Result<bool> {
    if !read(file, PARTITION)?[0].to_be_bytes().starts_with(b"DOS") {
        return Ok(false);
    }
    let blocks = (CYLINDERS - FIRST) * HEADS * SECTORS;
    let block = |no: u32| PARTITION + no as u64 * BLOCK as u64;
    let root = read(file, block((RESERVED + blocks - 1) / 2))?;
    // The hash of the name, which is its length and the characters.
    let mut entry = root[6 + (13 + u32::from(b'S')) as usize % 72];
    for _ in 0..blocks {
        if !(RESERVED..blocks).contains(&entry) {
            break;
        }
        let own = read(file, block(entry))?;
        if own[108].to_be_bytes()[..2].eq_ignore_ascii_case(b"\x01S") {
            return Ok(true);
        }
        entry = own[124];
    }
    Ok(false)
}

fn put_bytes(to: &mut [u32], bytes: &[u8]) {
    for (long, bytes) in to.iter_mut().zip(bytes.chunks_exact(4)) {
        *long = u32::from_be_bytes(bytes.try_into().unwrap());
    }
}

fn read(file: &mut File, at: u64) -> Result<Block> {
    let mut bytes = [0; BLOCK];
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(&mut bytes)?;
    let mut block = [0; BLOCK / 4];
    put_bytes(&mut block, &bytes);
    Ok(block)
}

/// With its checksum, that has the first 64 longs add up to 0.
fn write(file: &mut File, no: u64, block: &mut Block) -> Result<()> {
    block[2] = 0;
    block[2] = block[..64].iter().fold(0u32, |sum, long| sum.wrapping_add(*long)).wrapping_neg();
    let bytes: Vec<u8> = block.iter().flat_map(|long| long.to_be_bytes()).collect();
    file.seek(SeekFrom::Start(no * BLOCK as u64))?;
    file.write_all(&bytes)?;
    Ok(())
}

#[cfg(test)]
#[path = "tests/hard_drive_tests.rs"]
mod tests;
