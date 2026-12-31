//! What is on the floppies of the VR room. A floppy is a disk image and the files about it with the same
//! basename: `game.adf` with `game.jpg` for its label and `game.toml` about it. A `.dd64` has both sides.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use anyhow::{Context, Result, ensure};
use database::emu_file::{EmuFile, FileSource, GameInfo, Meta};
use regex::Regex;
use release_io::{DISKS, d64, leak};
use serde::{Deserialize, Serialize};

use crate::documents::library::{self, Design, LabelType};
use crate::files::{self, CONTAINER, is_document, is_image, system};
use crate::floppies::Batch;
use crate::places::{self, Place};

const PICTURES: [&str; 3] = ["jpg", "jpeg", "png"];
/// One floppy or tape.
#[derive(Clone)]
pub struct Disk {
    /// No other in the room has it.
    pub name: String,
    /// What its files are called.
    pub base: String,
    pub image: PathBuf,
    /// The release, with `image` as its path.
    pub file: EmuFile,
    /// Picks the colours and the like.
    pub look: u32,
    pub label: Option<PathBuf>,
    /// Which disk of its release it is.
    pub number: Option<u32>,
    /// `id` of the release that Create made it from, else empty, and how many it made.
    pub id: String,
    pub count: u32,
    pub print: Print,
}

/// What the user changed of how a floppy looks.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Print {
    /// As "#rrggbb".
    pub color: Option<String>,
    pub label_type: Option<LabelType>,
    pub label_color: Option<String>,
    /// With all of its lines.
    pub label: Option<String>,
    /// One of `library::FONTS`.
    pub font: Option<String>,
}

impl Print {
    /// Whether it has a label, which goes before a picture.
    pub fn has_label(&self) -> bool {
        self.label.is_some() || self.label_type.is_some() || self.label_color.is_some() || self.font.is_some()
    }
}

