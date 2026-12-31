//! Floppies out of the files that the user picked: disk images, and archives with those in them.

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use anyhow::{Context, Result};
use database::emu_file::{EmuFile, GameInfo};
use regex::{Captures, Regex};
use release_io::leak;
use release_io::utils::{get_ext, unpack_into};

use crate::disks;
use crate::files::{self, is_document, is_image, system};
use crate::floppies::Batch;
use crate::load::files_in;

/// What a file name says about the disk in it.
#[derive(Clone, Debug, PartialEq)]
struct Name {
    title: String,
    group: String,
    number: Option<Number>,
    /// The same for all disks of a game.
    key: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Number {
    disk: u32,
    /// How many there are, if that is said.
    of: u32,
}

/// How sure it is that a name ends in the number of a disk.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Certainty {
    Sure,
    /// If there are others like it.
    Letter,
    /// If there are others like it that came with it.
    Digit,
}

struct Image {
    path: PathBuf,
    /// The picked file it is from, None for one that was picked itself.
    archive: Option<PathBuf>,
}

/// Disk images of one game, by number.
struct Set {
    name: Name,
    system: &'static str,
    images: Vec<(Option<Number>, PathBuf)>,
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

/// 3 for "3" and for "C".
fn count(text: &str) -> Option<u32> {
    match text.as_bytes() {
        [letter] if letter.is_ascii_alphabetic() => Some((letter.to_ascii_lowercase() - b'a') as u32 + 1),
        _ => text.parse().ok().filter(|number| *number > 0),
    }
}

/// The number of a disk in `stem`, and what `stem` is without that.
fn numbered(stem: &str) -> Option<(String, Number, Certainty)> {
    // "Disk 1 of 2", "(Disk 1 of 2 Side A)" and "Side B".
    static WORD: LazyLock<Regex> = LazyLock::new(|| {
        regex(concat!(
            r"(?i)[(\[]?\b(?:dis[ck](?:ette)?[ -]*(?P<disk>\d{1,2}|[a-h])\b(?: *(?:of|/) *(?P<of>\d{1,2})\b)?",
            r"(?:[ ,()-]*\bside[ -]*(?P<side>[ab12])\b)?|side[ -]*(?P<only>\d{1,2}|[a-h])\b)[)\]]?",
        ))
    });
    // "Game (Group) A", "Game 1b", "Game A" and "Game2".
    static LAST: LazyLock<[(Regex, Certainty); 5]> = LazyLock::new(|| {
        [
            (regex(r"^.*[)\]][ -]*(?P<disk>[A-Za-z]|\d{1,2})$"), Certainty::Sure),
            (regex(r"^(?:|.*[^\d])(?P<disk>\d)(?P<side>[abAB])$"), Certainty::Letter),
            (regex(r"^(?:|.*[^A-Z])(?P<disk>[A-Z])$"), Certainty::Letter),
            (regex(r"^(?:|.*[ -])(?P<disk>[a-z])$"), Certainty::Letter),
            (regex(r"^(?:|.*\D)(?P<disk>\d{1,2})$"), Certainty::Digit),
        ]
    });
    let number = |found: &Captures| {
        let part = |name| found.name(name).and_then(|text| count(text.as_str()));
        let of = part("of").unwrap_or(0);
        Some(match (part("disk"), part("side"), part("only")) {
            (Some(disk), Some(side), _) => Number { disk: disk * 2 - 2 + side, of: of * 2 },
            (Some(disk), None, _) => Number { disk, of },
            (_, _, only) => Number { disk: only?, of },
        })
    };
    if let Some(found) = WORD.captures(stem) {
        let all = found.get(0)?;
        let rest = format!("{} {}", &stem[..all.start()], &stem[all.end()..]);
        return Some((rest, number(&found)?, Certainty::Sure));
    }
    let (found, certainty) = LAST.iter().find_map(|(last, certainty)| Some((last.captures(stem)?, *certainty)))?;
    Some((stem[..found.name("disk")?.start()].to_owned(), number(&found)?, certainty))
}

/// The title in `text`, and who made it: "Game (1990)(Group)[tag]".
fn title(text: &str) -> (String, String) {
    static TAG: LazyLock<Regex> = LazyLock::new(|| regex(r"\(([^()]*)\)|\[[^\[\]]*\]"));
    // A date, a version, a system or a region.
    static OTHER: LazyLock<Regex> = LazyLock::new(|| {
        regex(concat!(
            r"(?i)^(?:(?:19|20)[\dx]{2}(?:-[\dx]{2}){0,2}|v?\d+(?:\.\d+)*|demo.*|pal|ntsc|aga|ocs|ecs|",
            r"en|us|eu|uk|de|fr|usa|europe|world)$",
        ))
    });
    let end = TAG.find(text).map_or(text.len(), |tag| tag.start());
    let clean = |text: &str| {
        let words: Vec<_> = text.split_whitespace().collect();
        words.join(" ").trim_matches([' ', '-', ',', '.']).to_owned()
    };
    let mut groups = TAG.captures_iter(text).filter_map(|tag| Some(tag.get(1)?.as_str().trim()));
    let group = groups.find(|group| !group.is_empty() && !OTHER.is_match(group));
    (clean(&text[..end]), clean(group.unwrap_or("")))
}

/// `path` without its directory and extension, with spaces.
fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    stem.replace('_', " ").trim().to_owned()
}

impl Name {
    fn new(text: &str, number: Option<Number>) -> Self {
        let (title, group) = title(text);
        let words: Vec<_> = text.split_whitespace().collect();
        let key = format!("{}{}", words.join(" ").to_lowercase(), if number.is_some() { "#" } else { "" });
        Self { title, group, number, key }
    }
}

