//! Releases put on floppies for the VR room: each has a directory with its download and what
//! its floppies look like.

use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result, ensure};
use database::emu_file::{EmuFile, FileSource, GameInfo, Meta};
use release_io::leak;
use serde::{Deserialize, Serialize};

const INFO: &str = "disks.json";
const DOWNLOAD: &str = "download";

static DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

pub struct DiskSet {
    /// Of its directory.
    pub name: String,
    /// The release, with its path in that directory.
    pub file: EmuFile,
    /// How many disk images it has, at least one.
    pub images: u32,
    /// Picks the colours and the like.
    pub look: u32,
    /// The first disk image of each floppy that was destroyed.
    pub gone: Vec<u32>,
}

#[derive(Serialize, Deserialize)]
struct Info {
    images: u32,
    look: u32,
    #[serde(default)]
    gone: Vec<u32>,
    title: String,
    group: String,
    platforms: Vec<String>,
    categories: Vec<String>,
    meta: BTreeMap<String, String>,
}

/// What the directory for `file` is called.
pub fn name(file: &EmuFile) -> String {
    let release = match file.demo_id() {
        Some(id) => format!("{}-{}", id.db, id.id),
        None => format!("{:?}", file.path),
    };
    let key = format!("{release} {}", file.get_meta(release_io::ARCHIVE_FILE));
    let title = file.game_info.title.chars().take(40);
    let title: String = title
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    format!("{title}-{:08x}", crc32fast::hash(key.as_bytes()))
}

/// Keep `download`, a file or a directory, which has `images` of `file`.
pub fn save(file: &EmuFile, download: &Path, images: u32) -> Result<DiskSet> {
    save_in(DIR.get().context("No directory for disks")?, file, download, images)
}

fn save_in(root: &Path, file: &EmuFile, download: &Path, images: u32) -> Result<DiskSet> {
    let name = name(file);
    if let Ok(set) = read(root, &name) {
        return Ok(set);
    }
    std::fs::create_dir_all(root)?;
    let dir = tempfile::Builder::new().prefix(".new-").tempdir_in(root)?;
    let to = dir.path().join(DOWNLOAD);
    std::fs::create_dir(&to)?;
    let from = if download.is_dir() { Some(download) } else { download.parent() };
    let from = from.context("a download without a directory")?;
    for path in crate::load::files_in(download) {
        let to = to.join(path.strip_prefix(from)?);
        std::fs::create_dir_all(to.parent().unwrap_or(&to))?;
        // `fs::copy` would set permissions, which Android's shared storage may refuse.
        std::fs::write(&to, std::fs::read(&path)?)?;
    }
    let texts = |all: &[&str]| all.iter().map(|&s| s.to_owned()).collect();
    let info = Info {
        images: images.max(1),
        look: RandomState::new().build_hasher().finish() as u32,
        gone: Vec::new(),
        title: file.game_info.title.to_owned(),
        group: file.game_info.group.to_owned(),
        platforms: texts(&file.platforms),
        categories: texts(&file.categories),
        meta: file.meta.iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect(),
    };
    std::fs::write(dir.path().join(INFO), serde_json::to_vec_pretty(&info)?)?;
    std::fs::rename(dir.path(), root.join(&name)).with_context(|| format!("Could not keep {name}"))?;
    read(root, &name)
}

fn read(root: &Path, name: &str) -> Result<DiskSet> {
    let dir = root.join(name);
    let info: Info = serde_json::from_slice(&std::fs::read(dir.join(INFO))?)?;
    let download = dir.join(DOWNLOAD);
    let files = std::fs::read_dir(&download)?.collect::<Result<Vec<_>, _>>()?;
    ensure!(!files.is_empty(), "nothing in {}", download.display());
    let path = match files.as_slice() {
        [one] => one.path(),
        _ => download,
    };
    let texts = |all: Vec<String>| all.into_iter().map(leak).collect::<Box<[_]>>();
    let categories = texts(info.categories);
    let meta: Meta = info.meta.into_iter().map(|(k, v)| (leak(k), leak(v))).collect();
    let game_info = GameInfo {
        title: leak(info.title),
        group: leak(info.group),
        ..GameInfo::new(&meta, &categories)
    };
    Ok(DiskSet {
        name: name.to_owned(),
        file: EmuFile {
            path: FileSource::Path(path),
            meta,
            game_info,
            platforms: texts(info.platforms),
            categories,
        },
        images: info.images,
        look: info.look,
        gone: info.gone,
    })
}

/// All that are kept, by name.
pub fn all() -> Vec<DiskSet> {
    DIR.get().map(|root| all_in(root)).unwrap_or_default()
}

fn all_in(root: &Path) -> Vec<DiskSet> {
    let Ok(dirs) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let names = dirs.flatten().filter_map(|dir| dir.file_name().into_string().ok());
    let mut names: Vec<_> = names.filter(|name| !name.starts_with('.')).collect();
    names.sort();
    let sets = names.iter().filter_map(|name| {
        read(root, name).map_err(|e| tracing::warn!("No disks from {name}: {e:#}")).ok()
    });
    sets.collect()
}

/// Delete a set.
pub fn remove(name: &str) {
    if let Some(root) = DIR.get()
        && let Err(e) = std::fs::remove_dir_all(root.join(name))
    {
        tracing::warn!("{name}: {e}");
    }
}

/// The floppy of a set whose first disk image is `first` is not there again.
pub fn destroy(name: &str, first: u32) -> Result<()> {
    change_gone(DIR.get().context("No directory for disks")?, name, |gone| gone.push(first))
}

/// A set with all of its floppies again.
pub fn restore(name: &str) -> Result<DiskSet> {
    let root = DIR.get().context("No directory for disks")?;
    change_gone(root, name, Vec::clear)?;
    read(root, name)
}

fn change_gone(root: &Path, name: &str, change: impl FnOnce(&mut Vec<u32>)) -> Result<()> {
    let file = root.join(name).join(INFO);
    let mut info: Info = serde_json::from_slice(&std::fs::read(&file)?)?;
    change(&mut info.gone);
    let new = file.with_extension("new");
    std::fs::write(&new, serde_json::to_vec_pretty(&info)?)?;
    Ok(std::fs::rename(new, file)?)
}

#[cfg(test)]
#[path = "tests/disks_tests.rs"]
mod tests;
