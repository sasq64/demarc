//! The `Disks` directory of the Local folder, with what is on the floppies of the VR room. Those in it lie
//! on the desk, and each directory in it is a disk box. A floppy is all files with the same basename:
//! `game.adf`, or `game.s1.d64` and `game.s2.d64`, with `game.jpg` for its label and `game.toml` about it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use anyhow::{Context, Result, ensure};
use database::emu_file::{EmuFile, FileSource, GameInfo, Meta};
use regex::Regex;
use release_io::{DISKS, leak};
use serde::{Deserialize, Serialize};

const DIR: &str = "Disks";
/// What a box has for itself.
const LAYOUT: &str = "layout";
const PICTURES: [&str; 3] = ["jpg", "jpeg", "png"];
/// What the disk images of a system are called.
const SYSTEMS: [(&str, &[&str]); 5] = [
    ("Amiga", &["adf", "dms"]),
    ("C64", &["d64", "g64"]),
    ("Atari ST", &["st", "msa", "stx"]),
    ("Atari XL", &["atr"]),
    ("Amstrad CPC", &["dsk"]),
];
/// Those with an image for each side of a floppy.
const SIDED: [&str; 4] = ["d64", "g64", "atr", "dsk"];

/// One floppy or tape.
#[derive(Clone)]
pub struct Disk {
    /// No other in the room has it.
    pub name: String,
    /// What its files are called, and where they are.
    pub base: String,
    pub dir: PathBuf,
    /// The disk image on its front, and on its back if that has one.
    pub sides: Vec<PathBuf>,
    /// The release, with the front as its path.
    pub file: EmuFile,
    /// Picks the colours and the like.
    pub look: u32,
    pub label: Option<PathBuf>,
    /// Which disk of its release it is.
    pub number: Option<u32>,
    /// `id` of the release that Create made it from, else empty, and how many it made.
    pub id: String,
    pub count: u32,
}

impl Disk {
    /// The disk image that a drive reads, with the back up when it is `flipped`.
    pub fn side(&self, flipped: bool) -> &Path {
        self.sides.get(flipped as usize).unwrap_or(&self.sides[0])
    }

    /// Which disks of its release it has, as the release counts them: each side of a 5.25" floppy is one.
    pub fn numbers(&self) -> String {
        let is_sided = SIDED.contains(&release_io::utils::get_ext(&self.sides[0]).as_str());
        let number = self.number.unwrap_or(1);
        match (is_sided, self.sides.len()) {
            (true, 2) if self.count > 1 || number == 1 => format!("#{}+{}", number * 2 - 1, number * 2),
            _ if self.count < 2 || self.number.is_none() => String::new(),
            // Only the last has one side.
            (true, _) => format!("#{}", number * 2 - 1),
            _ => format!("#{number}"),
        }
    }

    fn is_same_game(&self, other: &Self) -> bool {
        if !self.id.is_empty() && !other.id.is_empty() {
            return self.id == other.id;
        }
        let numbered = self.number.is_some() && other.number.is_some();
        numbered && self.file.platforms == other.file.platforms && game(&self.base).0 == game(&other.base).0
    }
}

/// What a floppy's `.toml` has.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Info {
    release: Release,
}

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

/// The basename in the name of a file, which side it is of if it says so, and its extension.
fn split(name: &str) -> Option<(&str, Option<u8>, String)> {
    let (stem, extension) = name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty())?;
    let extension = extension.to_lowercase();
    if SIDED.contains(&extension.as_str())
        && let Some((base, side)) = stem.rsplit_once('.')
        && !base.is_empty()
    {
        match side.to_lowercase().as_str() {
            "s1" => return Some((base, Some(1), extension)),
            "s2" => return Some((base, Some(2), extension)),
            _ => {}
        }
    }
    Some((stem, None, extension))
}

fn system(extension: &str) -> Option<&'static str> {
    SYSTEMS.iter().find(|(_, all)| all.contains(&extension)).map(|(name, _)| *name)
}