/// What the names of `images` say, by what is common in them.
fn names(images: &[Image]) -> Vec<Name> {
    let found: Vec<_> = images
        .iter()
        .map(|image| {
            let (rest, number, certainty) = numbered(&stem(&image.path))?;
            Some((Name::new(&rest, Some(number)), certainty))
        })
        .collect();
    let is_number = |i: usize| {
        let Some((name, certainty)) = &found[i] else { return false };
        *certainty == Certainty::Sure
            || found.iter().zip(images).any(|(other, image)| {
                let Some((other, other_certainty)) = other else { return false };
                let is_near = *certainty == Certainty::Letter || image.archive == images[i].archive;
                is_near && other_certainty == certainty && other.key == name.key && other.number != name.number
            })
    };
    images
        .iter()
        .enumerate()
        .map(|(i, image)| {
            let name = match &found[i] {
                Some((name, _)) if is_number(i) => name.clone(),
                _ => Name::new(&stem(&image.path), None),
            };
            match &image.archive {
                // "disk1.adf"
                Some(archive) if name.title.is_empty() => {
                    let own = Name::new(&stem(archive), name.number);
                    let title = if own.title.is_empty() { stem(archive) } else { own.title.clone() };
                    Name { title, key: format!("{}/{}", own.key, name.key), ..own }
                }
                None if name.title.is_empty() => Name { title: stem(&image.path), ..name },
                _ => name,
            }
        })
        .collect()
}

fn sets(images: &[Image]) -> Vec<Set> {
    let mut sets = Vec::<Set>::new();
    for (name, image) in names(images).into_iter().zip(images) {
        let system = system(&get_ext(&image.path)).unwrap_or_default();
        let number = name.number;
        let disk = |number: Option<Number>| number.map(|number| number.disk);
        let own = sets.iter_mut().find(|set| {
            let is_free = set.images.iter().all(|(other, _)| disk(*other) != disk(number));
            set.system == system && set.name.key == name.key && is_free
        });
        match own {
            Some(set) => set.images.push((number, image.path.clone())),
            None => sets.push(Set { name, system, images: vec![(number, image.path.clone())] }),
        }
    }
    sets.iter_mut().for_each(|set| set.images.sort_by_key(|(number, _)| number.map(|number| number.disk)));
    sets
}

impl Set {
    fn save(&self, local: &Path, batch: &mut Batch) -> Result<()> {
        let Name { title, group, key, .. } = &self.name;
        let file = EmuFile {
            platforms: Box::new([self.system]),
            game_info: GameInfo { title: leak(title.clone()), group: leak(group.clone()), ..Default::default() },
            ..Default::default()
        };
        let of = self.images.iter().filter_map(|(number, _)| Some(number.as_ref()?.of)).max().unwrap_or(0);
        let images: Vec<_> =
            self.images.iter().map(|(number, path)| (number.map(|number| number.disk), path.clone())).collect();
        disks::import(local, &file, &format!("import {} {key}", self.system), &images, of, batch)
    }
}

/// Put the disk images among the files in `from` on floppies on the desk, and the other files in `local`.
pub(super) fn import(from: &Path, local: &Path) -> Result<Batch> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut picked = files::visible(from);
    picked.sort();
    let (mut images, mut others, mut unpacked) = (Vec::new(), Vec::new(), Vec::new());
    for path in &picked {
        if is_image(path) {
            images.push(Image { path: path.clone(), archive: None });
            continue;
        }
        let found = if is_document(path) { Ok(None) } else { unpack(path) };
        match found {
            Ok(Some((dir, found))) => {
                images.extend(found.into_iter().map(|image| Image { path: image, archive: Some(path.clone()) }));
                unpacked.push(dir);
            }
            Ok(None) => others.push(path),
            Err(e) => {
                tracing::warn!("{}: {e:#}", path.display());
                others.push(path);
            }
        }
    }
    let mut batch = Batch::default();
    let mut failed = None;
    for set in sets(&images) {
        if let Err(e) = set.save(local, &mut batch) {
            failed = Some(format!("Could not import {}: {e:#}", set.name.title));
        }
    }
    for path in &others {
        let to = local.join(path.file_name().unwrap_or_default());
        std::fs::rename(path, &to).with_context(|| format!("Could not import {}", to.display()))?;
    }
    for path in picked.iter().filter(|path| !others.contains(path)) {
        std::fs::remove_file(path)?;
    }
    batch.message = Some(match (images.len(), others.len()) {
        _ if failed.is_some() => failed.unwrap_or_default(),
        (_, 0) => "Successfully imported to the desk".to_owned(),
        (0, _) => "No disk images found. Imported to Local".to_owned(),
        (_, others) => format!("Imported to the desk, and {others} without disk images to Local"),
    });
    Ok(batch)
}

/// The disk images in the archive `path`, and the directory they are in. None if there are none.
fn unpack(path: &Path) -> Result<Option<(tempfile::TempDir, Vec<PathBuf>)>> {
    let dir = tempfile::Builder::new().prefix("demarc-").tempdir()?;
    if !unpack_into(path, dir.path())? {
        return Ok(None);
    }
    let mut images = files_in(dir.path());
    images.retain(|path| is_image(path) && !files::is_hidden(path));
    images.sort();
    Ok(Some((dir, images)).filter(|(_, images)| !images.is_empty()))
}

#[cfg(test)]
#[path = "tests/import_tests.rs"]
mod tests;
