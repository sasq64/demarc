//! Releases put on floppies in the Local folder, as `disks.rs` in demarc-vr does it and reads them. Without the overrides.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use database::emu_file::EmuFile;
use release_io::utils::get_ext;
use release_io::workfile::WorkFile;
use release_io::{c64, d64, unpack_release};
use serde::{Deserialize, Serialize};

use crate::host::Host;
use crate::job::Job;

const IMAGES: [&str; 3] = ["d64", "dd64", "g64"];

/// The program that only downloads.
pub struct Downloader {
    local: PathBuf,
    job: Option<Job<String>>,
}

impl Downloader {
    pub fn new(local: PathBuf) -> Self {
        Self { local, job: None }
    }
}

impl Host for Downloader {
    fn can_start(&self) -> bool {
        false
    }

    fn start(&mut self, _file: &EmuFile) {}

    fn download(&mut self, file: &EmuFile) {
        let (local, file) = (self.local.clone(), file.clone());
        self.job = Some(Job::new(move || download(&local, file)));
    }

    fn poll(&mut self) -> Option<Result<String>> {
        let done = self.job.as_ref()?.poll()?;
        self.job = None;
        Some(done)
    }
}

/// The part of a floppy's `.toml` about where it is from.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Release {
    title: String,
    group: String,
    platforms: Vec<String>,
    categories: Vec<String>,
    id: String,
    disk: u32,
    disks: u32,
    meta: BTreeMap<String, String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Info {
    release: Release,
}

/// Put `file` on floppies on the desk, and say which.
fn download(local: &Path, mut file: EmuFile) -> Result<String> {
    let meta = file.meta_strings().map(|(k, v)| (k.to_owned(), v.into_owned())).collect();
    let id = id(&file);
    let (path, _) = file.path.resolve_with_progress(&|_, _| {})?;
    let path = path.clone();
    let mut work = unpack_release(&path, &meta).with_context(|| format!("Could not unpack {}", path.display()))?;
    let runs = c64::prepare(&mut work, false, false)? || has_sid(&work)?;
    ensure!(runs, "Nothing in this release runs on a C64");
    let names = save(local, &file, &id, &path, &images(&work)?)?;
    Ok(match names.is_empty() {
        true => "This was downloaded before".to_owned(),
        false => format!("On the desk:\n{}", names.join("\n")),
    })
}

fn has_sid(work: &WorkFile) -> Result<bool> {
    let found = release_io::walk_dir_find(work, 12, |_, extension, _| Ok((extension == "sid").then_some(())))?;
    Ok(found.is_some())
}

/// The disk images in `work`.
fn images(work: &WorkFile) -> Result<Vec<PathBuf>> {
    if get_ext(&work.path) == "m3u" {
        let files = release_io::m3u::M3u::from_file(&work.path)?.files;
        return Ok(files.iter().map(|file| work.path.with_file_name(file)).collect());
    }
    Ok(Some(work.path.clone()).filter(|path| IMAGES.contains(&get_ext(path).as_str())).into_iter().collect())
}

/// What the floppies of a release have in common: the same as `disks::id` in demarc-vr.
fn id(file: &EmuFile) -> String {
    let release = match file.demo_id() {
        Some(id) => format!("{}-{}", id.db, id.id),
        None => format!("{:?}", file.path),
    };
    let key = format!("{release} {}", file.get_meta(release_io::ARCHIVE_FILE));
    let plain = |c: char| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' };
    let title: String = file.game_info.title.chars().take(40).map(plain).collect();
    format!("{title}-{:08x}", crc32fast::hash(key.as_bytes()))
}