pub fn is_image(path: &Path) -> bool {
    system(&release_io::utils::get_ext(path)).is_some()
}

/// What `base` is without the number of a disk in it, and that.
fn game(base: &str) -> (String, Option<u32>) {
    static NUMBER: LazyLock<[Regex; 2]> =
        LazyLock::new(|| [r"(?i)\bdis[ck][ _-]*(\d{1,2})\b", r"(?:^|\D)(\d{1,2})$"].map(|r| Regex::new(r).unwrap()));
    let found = NUMBER.iter().find_map(|number| number.captures(base)?.get(1));
    let Some(found) = found else { return (base.to_lowercase(), None) };
    (format!("{}#{}", &base[..found.start()], &base[found.end()..]).to_lowercase(), found.as_str().parse().ok())
}

/// Where the floppies on the desk are, and the boxes, with the Local folder `local`.
pub fn dir(local: &Path) -> PathBuf {
    local.join(DIR)
}

/// The files in `dir` that belong to a floppy, by their basenames.
fn files(dir: &Path) -> BTreeMap<String, Vec<PathBuf>> {
    let mut all = BTreeMap::<_, Vec<_>>::new();
    for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Some((base, ..)) = split(&name)
            && !name.starts_with('.')
            && path.is_file()
            && path != dir.join(LAYOUT).with_extension("toml")
        {
            all.entry(base.to_owned()).or_default().push(path.clone());
        }
    }
    let side = |path: &PathBuf| split(&path.file_name().unwrap_or_default().to_string_lossy()).and_then(|own| own.1);
    all.values_mut().for_each(|files| files.sort_by_cached_key(|path| (side(path), path.clone())));
    all
}

/// The floppies in `dir`, by name.
pub fn all(dir: &Path) -> Vec<Disk> {
    files(dir).iter().filter_map(|(base, files)| disk(dir, base, files)).collect()
}

fn disk(dir: &Path, base: &str, files: &[PathBuf]) -> Option<Disk> {
    let is = |path: &&PathBuf, all: &[&str]| all.contains(&release_io::utils::get_ext(path).as_str());
    let about = files.iter().find(|path| is(path, &["toml"]));
    let info = about.and_then(|path| {
        let info = std::fs::read_to_string(path).map_err(anyhow::Error::from);
        let info = info.and_then(|text| Ok(toml::from_str::<Info>(&text)?));
        info.map_err(|e| tracing::warn!("{}: {e:#}", path.display())).ok()
    });
    let info = info.unwrap_or_default().release;
    let image = files.iter().find(|path| is_image(path));
    let (sides, platforms) = if let Some(image) = image {
        let extension = release_io::utils::get_ext(image);
        let sides = files.iter().filter(|path| is(path, &[&extension]));
        let sides = sides.take(if SIDED.contains(&extension.as_str()) { 2 } else { 1 });
        (sides.cloned().collect(), vec![system(&extension)?.to_owned()])
    } else {
        // What else it is has to be said.
        let other = files.iter().find(|path| !is(path, &["toml"]) && !is(path, &PICTURES));
        (vec![other.filter(|_| !info.platforms.is_empty())?.clone()], Vec::new())
    };
    let platforms = if info.platforms.is_empty() { platforms } else { info.platforms };
    let texts = |all: Vec<String>| all.into_iter().map(leak).collect::<Box<[_]>>();
    let categories = texts(info.categories);
    let meta: Meta = info.meta.into_iter().map(|(k, v)| (leak(k), leak(v))).collect();
    let (game, number) = game(base);
    let game_info = GameInfo {
        title: leak(if info.title.is_empty() { base.to_owned() } else { info.title }),
        group: leak(info.group),
        ..GameInfo::new(&meta, &categories)
    };
    let of_look = if info.id.is_empty() { &game } else { &info.id };
    Some(Disk {
        name: name(base, base),
        base: base.to_owned(),
        dir: dir.to_owned(),
        file: EmuFile {
            path: FileSource::Path(sides[0].clone()),
            meta,
            game_info,
            platforms: texts(platforms),
            categories,
        },
        sides,
        look: crc32fast::hash(of_look.as_bytes()),
        label: files.iter().find(|path| is(path, &PICTURES)).cloned(),
        number: Some(info.disk).filter(|disk| *disk > 0).or(number),
        id: info.id,
        count: info.disks.max(1),
    })
}

