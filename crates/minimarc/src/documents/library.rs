//! The `Books` directory of the Local folder: what is in the bookcase and on the desk.

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, ensure};
use toml::{Table, Value};

use super::{Container, Look, files};

const BOOKS: &str = "Books";
/// The directory in it with what lies on the desk.
const DESK: &str = "Desk";
/// What a directory has for all of its files.
const LAYOUT: &str = "layout.toml";

/// Where the books are, seen from the Local folder.
pub fn books(local: &Path) -> PathBuf {
    local.join(BOOKS)
}

pub fn desk(books: &Path) -> PathBuf {
    books.join(DESK)
}

/// A directory of magazines.
pub struct Holder {
    pub dir: PathBuf,
    pub label: String,
    /// sRGB.
    pub color: Option<[u8; 3]>,
}

/// The directories in `books` that are holders, by name.
pub fn holders(books: &Path) -> Vec<Holder> {
    let dirs = std::fs::read_dir(books).into_iter().flatten().flatten().map(|file| file.path());
    let mut dirs: Vec<_> = dirs.filter(|path| path.is_dir() && is_holder(books, path)).collect();
    dirs.sort();
    dirs.into_iter()
        .map(|dir| {
            let look = Look::of(read(&dir.join(LAYOUT)), &dir.join(LAYOUT));
            let Container { label, color } = look.container;
            let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let color = color.and_then(|text| super::spine::color(&text).ok());
            Holder { label: label.unwrap_or(name), color: color.map(|c| [c.0[0], c.0[1], c.0[2]]), dir }
        })
        .collect()
}

fn is_holder(books: &Path, dir: &Path) -> bool {
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    dir.parent() == Some(books) && name != DESK && !name.starts_with('.')
}

/// The PDFs and comics in `dir`, by name.
pub fn documents(dir: &Path) -> Vec<PathBuf> {
    files(dir)
}

fn read(path: &Path) -> Table {
    let Ok(text) = std::fs::read_to_string(path) else { return Table::new() };
    text.parse().unwrap_or_else(|e| {
        tracing::warn!("{}: {e}", path.display());
        Table::new()
    })
}

/// What `dir` says of its files.
fn shared(dir: &Path) -> Table {
    let mut table = read(&dir.join(LAYOUT));
    table.remove("container");
    table
}

/// `over` on top of `under`, key by key.
fn merged(mut under: Table, over: Table) -> Table {
    for (key, value) in over {
        match (under.remove(&key), value) {
            (Some(Value::Table(a)), Value::Table(b)) => under.insert(key, Value::Table(merged(a, b))),
            (_, value) => under.insert(key, value),
        };
    }
    under
}

/// What the files beside `pdf` say about it: its own, over that of its directory.
pub(super) fn look(pdf: &Path) -> Look {
    let own = pdf.with_extension("toml");
    let dir = pdf.parent().unwrap_or(Path::new(""));
    let table = if own.ends_with(LAYOUT) { shared(dir) } else { merged(shared(dir), read(&own)) };
    Look::of(table, &own)
}

/// `path` without its `..`, where they can be left out.
fn plain(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        let has_name = matches!(plain.components().next_back(), Some(Component::Normal(_)));
        if part == Component::ParentDir && has_name {
            plain.pop();
        } else if part != Component::CurDir {
            plain.push(part);
        }
    }
    plain
}

/// How to get to `file` from `dir`.
fn from_dir(file: &Path, dir: &Path) -> PathBuf {
    let (file, dir) = (plain(file), plain(dir));
    let same = file.components().zip(dir.components()).take_while(|(a, b)| a == b).count();
    let up = dir.components().skip(same).map(|_| Component::ParentDir);
    up.chain(file.components().skip(same)).collect()
}

/// A path in `dir` for `pdf` that neither it nor its `.toml` takes from another.
fn free_name(pdf: &Path, dir: &Path) -> Result<PathBuf> {
    let stem = pdf.file_stem().context("no name")?.to_string_lossy();
    let extension = pdf.extension().unwrap_or_default().to_string_lossy();
    let names = (1..100).map(|i| if i == 1 { stem.to_string() } else { format!("{stem} ({i})") });
    let mut paths = names.map(|name| dir.join(format!("{name}.{extension}")));
    let is_free = |path: &PathBuf| {
        let own = path.with_extension("toml");
        !path.exists() && !own.exists() && !own.ends_with(LAYOUT)
    };
    paths.find(is_free).with_context(|| format!("{} is there already", pdf.display()))
}

/// Move `pdf` to `dir`, one of those in `books` or that itself, where it is to look as it does now.
/// Its new path.
pub fn move_to(books: &Path, pdf: &Path, dir: &Path) -> Result<PathBuf> {
    let from = pdf.parent().context("no directory")?;
    if from == dir {
        return Ok(pdf.to_owned());
    }
    ensure!(pdf.is_file(), "{} is gone", pdf.display());
    std::fs::create_dir_all(dir)?;
    let to = free_name(pdf, dir)?;
    let (old, new) = (pdf.with_extension("toml"), to.with_extension("toml"));
    let is_shared = old.ends_with(LAYOUT);
    let own = if is_shared { Table::new() } else { read(&old) };
    let mut look = merged(shared(from), own.clone());
    // One in a holder is a magazine without a word about it.
    let magazine = Value::Boolean(true);
    if is_holder(books, from) && !look.contains_key("magazine") {
        look.insert("magazine".into(), magazine.clone());
    }
    if is_holder(books, dir) && look.get("magazine") == Some(&magazine) {
        look.remove("magazine");
    }
    if let Some(Value::Table(spine)) = look.get_mut("spine")
        && let Some(Value::String(font)) = spine.get_mut("font")
    {
        *font = from_dir(&from.join(&*font), dir).to_string_lossy().into_owned();
    }
    let written = if look.is_empty() || look == shared(dir) {
        false
    } else if look == own {
        // With its comments.
        std::fs::write(&new, std::fs::read(&old)?)?;
        true
    } else {
        std::fs::write(&new, toml::to_string(&look)?)?;
        true
    };
    if let Err(e) = std::fs::rename(pdf, &to) {
        if written {
            let _ = std::fs::remove_file(&new);
        }
        return Err(e).with_context(|| format!("Could not move {}", pdf.display()));
    }
    // Not one that could not be read.
    if !is_shared && old.exists() && (!own.is_empty() || std::fs::read(&old).is_ok_and(|text| text.trim_ascii().is_empty())) {
        let _ = std::fs::remove_file(&old);
    }
    Ok(to)
}

#[cfg(test)]
#[path = "../tests/library_tests.rs"]
mod tests;
