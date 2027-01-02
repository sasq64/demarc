//! The directories of the Local folder, each of them a place in the VR room, and moving files between them.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::files::{self, is_document, is_image};

/// Books, and in directories of their own the magazines of the holders.
const BOOK_CASE: &str = "BookCase";
/// In directories of their own the floppies of the boxes.
const SHELF: &str = "Shelf";
/// What the nightstand has.
pub const NIGHT_STAND: &str = "NightStand";
/// What was thrown in the bin, until that is emptied.
const TRASH: &str = "Trash";
/// How many drawers the desk has, and the nightstand.
const DRAWERS: usize = 3;

/// Where things lie by themselves. The drawers are those of `room::Shapes::drawers`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Desk,
    NightStand,
    Drawer(usize),
}

impl Place {
    pub fn all() -> impl Iterator<Item = Self> {
        [Self::Desk, Self::NightStand].into_iter().chain((0..2 * DRAWERS).map(Self::Drawer))
    }

    pub fn dir(self, local: &Path) -> PathBuf {
        match self {
            Self::Desk => local.join("Desk"),
            Self::NightStand => local.join(NIGHT_STAND),
            Self::Drawer(i) => {
                let owner = if i < DRAWERS { Self::Desk } else { Self::NightStand };
                owner.dir(local).join(format!("Drawer{}", i % DRAWERS + 1))
            }
        }
    }

    /// The one that has the directory `dir`.
    pub fn of(local: &Path, dir: &Path) -> Option<Self> {
        Self::all().find(|place| place.dir(local) == dir)
    }
}

pub fn book_case(local: &Path) -> PathBuf {
    local.join(BOOK_CASE)
}

pub fn shelf(local: &Path) -> PathBuf {
    local.join(SHELF)
}

pub fn trash(local: &Path) -> PathBuf {
    local.join(TRASH)
}

/// A number for the directory `dir` of a holder or a box, by its path in `parent`.
pub fn hash(parent: &Path, dir: &Path) -> u32 {
    crc32fast::hash(dir.strip_prefix(parent).unwrap_or(dir).as_os_str().as_encoded_bytes())
}

/// Delete the directories from `dir` up to `parent` that have nothing in them.
pub fn prune(parent: &Path, dir: &Path) {
    let groups = dir.ancestors().take_while(|dir| *dir != parent && dir.starts_with(parent));
    for group in groups {
        if std::fs::remove_dir(group).is_err() {
            return;
        }
    }
}

/// Move the directory `dir` into `to`, under a name that nothing there has. Its new path.
pub fn move_dir(dir: &Path, to: &Path) -> Result<PathBuf> {
    let name = dir.file_name().context("no name")?.to_string_lossy();
    std::fs::create_dir_all(to)?;
    let names = (1..100).map(|i| if i == 1 { name.to_string() } else { format!("{name} ({i})") });
    let free = names.map(|name| to.join(name)).find(|path| !path.exists());
    let free = free.with_context(|| format!("{} is there already", dir.display()))?;
    std::fs::rename(dir, &free).with_context(|| format!("Could not move {}", dir.display()))?;
    Ok(free)
}

/// Delete all that is in the trash.
pub fn empty_trash(local: &Path) -> Result<()> {
    let trash = trash(local);
    if trash.exists() {
        std::fs::remove_dir_all(&trash).with_context(|| format!("Could not empty {}", trash.display()))?;
    }
    Ok(())
}

/// Make the directories that are not there yet.
pub fn create(local: &Path) {
    for dir in Place::all().map(|place| place.dir(local)).chain([book_case(local), shelf(local)]) {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            tracing::warn!("{}: {e}", dir.display());
        }
    }
}

/// A thing of its own, and not about another.
fn is_thing(path: &Path) -> bool {
    is_document(path) || is_image(path)
}

/// Move `file` to `dir` with the others of its basename that are about it, or copies of them when
/// they are also about one that stays. Its new path.
pub fn move_to(file: &Path, dir: &Path) -> Result<PathBuf> {
    let from = file.parent().context("no directory")?;
    if from == dir {
        return Ok(file.to_owned());
    }
    ensure!(file.is_file(), "{} is gone", file.display());
    std::fs::create_dir_all(dir)?;
    let stem = file.file_stem().context("no name")?;
    let others = files::visible(from).into_iter().filter(|path| path != file && path.file_stem() == Some(stem));
    let (things, about): (Vec<_>, Vec<_>) = others.partition(|path| is_thing(path));
    let stem = stem.to_string_lossy();
    let there = files::visible(dir);
    let mut names = (1..100).map(|i| if i == 1 { stem.to_string() } else { format!("{stem} ({i})") });
    let renamed = |path: &Path, stem: &str| match path.extension() {
        Some(extension) => dir.join(format!("{stem}.{}", extension.to_string_lossy())),
        None => dir.join(stem),
    };
    // Shared storage on Android does not tell upper case from lower.
    let lower = |path: &Path| path.to_string_lossy().to_lowercase();
    let is_free = |stem: &String| {
        let of_stem = |path: &&PathBuf| path.file_stem().is_some_and(|own| lower(own.as_ref()) == stem.to_lowercase());
        let (things, others): (Vec<_>, Vec<_>) = there.iter().filter(of_stem).partition(|path| is_thing(path));
        if things.is_empty() && others.is_empty() {
            return true;
        }
        // It can share what is about both.
        let is_same = |own: &PathBuf| {
            let is_it = |path: &&&PathBuf| lower(path) == lower(&renamed(own, stem));
            others.iter().find(is_it).is_some_and(|path| std::fs::read(path).ok() == std::fs::read(own).ok())
        };
        let own = lower(&renamed(file, stem));
        things.iter().all(|path| lower(path) != own) && about.len() == others.len() && about.iter().all(is_same)
    };
    let stem = names.find(is_free).with_context(|| format!("{} is there already", file.display()))?;
    let to = renamed(file, &stem);
    let new = about.iter().map(|path| (path, renamed(path, &stem))).filter(|(_, to)| !to.exists());
    let new: Vec<_> = new.collect();
    let copied = new.iter().try_for_each(|(path, to)| std::fs::copy(path, to).map(|_| ()));
    if let Err(e) = copied.and_then(|()| std::fs::rename(file, &to)) {
        for (_, to) in new {
            let _ = std::fs::remove_file(to);
        }
        return Err(e).with_context(|| format!("Could not move {}", file.display()));
    }
    if things.is_empty() {
        for path in about {
            if let Err(e) = std::fs::remove_file(&path) {
                tracing::warn!("{}: {e}", path.display());
            }
        }
    }
    Ok(to)
}

#[cfg(test)]
#[path = "tests/places_tests.rs"]
mod tests;