fn name(title: &str, key: &str) -> String {
    let title: String = title
        .chars()
        .take(40)
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    format!("{title}-{:08x}", crc32fast::hash(key.as_bytes()))
}

/// What the floppies that Create makes of `file` have in common.
pub fn id(file: &EmuFile) -> String {
    let release = match file.demo_id() {
        Some(id) => format!("{}-{}", id.db, id.id),
        None => format!("{:?}", file.path),
    };
    name(file.game_info.title, &format!("{release} {}", file.get_meta(release_io::ARCHIVE_FILE)))
}

/// The disk images of the game that `disk` is of, by disk, with those of its other disks in `others`.
pub fn game_images<'a>(disk: &'a Disk, others: impl Iterator<Item = &'a Disk>) -> Vec<PathBuf> {
    let mut all: BTreeMap<_, _> = others.filter(|other| disk.is_same_game(other)).map(|d| (d.number, d)).collect();
    all.insert(disk.number, disk);
    all.values().flat_map(|disk| &disk.sides).cloned().collect()
}

/// `file` for an emulator that gets all of `images`.
pub fn with_images(file: &EmuFile, images: &[PathBuf]) -> EmuFile {
    let mut file = file.clone();
    if images.len() > 1 {
        let lines: Vec<_> = images.iter().map(|path| path.to_string_lossy()).collect();
        file.meta = file.meta.iter().chain([(DISKS, leak(lines.join("\n")))]).collect();
    }
    file
}

/// The disk images that the emulator has with `file`.
pub fn images(file: &EmuFile) -> Vec<PathBuf> {
    match (file.meta.get(DISKS), &file.path) {
        (Some(all), _) => all.lines().map(PathBuf::from).collect(),
        (None, FileSource::Path(path)) => vec![path.clone()],
        _ => Vec::new(),
    }
}

/// Move all files of `disk` to the directory `to`.
pub fn move_to(disk: &Disk, to: &Path) -> Result<Disk> {
    if disk.dir == to {
        return Ok(disk.clone());
    }
    let own = files(&disk.dir).remove(&disk.base).with_context(|| format!("{} is gone", disk.base))?;
    ensure!(!is_taken(to, &disk.base), "{} is there already", to.join(&disk.base).display());
    std::fs::create_dir_all(to)?;
    let moved = |path: &Path| to.join(path.file_name().unwrap_or_default());
    for (i, path) in own.iter().enumerate() {
        if let Err(e) = std::fs::rename(path, moved(path)) {
            for path in &own[..i] {
                let _ = std::fs::rename(moved(path), path);
            }
            return Err(e).with_context(|| format!("Could not move {}", path.display()));
        }
    }
    let mut disk = disk.clone();
    disk.sides.iter_mut().chain(&mut disk.label).for_each(|path| *path = moved(path));
    disk.file.path = FileSource::Path(disk.sides[0].clone());
    disk.dir = to.to_owned();
    Ok(disk)
}

/// Whether a file in `dir` has that basename. Android's shared storage does not tell upper case from lower.
fn is_taken(dir: &Path, base: &str) -> bool {
    files(dir).keys().any(|own| own.to_lowercase() == base.to_lowercase())
}

/// Delete the files that `save` wrote. The user's own are there again at the next start.
pub fn remove(disk: &Disk) {
    if disk.id.is_empty() {
        return;
    }
    let about = disk.dir.join(format!("{}.toml", disk.base));
    for path in disk.sides.iter().chain([&about]) {
        if let Err(e) = std::fs::remove_file(path) {
            tracing::warn!("{}: {e}", path.display());
        }
    }
}