impl Disk {
    /// Which disks of its release it has, as the release counts them: each side of a C64 floppy is one.
    pub fn numbers(&self) -> String {
        let number = self.number.unwrap_or(1);
        if sides(&self.image) == 2 {
            let is_counted = self.count > 1 || number == 1;
            return if is_counted { format!("#{}+{}", number * 2 - 1, number * 2) } else { String::new() };
        }
        if self.count < 2 || self.number.is_none() {
            return String::new();
        }
        // Only the last has one side.
        let is_c64 = release_io::utils::get_ext(&self.image) == "d64";
        format!("#{}", if is_c64 { number * 2 - 1 } else { number })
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
    floppy: Print,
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

/// How many disks the emulator gets of an image.
fn sides(image: &Path) -> usize {
    if release_io::utils::get_ext(image) == "dd64" { 2 } else { 1 }
}

/// What `base` is without the number of a disk in it, and that.
fn game(base: &str) -> (String, Option<u32>) {
    static NUMBER: LazyLock<[Regex; 2]> =
        LazyLock::new(|| [r"(?i)\bdis[ck][ _-]*(\d{1,2})\b", r"(?:^|\D)(\d{1,2})$"].map(|r| Regex::new(r).unwrap()));
    let found = NUMBER.iter().find_map(|number| number.captures(base)?.get(1));
    let Some(found) = found else { return (base.to_lowercase(), None) };
    (format!("{}#{}", &base[..found.start()], &base[found.end()..]).to_lowercase(), found.as_str().parse().ok())
}

/// The files in `dir` that can belong to a floppy, by their basenames.
fn files(dir: &Path) -> BTreeMap<String, Vec<PathBuf>> {
    let mut all = BTreeMap::<_, Vec<_>>::new();
    for path in files::visible(dir) {
        if path.extension().is_some() && !path.ends_with(CONTAINER) && !is_document(&path) {
            all.entry(base(&path)).or_default().push(path);
        }
    }
    all.values_mut().for_each(|files| files.sort());
    all
}

fn base(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// The floppies in `dir`, by name.
pub fn all(dir: &Path) -> Vec<Disk> {
    files(dir).iter().flat_map(|(base, files)| of(base, files)).collect()
}

/// The floppies with the basename `base`, one for each disk image in `files`.
fn of(base: &str, files: &[PathBuf]) -> Vec<Disk> {
    let is = |path: &&PathBuf, all: &[&str]| all.contains(&release_io::utils::get_ext(path).as_str());
    let about = files.iter().find(|path| is(path, &["toml"]));
    let info = about.and_then(|path| {
        let info = std::fs::read_to_string(path).map_err(anyhow::Error::from);
        let info = info.and_then(|text| Ok(toml::from_str::<Info>(&text)?));
        info.map_err(|e| tracing::warn!("{}: {e:#}", path.display())).ok()
    });
    let Info { release: info, floppy } = info.unwrap_or_default();
    let label = files.iter().find(|path| is(path, &PICTURES));
    let mut images: Vec<_> = files.iter().filter(|path| is_image(path)).collect();
    if images.is_empty() && !info.platforms.is_empty() {
        // What else it is has to be said.
        images.extend(files.iter().find(|path| !is(path, &["toml"]) && !is(path, &PICTURES)));
    }
    images.into_iter().map(|image| disk(base, image, &info, label, &floppy)).collect()
}

fn disk(base: &str, image: &Path, info: &Release, label: Option<&PathBuf>, print: &Print) -> Disk {
    let texts = |all: &[String]| all.iter().cloned().map(leak).collect::<Box<[_]>>();
    let platforms = match system(&release_io::utils::get_ext(image)) {
        Some(system) if info.platforms.is_empty() => Box::new([system]),
        _ => texts(&info.platforms),
    };
    let categories = texts(&info.categories);
    let meta: Meta = info.meta.iter().map(|(k, v)| (leak(k.clone()), leak(v.clone()))).collect();
    let (game, number) = game(base);
    let game_info = GameInfo {
        title: leak(if info.title.is_empty() { base.to_owned() } else { info.title.clone() }),
        group: leak(info.group.clone()),
        ..GameInfo::new(&meta, &categories)
    };
    let of_look = if info.id.is_empty() { &game } else { &info.id };
    Disk {
        name: name(base, base),
        base: base.to_owned(),
        image: image.to_owned(),
        file: EmuFile { path: FileSource::Path(image.to_owned()), meta, game_info, platforms, categories },
        look: crc32fast::hash(of_look.as_bytes()),
        label: label.cloned(),
        number: Some(info.disk).filter(|disk| *disk > 0).or(number),
        id: info.id.clone(),
        count: info.disks.max(1),
        print: print.clone(),
    }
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
    all.values().map(|disk| disk.image.clone()).collect()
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

/// Which disk of the emulator that has `file` is on this side of `image`.
pub fn index(file: &EmuFile, image: &Path, flipped: bool) -> Option<u32> {
    let images = images(file);
    let at = images.iter().position(|own| own == image)?;
    let before: usize = images[..at].iter().map(|image| sides(image)).sum();
    Some((before + usize::from(flipped && sides(image) == 2)) as u32)
}

/// Move the files of `disk` to the directory `to`.
pub fn move_to(disk: &Disk, to: &Path) -> Result<Disk> {
    let image = places::move_to(&disk.image, to)?;
    let moved = all(to).into_iter().find(|disk| disk.image == image);
    let moved = moved.with_context(|| format!("{} is gone", image.display()))?;
    Ok(Disk { name: disk.name.clone(), ..moved })
}

/// Have the `.toml` of `disk` say what `new` has other than `was`, how it looks now.
pub fn restyle(disk: &Disk, was: &Design, new: &Design) -> Result<Disk> {
    let path = disk.image.with_extension("toml");
    let text = if path.exists() { std::fs::read_to_string(&path)? } else { String::new() };
    let mut about: toml::Table = text.parse().with_context(|| format!("Could not read {}", path.display()))?;
    let own = about.entry("floppy").or_insert_with(|| toml::Table::new().into());
    let own = own.as_table_mut().with_context(|| format!("{}: floppy is not a section", path.display()))?;
    let name = |design: &Design| library::FONTS[design.font.min(library::FONTS.len() - 1)].to_owned();
    let all = |design: &Design| {
        [
            ("color", library::hex(design.color)),
            ("label_type", design.label_type.name().to_lowercase()),
            ("label_color", library::hex(design.label_color)),
            ("label", design.text.trim_end().to_owned()),
            ("font", name(design)),
        ]
    };
    for ((key, new), (_, was)) in all(new).into_iter().zip(all(was)) {
        if new != was {
            own.insert(key.into(), new.into());
        }
    }
    let print = own.clone().try_into().with_context(|| format!("Could not read {}", path.display()))?;
    put(&path, toml::to_string(&about)?.as_bytes())?;
    Ok(Disk { print, ..disk.clone() })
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
    for path in [&disk.image, &disk.image.with_extension("toml")] {
        if let Err(e) = std::fs::remove_file(path) {
            tracing::warn!("{}: {e}", path.display());
        }
    }
}

/// Put `file` on floppies on the desk, which are its `images`, or all of its `download` if there are none.
/// Those that are not there yet.
pub fn save(file: &EmuFile, download: &Path, images: &[PathBuf]) -> Result<Vec<Disk>> {
    save_in(&crate::paths::local_dir(), file, download, images)
}

/// One at a time looks for free names.
static ONE: Mutex<()> = Mutex::new(());

fn save_in(local: &Path, file: &EmuFile, download: &Path, images: &[PathBuf]) -> Result<Vec<Disk>> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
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
    let id = id(file);
    let there: Vec<_> = made_of(local, &id).iter().filter_map(|disk| disk.number).collect();
    let count = floppies.len() as u32;
    let new = (1..).zip(floppies).filter(|(number, _)| !there.contains(number)).collect();
    write(local, file, &id, count, new)
}

/// Extension and data of the disk image `path`.
fn read(path: &PathBuf) -> Result<(String, Vec<u8>)> {
    let extension = Some(release_io::utils::get_ext(path)).filter(|own| !own.is_empty());
    Ok((extension.unwrap_or("bin".into()), std::fs::read(path)?))
}

/// The floppies of the release `id`, wherever they are.
fn made_of(local: &Path, id: &str) -> Vec<Disk> {
    let places = Place::all().map(|place| place.dir(local));
    let boxes = crate::documents::library::directories(&places::shelf(local));
    places.chain(boxes).flat_map(|dir| all(&dir)).filter(|disk| disk.id == id).collect()
}

/// Put disk images on the desk, by number and each with its extension: all that are new of the
/// `count` floppies of the release `id`.
fn write(local: &Path, file: &EmuFile, id: &str, count: u32, new: Vec<(u32, (String, Vec<u8>))>) -> Result<Vec<Disk>> {
    let dir = &Place::Desk.dir(local);
    std::fs::create_dir_all(dir)?;
    let there: Vec<_> = (1..=count).filter(|number| new.iter().all(|(own, _)| own != number)).collect();
    let bases = free_bases(dir, file.game_info.title, count as usize, &there);
    let mut made = Vec::new();
    for (number, (extension, data)) in new {
        let base = &bases[number as usize - 1];
        let texts = |all: &[&str]| all.iter().map(|&s| s.to_owned()).collect();
        let release = Release {
            title: file.game_info.title.to_owned(),
            group: file.game_info.group.to_owned(),
            platforms: texts(&file.platforms),
            categories: texts(&file.categories),
            id: id.to_owned(),
            disk: number,
            disks: count,
            meta: file.meta.iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect(),
        };
        let about = toml::to_string(&BTreeMap::from([("release", release)]))?;
        put(&dir.join(format!("{base}.{extension}")), &data)?;
        put(&dir.join(format!("{base}.toml")), about.as_bytes())?;
        let own = files(dir).remove(base).and_then(|files| of(base, &files).pop());
        made.push(own.with_context(|| format!("Could not keep {base}"))?);
    }
    Ok(made)
}

/// Put `images` of the game `key`, by the disk they are if that is known, on floppies on the desk. At
/// least `of` belong to it. Those that are somewhere already are not made again.
pub fn import(
    local: &Path,
    file: &EmuFile,
    key: &str,
    images: &[(Option<u32>, PathBuf)],
    of: u32,
    batch: &mut Batch,
) -> Result<()> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let id = name(file.game_info.title, key);
    let is_numbered = images.iter().any(|(number, _)| number.is_some());
    let mut floppies = Vec::<(u32, (String, Vec<u8>))>::new();
    let mut images = images.iter().peekable();
    let mut sides = 1;
    while let Some((number, path)) = images.next() {
        let (extension, data) = read(path)?;
        let number = number.unwrap_or(1);
        if extension != "d64" {
            let is_taken = |number: &u32| floppies.iter().any(|(own, _)| own == number);
            let number = (number..).find(|number| !is_taken(number)).expect("without end");
            floppies.push((number, (extension, data)));
            continue;
        }
        sides = 2;
        let is_back = |(own, path): &&(Option<u32>, PathBuf)| {
            number % 2 == 1 && *own == Some(number + 1) && release_io::utils::get_ext(path) == "d64"
        };
        let both = images.peek().filter(|image| is_back(image)).map(|(_, back)| d64::join(&data, &read(back)?.1));
        let is_taken = |number: &u32| floppies.iter().any(|(own, _)| own == number);
        let floppy = (number.div_ceil(2)..).find(|number| !is_taken(number)).expect("without end");
        match both {
            Some(Ok(both)) => {
                images.next();
                floppies.push((floppy, ("dd64".to_owned(), both)));
            }
            _ => floppies.push((floppy, (extension, data))),
        }
    }
    let last = floppies.iter().map(|(number, _)| *number).max().unwrap_or(1);
    // The label has the number of one that has others.
    let is_part = is_numbered && floppies.iter().any(|(_, (extension, _))| extension != "dd64");
    let count = last.max(of.div_ceil(sides)).max(if is_part { 2 } else { 1 });
    let there = made_of(local, &id);
    let all = floppies.len();
    floppies.retain(|(number, (_, data))| {
        let is_it = |disk: &Disk| disk.number == Some(*number) && std::fs::read(&disk.image).is_ok_and(|own| own == *data);
        !there.iter().any(is_it)
    });
    if floppies.len() < all {
        batch.there.push(id.clone());
    }
    batch.disks.extend(write(local, file, &id, count, floppies)?);
    Ok(())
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
    let title = if title.is_empty() || CONTAINER.eq_ignore_ascii_case(&format!("{title}.toml")) { "disk" } else { title };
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
