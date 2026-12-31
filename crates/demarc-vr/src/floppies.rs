//! Releases put on floppies, for the room.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use anyhow::Result;
use database::emu_file::EmuFile;
use release_io::workfile::WorkFile;

use crate::disks::Disk;
use crate::load::{db_overrides, download, release_meta};
use crate::platform::Platform;

/// What was made at once.
#[derive(Default)]
pub(super) struct Batch {
    pub(super) disks: Vec<Disk>,
    /// `Disk::id` of the releases with floppies that were there already.
    pub(super) there: Vec<String>,
    pub(super) message: Option<String>,
}

pub(super) struct Floppies {
    tx: Sender<Result<Batch>>,
    rx: Receiver<Result<Batch>>,
}

impl Floppies {
    pub(super) fn new() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx }
    }

    /// Download `file` and keep it on floppies.
    pub(super) fn create(&self, file: EmuFile) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(create(file).map(|disks| Batch { disks, ..Default::default() }));
        });
    }

    /// Keep what the user picked on floppies.
    pub(super) fn import(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::import::import(&crate::roms::import_dir(), &crate::paths::local_dir()));
        });
    }

    /// What one of those made.
    pub(super) fn poll(&self) -> Option<Result<Batch>> {
        self.rx.try_recv().ok()
    }
}

fn create(file: EmuFile) -> Result<Vec<Disk>> {
    let over = file.demo_id().and_then(|id| db_overrides().get(&id));
    let meta = release_meta(&file, over);
    let (work, _, path) = download(file.path.clone(), Platform::of(&file), &meta, over)?;
    // What is done to the files in it is done again when it is loaded.
    let changed = over.is_some_and(|o| o.boot_file.is_some() || !o.patches.is_empty());
    let images = if changed { Vec::new() } else { disk_images(&work)? };
    crate::disks::save(&file, &path, &images)
}

/// The disk images an emulator gets with `work`.
fn disk_images(work: &WorkFile) -> Result<Vec<PathBuf>> {
    if work.path.extension().is_some_and(|e| e == "m3u") {
        let files = release_io::m3u::M3u::from_file(&work.path)?.files;
        return Ok(files.iter().map(|file| work.path.with_file_name(file)).collect());
    }
    Ok(Some(work.path.clone()).filter(|path| crate::files::is_image(path)).into_iter().collect())
}

#[cfg(test)]
#[path = "tests/floppies_tests.rs"]
mod tests;