/// Put `file` on floppies on the desk, which are its `images`, or all of its `download` if there are none.
/// Those that are not there yet.
pub fn save(file: &EmuFile, download: &Path, images: &[PathBuf]) -> Result<Vec<Disk>> {
    save_in(&dir(&crate::ui::local_dir()), file, download, images)
}

fn save_in(dir: &Path, file: &EmuFile, download: &Path, images: &[PathBuf]) -> Result<Vec<Disk>> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let whole = [download.to_owned()];
    let images = if images.is_empty() { &whole } else { images };
    ensure!(images.iter().all(|path| path.is_file()), "Nothing in this release fits on a floppy");
    let is_sided = images.iter().all(|path| SIDED.contains(&release_io::utils::get_ext(path).as_str()));
    let floppies: Vec<_> = images.chunks(if is_sided { 2 } else { 1 }).collect();
    std::fs::create_dir_all(dir)?;
    let id = id(file);
    let boxes = std::fs::read_dir(dir)?.flatten().map(|entry| entry.path()).filter(|path| path.is_dir());
    let there = boxes.chain([dir.to_owned()]).flat_map(|dir| all(&dir)).filter(|disk| disk.id == id);
    let there: Vec<_> = there.filter_map(|disk| disk.number).collect();
    let bases = free_bases(dir, file.game_info.title, floppies.len(), &there);
    let mut made = Vec::new();
    for (i, (sides, base)) in floppies.iter().zip(bases).enumerate() {
        let number = i as u32 + 1;
        if there.contains(&number) {
            continue;
        }
        let texts = |all: &[&str]| all.iter().map(|&s| s.to_owned()).collect();
        let release = Release {
            title: file.game_info.title.to_owned(),
            group: file.game_info.group.to_owned(),
            platforms: texts(&file.platforms),
            categories: texts(&file.categories),
            id: id.clone(),
            disk: number,
            disks: floppies.len() as u32,
            meta: file.meta.iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect(),
        };
        let about = toml::to_string(&BTreeMap::from([("release", release)]))?;
        for (i, side) in sides.iter().enumerate() {
            let extension = match release_io::utils::get_ext(side) {
                extension if extension.is_empty() => "bin".to_owned(),
                extension if sides.len() > 1 => format!("s{}.{extension}", i + 1),
                extension => extension,
            };
            put(&dir.join(format!("{base}.{extension}")), &std::fs::read(side)?)?;
        }
        put(&dir.join(format!("{base}.toml")), about.as_bytes())?;
        let own = files(dir).remove(&base).and_then(|files| disk(dir, &base, &files));
        made.push(own.with_context(|| format!("Could not keep {base}"))?);
    }
    Ok(made)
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

/// Basenames for the `count` floppies of `title`, which no file in `dir` has but for those that are `made`.
fn free_bases(dir: &Path, title: &str, count: usize, made: &[u32]) -> Vec<String> {
    let plain = |c: char| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c };
    let title: String = title.chars().map(plain).take(60).collect();
    let title = title.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let title = if title.is_empty() || title.eq_ignore_ascii_case(LAYOUT) { "disk" } else { title };
    let numbered = |title: &str| -> Vec<_> {
        // "Turrican 21" would be another game.
        let disk = if title.ends_with(|c: char| c.is_ascii_digit()) { " disk" } else { "" };
        (1..=count).map(|n| if count == 1 { title.to_owned() } else { format!("{title}{disk}{n}") }).collect()
    };
    let is_free = |bases: &Vec<String>| {
        (1..).zip(bases).all(|(number, base)| made.contains(&number) || !is_taken(dir, base))
    };
    let mut tries = (1..).map(|i| numbered(&if i == 1 { title.to_owned() } else { format!("{title} ({i})") }));
    tries.find(is_free).expect("without end")
}

#[cfg(test)]
#[path = "tests/disks_tests.rs"]
mod tests;
