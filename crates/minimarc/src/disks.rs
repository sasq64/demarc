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
/// What the name of a set from the Local folder starts with. `name` gives none a `_`.
const LOCAL: &str = "local_";
/// The directory in the Local folder with what goes on an Amiga's floppies.
const AMIGA: &str = "Amiga";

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
    /// The picture for each disk image's label, if there is one.
    pub labels: Vec<Option<PathBuf>>,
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
        labels: Vec::new(),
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

/// A set for each directory of disk images, and each loose one, in `Amiga` of the Local folder
/// `dir`. They stay there.
pub fn local(dir: &Path) -> Vec<DiskSet> {
    let mut paths: Vec<_> =
        std::fs::read_dir(dir.join(AMIGA)).into_iter().flatten().flatten().map(|e| e.path()).collect();
    paths.sort();
    paths.into_iter().filter_map(local_set).collect()
}

fn local_set(path: PathBuf) -> Option<DiskSet> {
    let is = |path: &Path, all: &[&str]| all.contains(&release_io::utils::get_ext(path).as_str());
    let is_hidden = |path: &Path| path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
    let files: Vec<_> = crate::load::files_in(&path).into_iter().filter(|f| !is_hidden(f)).collect();
    let mut images: Vec<_> = files.iter().filter(|f| is(f, &["adf", "dms"])).cloned().collect();
    if images.is_empty() || is_hidden(&path) {
        return None;
    }
    // As the emulator gets them.
    release_io::utils::sort_disks(&mut images);
    let labels: Vec<_> = files
        .iter()
        .filter(|f| path.is_dir() && is(f, &["jpg", "jpeg", "png"]))
        .filter_map(|f| Some((label_disk(&f.file_stem()?.to_string_lossy())?, f)))
        .collect();
    let label = |disk: usize| {
        let of = |wanted: Option<usize>| labels.iter().find(|(d, _)| *d == wanted);
        of(Some(disk)).or_else(|| of(None)).map(|(_, f)| (*f).clone())
    };
    let title = if path.is_dir() { path.file_name() } else { path.file_stem() }?;
    let title = title.to_string_lossy().into_owned();
    let mut file = EmuFile::new(leak(title), path);
    file.platforms = Box::new([AMIGA]);
    let name = format!("{LOCAL}{}", name(&file));
    tracing::info!("{} from the Local folder: {} disks", file.game_info.title, images.len());
    Some(DiskSet {
        look: crc32fast::hash(name.as_bytes()),
        name,
        file,
        images: images.len() as u32,
        gone: Vec::new(),
        labels: (1..=images.len()).map(label).collect(),
    })
}

/// Which disk the picture called `stem` is the label of, from 1: `label2` or `Label B`. None in it
/// is for all that have no other.
fn label_disk(stem: &str) -> Option<Option<usize>> {
    let stem = stem.to_lowercase();
    let (_, disk) = stem.split_once("label")?;
    let disk = disk.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    match disk.as_bytes() {
        [] => Some(None),
        [letter @ b'a'..=b'z'] => Some(Some((letter - b'a') as usize + 1)),
        _ => disk.parse().ok().map(Some),
    }
}

/// Delete a set. One from the Local folder is there again at the next start.
pub fn remove(name: &str) {
    if name.starts_with(LOCAL) {
        return;
    }
    if let Some(root) = DIR.get()
        && let Err(e) = std::fs::remove_dir_all(root.join(name))
    {
        tracing::warn!("{name}: {e}");
    }
}

/// The floppy of a set whose first disk image is `first` is not there again.
pub fn destroy(name: &str, first: u32) -> Result<()> {
    if name.starts_with(LOCAL) {
        return Ok(());
    }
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
