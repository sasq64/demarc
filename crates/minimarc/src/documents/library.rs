//! The `Books` directory of the Local folder: what is in the bookcase and on the desk.

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, ensure};
use toml::{Table, Value};

use super::{Container, Look, files, is_hidden};

const BOOKS: &str = "Books";
/// The directory in it with what lies on the desk.
const DESK: &str = "Desk";
/// What a directory has for all of its files.
const LAYOUT: &str = "layout.toml";
/// What `size` is for each disk box.
const SMALL: &str = "3.5";
const BIG: &str = "5.25";

/// Where the books are, seen from the Local folder.
pub fn books(local: &Path) -> PathBuf {
    local.join(BOOKS)
}

pub fn desk(books: &Path) -> PathBuf {
    books.join(DESK)
}

/// What a label has besides its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LabelType {
    #[default]
    Blank,
    /// Ruled, with a bar down its left side.
    Vertical,
    /// Ruled, with a bar along its top.
    Horizontal,
}

impl LabelType {
    pub const ALL: [Self; 3] = [Self::Blank, Self::Vertical, Self::Horizontal];

    pub fn name(self) -> &'static str {
        match self {
            Self::Blank => "Blank",
            Self::Vertical => "Vertical",
            Self::Horizontal => "Horizontal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Box35,
    Box525,
    Holder,
}

impl What {
    pub const ALL: [Self; 3] = [Self::Box35, Self::Box525, Self::Holder];

    pub fn name(self) -> &'static str {
        match self {
            Self::Box35 => "3.5\" Box",
            Self::Box525 => "5.25\" Box",
            Self::Holder => "Magazine Holder",
        }
    }
}

/// What a label is written in: the UI's font, then `made::HANDS`.
pub const FONTS: [&str; 4] = ["Plain", "Mads Scrawl", "Mononoki", "Scribeedoo"];

/// A box or a holder as the create dialog has it. Colours are sRGB, the font one of `FONTS`.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub what: What,
    pub color: [u8; 3],
    pub label_type: LabelType,
    pub label_color: [u8; 3],
    pub text: String,
    pub font: usize,
}

/// A directory of magazines, or of floppies.
pub struct Holder {
    pub dir: PathBuf,
    pub label: String,
    /// sRGB.
    pub color: Option<[u8; 3]>,
    /// Of a disk box: whether it is for 5.25" floppies, if that is said.
    pub big: Option<bool>,
    pub label_type: LabelType,
    pub label_color: Option<[u8; 3]>,
    /// One of `FONTS`.
    pub font: usize,
}

/// The directories in `dir` that are not hidden, by name.
fn directories(dir: &Path) -> Vec<PathBuf> {
    let dirs = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|file| file.path());
    let mut dirs: Vec<_> = dirs.filter(|path| path.is_dir() && !is_hidden(path)).collect();
    dirs.sort();
    dirs
}

/// The directories in `books` without others in them, at any depth.
pub fn holders(books: &Path) -> Vec<Holder> {
    fn add_leaves(dir: PathBuf, leaves: &mut Vec<PathBuf>) {
        let inner = directories(&dir);
        if inner.is_empty() {
            leaves.push(dir);
        }
        inner.into_iter().for_each(|dir| add_leaves(dir, leaves));
    }
    let mut leaves = Vec::new();
    let dirs = directories(books).into_iter().filter(|dir| is_holder(books, dir));
    dirs.for_each(|dir| add_leaves(dir, &mut leaves));
    leaves.into_iter().map(holder).collect()
}

/// The directories in `disks`, each of them a box.
pub fn boxes(disks: &Path) -> Vec<Holder> {
    directories(disks).into_iter().map(holder).collect()
}

/// What `dir` is as a holder.
pub fn holder(dir: PathBuf) -> Holder {
    let look = Look::of(layout(&dir), &dir.join(LAYOUT));
    let Container { label, color, size, label_type, label_color, font } = look.container;
    let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let rgb = |text: Option<String>| {
        let color = super::spine::color(&text?).ok()?;
        Some([color.0[0], color.0[1], color.0[2]])
    };
    let font = font.and_then(|font| FONTS.iter().position(|name| name.eq_ignore_ascii_case(&font)));
    Holder {
        label: label.unwrap_or(name),
        color: rgb(color),
        big: size.map(|size| size.trim() == BIG),
        label_type: label_type.unwrap_or_default(),
        label_color: rgb(label_color),
        font: font.unwrap_or(0),
        dir,
    }
}

/// Have the `layout.toml` of `dir` say what `design` has.
pub fn write(dir: &Path, design: &Design) -> Result<()> {
    let path = dir.join(LAYOUT);
    let mut table = read(&path);
    let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let mut container = Table::new();
    let mut set = |key: &str, value: String| container.insert(key.into(), Value::String(value));
    set("label", design.text.trim().to_owned());
    set("color", hex(design.color));
    match design.what {
        What::Box35 => set("size", SMALL.into()),
        What::Box525 => set("size", BIG.into()),
        What::Holder => None,
    };
    set("label_type", design.label_type.name().to_lowercase());
    set("label_color", hex(design.label_color));
    set("font", FONTS[design.font.min(FONTS.len() - 1)].into());
    table.insert("container".into(), Value::Table(container));
    std::fs::write(path, toml::to_string(&table)?)?;
    Ok(())
}

/// A new directory in `parent` for what `design` has, named after its text.
pub fn create(parent: &Path, design: &Design) -> Result<PathBuf> {
    let keeps = |c: char| c.is_alphanumeric() || " -_!+&'()".contains(c);
    let stem: String = design.text.trim().chars().map(|c| if keeps(c) { c } else { '_' }).collect();
    let stem = if stem.is_empty() { design.what.name().replace('"', "") } else { stem };
    let names = (1..100).map(|i| if i == 1 { stem.clone() } else { format!("{stem} ({i})") });
    let mut dirs = names.filter(|name| name != DESK).map(|name| parent.join(name));
    let dir = dirs.find(|dir| !dir.exists()).with_context(|| format!("{stem} is there already"))?;
    std::fs::create_dir_all(&dir)?;
    write(&dir, design)?;
    Ok(dir)
}

fn is_holder(books: &Path, dir: &Path) -> bool {
    let Ok(inner) = dir.strip_prefix(books) else { return false };
    let is_hidden = inner.iter().any(|name| name.to_string_lossy().starts_with('.'));
    inner.iter().next().is_some_and(|name| name != DESK) && !is_hidden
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

/// What `dir` says, over what those around it say up to `Books`, but for their labels.
fn layout(dir: &Path) -> Table {
    let own = read(&dir.join(LAYOUT));
    let Some(around) = dir.parent().filter(|_| !dir.ends_with(BOOKS)) else { return own };
    if around.ends_with(BOOKS) || !around.ancestors().any(|dir| dir.ends_with(BOOKS)) {
        return own;
    }
    let mut under = layout(around);
    if let Some(Value::Table(container)) = under.get_mut("container") {
        container.remove("label");
    }
    move_font(&mut under, around, dir);
    merged(under, own)
}

/// Have the font of `look`, which is seen from `from`, be seen from `to`.
fn move_font(look: &mut Table, from: &Path, to: &Path) {
    if let Some(Value::Table(spine)) = look.get_mut("spine")
        && let Some(Value::String(font)) = spine.get_mut("font")
    {
        *font = from_dir(&from.join(&*font), to).to_string_lossy().into_owned();
    }
}

/// What `dir` says of its files.
fn shared(dir: &Path) -> Table {
    let mut table = layout(dir);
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
    move_font(&mut look, from, dir);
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
