//! How the documents of the Local folder look, by its `layout.toml`, and the magazine holders and disk boxes.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use regex::{Regex, RegexBuilder};
use serde::Deserialize;
use toml::{Table, Value};

use super::Look;
use super::art::{Package, is_package};
use crate::files::{self, CONTAINER, is_hidden};
use crate::made::Kind;

/// What the Local folder has for all documents.
const LAYOUT: &str = "layout.toml";
/// What `size` is for each disk box.
const SMALL: &str = "3.5";
const BIG: &str = "5.25";

/// The sections of `layout.toml`, with the names that each is for.
#[derive(Default)]
pub struct Looks {
    pub(super) local: PathBuf,
    sections: Vec<(Vec<Regex>, Table)>,
}

impl Looks {
    pub fn read(local: &Path) -> Self {
        let mut sections = Vec::new();
        for (name, section) in read(&local.join(LAYOUT)) {
            let Value::Table(mut section) = section else {
                tracing::warn!("{LAYOUT}: {name} is not in a section");
                continue;
            };
            let patterns = match section.remove("pattern") {
                Some(Value::String(pattern)) => vec![pattern],
                Some(Value::Array(all)) => all.iter().filter_map(|own| Some(own.as_str()?.to_owned())).collect(),
                _ => Vec::new(),
            };
            if patterns.is_empty() {
                tracing::warn!("{LAYOUT}: {name} has no pattern");
            }
            sections.push((patterns.iter().filter_map(|own| pattern(own)).collect(), section));
        }
        Self { local: local.to_owned(), sections }
    }

    /// What the sections for the name of `file` say, each over those before it, and then the `.toml` beside it.
    pub(super) fn of(&self, file: &Path) -> Look {
        let name = &file.file_name().unwrap_or_default().to_string_lossy();
        let own = self.sections.iter().filter(|(patterns, _)| patterns.iter().any(|own| own.is_match(name)));
        let shared = own.fold(Table::new(), |under, (_, over)| merged(under, over.clone()));
        let mut own = read(&file.with_extension("toml"));
        // Of a floppy with the same name.
        own.remove("release");
        own.remove("floppy");
        Look::of(merged(shared, own), name)
    }
}

/// `*` is any text and `?` any letter.
fn pattern(text: &str) -> Option<Regex> {
    let text = regex::escape(text).replace(r"\*", ".*").replace(r"\?", ".");
    RegexBuilder::new(&format!("^{text}$")).case_insensitive(true).build().ok()
}

/// The `container.toml` of a holder or a box.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Container {
    label: Option<String>,
    /// As "#rrggbb".
    color: Option<String>,
    /// Of a disk box: "3.5" or "5.25".
    size: Option<String>,
    label_type: Option<LabelType>,
    label_color: Option<String>,
    /// Of a magazine holder.
    text_direction: Option<TextDirection>,
    /// One of `FONTS`.
    font: Option<String>,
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

/// How the text of a magazine holder's label runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextDirection {
    /// From top to bottom, turned clockwise.
    #[default]
    Down,
    /// Each word on a line of its own.
    Across,
}

impl TextDirection {
    pub const ALL: [Self; 2] = [Self::Down, Self::Across];

    pub fn name(self) -> &'static str {
        match self {
            Self::Down => "Down",
            Self::Across => "Across",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Box35,
    Box525,
    Holder,
    /// A floppy or a tape, which can only be changed.
    Medium(Kind),
}

impl What {
    /// What can be made.
    pub const ALL: [Self; 3] = [Self::Box35, Self::Box525, Self::Holder];