/// Write the `images`, or the whole `download` if there are none. The names of those that were not there yet.
fn save(local: &Path, file: &EmuFile, id: &str, download: &Path, images: &[PathBuf]) -> Result<Vec<String>> {
    let whole = [download.to_owned()];
    let images = if images.is_empty() { &whole } else { images };
    ensure!(images.iter().all(|path| path.is_file()), "Nothing in this release fits on a floppy");
    let mut floppies = images.iter().map(read).collect::<Result<Vec<_>>>()?;
    if floppies.iter().all(|(extension, _)| extension == "d64") {
        let pairs = floppies.chunks(2).map(|sides| match sides {
            [front, back] => Ok(("dd64".to_owned(), d64::join(&front.1, &back.1)?)),
            _ => Ok(sides[0].clone()),
        });
        match pairs.collect::<Result<Vec<_>>>() {
            Ok(pairs) => floppies = pairs,
            Err(e) => tracing::warn!("{}: {e:#}", file.game_info.title),
        }
    }
    let count = floppies.len();
    let mut there = Vec::new();
    made_of(local, id, &mut there);
    let new: Vec<_> = (1..).zip(floppies).filter(|(number, _)| !there.contains(number)).collect();
    let dir = local.join("Desk");
    std::fs::create_dir_all(&dir)?;
    let names = free_names(&dir, file.game_info.title, count, &there);
    let mut made = Vec::new();
    for (number, (extension, data)) in new {
        let name = &names[number as usize - 1];
        let texts = |all: &[&str]| all.iter().map(|&text| text.to_owned()).collect();
        let release = Release {
            title: file.game_info.title.to_owned(),
            group: file.game_info.group.to_owned(),
            platforms: texts(&file.platforms),
            categories: texts(&file.categories),
            id: id.to_owned(),
            disk: number,
            disks: count as u32,
            meta: file.meta.iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect(),
        };
        let about = toml::to_string(&BTreeMap::from([("release", release)]))?;
        put(&dir.join(format!("{name}.{extension}")), &data)?;
        put(&dir.join(format!("{name}.toml")), about.as_bytes())?;
        made.push(name.clone());
    }
    Ok(made)
}

/// Extension and data of the file `path`.
fn read(path: &PathBuf) -> Result<(String, Vec<u8>)> {
    let extension = Some(get_ext(path)).filter(|own| !own.is_empty());
    Ok((extension.unwrap_or("bin".into()), std::fs::read(path)?))
}

/// The numbers of the floppies of the release `id` that are anywhere below `dir`.
fn made_of(dir: &Path, id: &str, out: &mut Vec<u32>) {
    for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            made_of(&path, id, out);
        } else if get_ext(&path) == "toml" {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let info: Info = toml::from_str(&text).unwrap_or_default();
            if info.release.id == id {
                out.push(info.release.disk);
            }
        }
    }
}

/// Write a file that is not seen before it is whole.
fn put(path: &Path, data: &[u8]) -> Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let new = path.with_file_name(format!(".new-{name}"));
    let done = std::fs::write(&new, data).and_then(|()| std::fs::rename(&new, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    done.with_context(|| format!("Could not write {}", path.display()))
}

/// Names for the `count` floppies of `title`, which no file in `dir` has but for those that are `there`.
fn free_names(dir: &Path, title: &str, count: usize, there: &[u32]) -> Vec<String> {
    let plain = |c: char| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c };
    let title: String = title.chars().map(plain).take(60).collect();
    let title = title.trim_matches(|c: char| c == '.' || c.is_whitespace());
    // `container.toml` is about the directory.
    let title = if title.is_empty() || title.eq_ignore_ascii_case("container") { "disk" } else { title };
    let taken: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some(entry.path().file_stem()?.to_string_lossy().to_lowercase()))
        .collect();
    let numbered = |title: &str| -> Vec<_> {
        // "Turrican 21" would be another game.
        let disk = if title.ends_with(|c: char| c.is_ascii_digit()) { " disk" } else { "" };
        (1..=count).map(|n| if count == 1 { title.to_owned() } else { format!("{title}{disk}{n}") }).collect()
    };
    let is_free = |names: &Vec<String>| {
        (1..).zip(names).all(|(number, name)| there.contains(&number) || !taken.contains(&name.to_lowercase()))
    };
    let mut tries = (1..).map(|i| numbered(&if i == 1 { title.to_owned() } else { format!("{title} ({i})") }));
    tries.find(is_free).expect("without end")
}

#[cfg(test)]
#[path = "tests/disk_tests.rs"]
mod tests;