    pub fn name(self) -> &'static str {
        match self {
            Self::Box35 => "3.5\" Box",
            Self::Box525 => "5.25\" Box",
            Self::Holder => "Magazine Holder",
            Self::Medium(_) => "Floppy",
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
    pub text_direction: TextDirection,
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
    pub text_direction: TextDirection,
    /// One of `FONTS`.
    pub font: usize,
}

/// The directories in `dir` that are not hidden, by name. One with only directories in it is a group, and has those
/// in its place.
pub fn directories(dir: &Path) -> Vec<PathBuf> {
    let dirs = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|file| file.path());
    let mut dirs: Vec<_> = dirs.filter(|path| path.is_dir() && !is_hidden(path)).collect();
    dirs.sort();
    let inside = |dir: PathBuf| {
        let inner = if files::visible(&dir).is_empty() { directories(&dir) } else { Vec::new() };
        if inner.is_empty() { vec![dir] } else { inner }
    };
    dirs.into_iter().flat_map(inside).collect()
}

/// The directories in `parent` and its groups, each of them a holder or a box for disks.
pub fn holders(parent: &Path) -> Vec<Holder> {
    let all = directories(parent).into_iter().filter(|dir| !is_package(&read(&dir.join(CONTAINER))));
    all.map(holder).collect()
}

/// The boxes of games in `parent` and its groups.
pub fn packages(parent: &Path) -> Vec<Package> {
    let all = directories(parent).into_iter().filter(|dir| is_package(&read(&dir.join(CONTAINER))));
    let read = |dir: PathBuf| {
        let name = dir.display().to_string();
        Package::read(dir).inspect_err(|e| tracing::warn!("{name}: {e:#}")).ok()
    };
    all.filter_map(read).collect()
}

/// What `dir` is as a holder.
pub fn holder(dir: PathBuf) -> Holder {
    let own = read(&dir.join(CONTAINER)).try_into().unwrap_or_else(|e| {
        tracing::warn!("{}: {e}", dir.display());
        Container::default()
    });
    let Container { label, color, size, label_type, label_color, text_direction, font } = own;
    let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let rgb = |text: Option<String>| rgb(&text?, &dir);
    Holder {
        label: label.unwrap_or(name),
        color: rgb(color),
        big: size.map(|size| size.trim() == BIG),
        label_type: label_type.unwrap_or_default(),
        label_color: rgb(label_color),
        text_direction: text_direction.unwrap_or_default(),
        font: font.and_then(|name| self::font(&name)).unwrap_or(0),
        dir,
    }
}

/// "#rrggbb".
pub fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// sRGB of `text`, "#rrggbb", of the file `of`.
pub fn rgb(text: &str, of: &Path) -> Option<[u8; 3]> {
    let color = super::spine::color(text).inspect_err(|e| tracing::warn!("{}: {e:#}", of.display())).ok()?;
    Some([color.0[0], color.0[1], color.0[2]])
}

/// Which of `FONTS` has the name `font`.
pub fn font(font: &str) -> Option<usize> {
    FONTS.iter().position(|name| name.eq_ignore_ascii_case(font))
}

/// Have the `container.toml` of `dir` say what `design` has.
pub fn write(dir: &Path, design: &Design) -> Result<()> {
    anyhow::ensure!(!matches!(design.what, What::Medium(_)), "not a holder or a box");
    let mut container = Table::new();
    let mut set = |key: &str, value: String| container.insert(key.into(), Value::String(value));
    set("label", design.text.trim().to_owned());
    set("color", hex(design.color));
    match design.what {
        What::Box35 => set("size", SMALL.into()),
        What::Box525 => set("size", BIG.into()),
        _ => set("text_direction", design.text_direction.name().to_lowercase()),
    };
    set("label_type", design.label_type.name().to_lowercase());
    set("label_color", hex(design.label_color));
    set("font", FONTS[design.font.min(FONTS.len() - 1)].into());
    std::fs::write(dir.join(CONTAINER), toml::to_string(&container)?)?;
    Ok(())
}

/// A new directory in `parent` for what `design` has, named after its text.
pub fn create(parent: &Path, design: &Design) -> Result<PathBuf> {
    let keeps = |c: char| c.is_alphanumeric() || " -_!+&'()".contains(c);
    let stem: String = design.text.trim().chars().map(|c| if keeps(c) { c } else { '_' }).collect();
    let stem = if stem.is_empty() { design.what.name().replace('"', "") } else { stem };
    let names = (1..100).map(|i| if i == 1 { stem.clone() } else { format!("{stem} ({i})") });
    let mut dirs = names.map(|name| parent.join(name));
    let dir = dirs.find(|dir| !dir.exists()).with_context(|| format!("{stem} is there already"))?;
    std::fs::create_dir_all(&dir)?;
    write(&dir, design)?;
    Ok(dir)
}

pub(super) fn read(path: &Path) -> Table {
    let Ok(text) = std::fs::read_to_string(path) else { return Table::new() };
    text.parse().unwrap_or_else(|e| {
        tracing::warn!("{}: {e}", path.display());
        Table::new()
    })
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

#[cfg(test)]
#[path = "../tests/library_tests.rs"]
mod tests;
