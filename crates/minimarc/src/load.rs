//! The slow parts of getting something on screen — parsing the database,
//! downloading and unpacking a release — on threads of their own.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};

use anyhow::{Context, Result, bail};
use database::csdb_latest;
use database::emu_file::{DemoId, EmuFile, FileSource, GameInfo, Override, UrlList};
use database::files::{DbFilter, collect_db};
use database::overrides;
use regex::Regex;
use release_io::release_override::apply_override_meta;
use release_io::workfile::WorkFile;
use release_io::{amiga, amstrad, atari_st, atari_xl, dos, spectrum, tic80};
use retro_core::backend::InputEvent;

use crate::roms::{MissingRoms, RomKind};

pub enum Loaded {
    Db(Result<Vec<(String, &'static [EmuFile])>>),
    /// A release ready to start, tagged with the load it answers.
    Demo(u32, Result<Box<Demo>>),
    /// A download asked for with [`Loader::fetch`] is in the cache.
    Fetched(Result<()>),
    /// What [`Loader::create`] made.
    #[cfg(feature = "quest")]
    Created(Result<Vec<crate::disks::Disk>>),
    /// Whether [`Loader::sync_db`] downloaded anything.
    DbSynced(Result<bool>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    C64,
    Amiga,
    Dos,
    AtariSt,
    AtariXl,
    Spectrum,
    Cpc,
    Tic80,
    /// A picture, shown without a core.
    Picture,
    /// A module, played by the tracker core named.
    Tracker(&'static str),
}

const DOS_PLATFORM: &str = "MS-Dos";
const FALCON_PLATFORM: &str = "Atari Falcon";
const ATARI_PLATFORMS: [&str; 2] = ["Atari ST", FALCON_PLATFORM];
const ATARI_XL_PLATFORM: &str = "Atari XL";
const SPECTRUM_PLATFORM: &str = "ZX Spectrum";
const CPC_PLATFORM: &str = "Amstrad CPC";
const TIC80_PLATFORM: &str = "Tic-80";
const ADAPTIVE_CYCLES: u32 = 50_000;
const PROTRACKER_CORE: &str = "pt2clone";
const FASTTRACKER_CORE: &str = "ft2clone";

impl Platform {
    pub(crate) fn of(file: &EmuFile) -> Self {
        let is = |cats: &[&str]| file.categories.iter().any(|c| cats.contains(c));
        if file.platforms.contains(&"C64") {
            Platform::C64
        } else if is(&["Music", "Tracked Music"]) {
            // Settled once the module is unpacked, see `unpack_for`.
            Platform::Tracker(PROTRACKER_CORE)
        } else if is(&["Graphics"]) {
            Platform::Picture
        } else if amiga_platform(file).is_some() {
            Platform::Amiga
        } else if file.platforms.contains(&DOS_PLATFORM) {
            Platform::Dos
        } else if atari_platform(file).is_some() {
            Platform::AtariSt
        } else if file.platforms.contains(&SPECTRUM_PLATFORM) {
            Platform::Spectrum
        } else if file.platforms.contains(&ATARI_XL_PLATFORM) {
            Platform::AtariXl
        } else if file.platforms.contains(&CPC_PLATFORM) {
            Platform::Cpc
        } else if file.platforms.contains(&TIC80_PLATFORM) {
            Platform::Tic80
        } else {
            Platform::C64
        }
    }

    pub fn core(self) -> &'static str {
        match self {
            Platform::C64 | Platform::Picture => "vice_x64sc",
            Platform::Amiga => amiga::CORE_NAME_AMIBERRY,
            Platform::Dos => dos::CORE_NAME_DOSBOX,
            Platform::AtariSt => atari_st::CORE_NAME_HATARI,
            Platform::AtariXl => atari_xl::CORE_NAME_ATARIXL,
            Platform::Spectrum => spectrum::CORE_NAME_FUSE,
            Platform::Cpc => amstrad::CORE_NAME_CAP32,
            Platform::Tic80 => tic80::CORE_NAME_TIC80,
            Platform::Tracker(core) => core,
        }
    }

    pub fn system_dir(self, work: &WorkFile) -> Result<PathBuf> {
        Ok(match self {
            Platform::Amiga => amiga::amiga_system_dir(),
            // dosbox-pure searches all of it for sound fonts and ROMs.
            Platform::Dos => retro_core::system_dir().join("dos"),
            Platform::AtariSt => crate::tos::system_dir(&machine(work))?,
            _ => retro_core::system_dir().to_owned(),
        })
    }
}

/// The tracker core that loads `path`, by its type at either end of the name.
fn tracker_core(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_str()?.to_lowercase();
    let named = |exts: &[&str]| {
        exts.iter()
            .any(|e| name.ends_with(&format!(".{e}")) || name.starts_with(&format!("{e}.")))
    };
    if named(&["mod", "stk", "nst", "m15"]) {
        Some(PROTRACKER_CORE)
    } else if named(&["xm", "ft", "s3m", "stm", "fst", "digi", "bem"]) {
        Some(FASTTRACKER_CORE)
    } else {
        None
    }
}

/// How good a picture `path` looks to be, lower is better: an IFF first, a
/// jpeg last, as it is most often a photo of the screen.
fn picture_rank(path: &Path) -> Option<u8> {
    let ext = path.extension()?.to_str()?.to_lowercase();
    match ext.as_str() {
        "iff" | "ilbm" | "lbm" => Some(0),
        "png" | "bmp" | "gif" | "tga" | "tif" | "tiff" => Some(1),
        "jpg" | "jpeg" => Some(2),
        _ => {
            let head = release_io::utils::read_header(path, 12).ok()?;
            (head.len() == 12 && &head[..4] == b"FORM" && &head[8..] == b"ILBM").then_some(0)
        }
    }
}

/// The files under `path`, or `path` itself, shallowest first.
pub fn files_in(path: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut dirs = vec![path.to_owned()];
    while !dirs.is_empty() {
        let mut next = vec![];
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                if dir.is_file() {
                    out.push(dir);
                }
                continue;
            };
            let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
            entries.sort();
            for entry in entries {
                if entry.is_dir() {
                    next.push(entry);
                } else {
                    out.push(entry);
                }
            }
        }
        dirs = next;
    }
    out
}

/// A picture as RGBA pixels.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
    /// Set when the colors cycle.
    pub cycle: Option<ilbm::ColorCycle>,
}

impl Picture {
    /// Step the color cycling one frame. Whether the pixels changed.
    pub fn advance(&mut self) -> bool {
        let Some(cycle) = self.cycle.as_mut() else {
            return false;
        };
        let Some(elapsed) = cycle.advance() else {
            return false;
        };
        cycle.render(elapsed, &mut self.pixels);
        true
    }
}

fn decode_picture(path: &Path) -> Result<Picture> {
    let bytes = std::fs::read(path)?;
    let img = match ilbm::load_from_memory(&bytes) {
        Ok(img) => img,
        Err(_) => image::load_from_memory(&bytes)
            .with_context(|| format!("Could not decode {}", path.display()))?
            .into_rgba8(),
    };
    let (width, height) = img.dimensions();
    let pixels = img
        .into_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| u32::from_ne_bytes([px[0], px[1], px[2], 255]))
        .collect();
    let cycle = ilbm::load_indexed_from_memory(&bytes)
        .ok()
        .map(ilbm::ColorCycle::new)
        .filter(|c| !c.ranges.is_empty());
    Ok(Picture {
        width,
        height,
        pixels,
        cycle,
    })
}

/// "Amiga" or "Amiga AGA", when that is what `file` is for.
fn amiga_platform(file: &EmuFile) -> Option<&'static str> {
    file.platforms
        .iter()
        .copied()
        .find(|p| p.starts_with("Amiga"))
}

/// "Atari ST" or "Atari Falcon", when that is what `file` is for.
fn atari_platform(file: &EmuFile) -> Option<&'static str> {
    ATARI_PLATFORMS
        .into_iter()
        .find(|p| file.platforms.contains(p))
}

/// The Atari `work` runs on.
fn machine(work: &WorkFile) -> String {
    work.get_meta_or("hatari_machinetype", "")
}

/// The Atari `file` runs on, as far as it shows before it is unpacked.
fn expected_machine(file: &EmuFile, over: Option<&Override>) -> &'static str {
    let given = over.and_then(|o| o.meta.get("hatari_machinetype"));
    let falcon = match given {
        Some(machine) => *machine == "falcon",
        None => atari_platform(file) == Some(FALCON_PLATFORM),
    };
    if falcon { "falcon" } else { "st" }
}

pub struct Demo {
    pub platform: Platform,
    pub work: WorkFile,
    /// Keys to press, by core frame.
    pub events: Vec<(u32, InputEvent)>,
    /// Title, author and format, a line each; empty for a release without a title.
    pub info: String,
    pub picture: Option<Picture>,
}

pub struct Loader {
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
    /// The most recent demo load; results of older ones are dropped.
    current: u32,
}

impl Loader {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx, current: 0 }
    }

    /// Read each of `paths` that exists; the first is required.
    pub fn load_db(&self, paths: Vec<PathBuf>) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Loaded::Db(read_dbs(&paths)));
        });
    }

    /// Download what the release has newer into `dir`, then [`Loader::load_db`].
    /// `asked` (the Settings button) reports how the download went and loads
    /// only if something changed.
    pub fn sync_db(&self, dir: PathBuf, paths: Vec<PathBuf>, asked: bool) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let synced = crate::dbsync::sync(&dir);
            if asked {
                let changed = matches!(synced, Ok(true));
                let _ = tx.send(Loaded::DbSynced(synced));
                if !changed {
                    return;
                }
            } else if let Err(e) = synced {
                tracing::warn!("{e:#}");
                if !paths[0].is_file() {
                    let e = e.context("Could not download the databases");
                    let _ = tx.send(Loaded::Db(Err(e)));
                    return;
                }
            }
            let _ = tx.send(Loaded::Db(read_dbs(&paths)));
        });
    }

    pub fn load_demo(&mut self, file: EmuFile) {
        self.current += 1;
        let (tx, id) = (self.tx.clone(), self.current);
        std::thread::spawn(move || {
            let _ = tx.send(Loaded::Demo(id, prepare(file).map(Box::new)));
        });
    }

    pub fn fetch(&self, url: &'static str) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = release_io::fetch::fetch_url_with_progress(url, &|_, _| {});
            let _ = tx.send(Loaded::Fetched(result.map(|_| ())));
        });
    }

    /// Download `file` and keep it on floppies.
    #[cfg(feature = "quest")]
    pub fn create(&self, file: EmuFile) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Loaded::Created(create(file)));
        });
    }

    pub fn poll(&mut self) -> Option<Loaded> {
        loop {
            match self.rx.try_recv().ok()? {
                Loaded::Demo(id, _) if id != self.current => {}
                loaded => return Some(loaded),
            }
        }
    }
}

fn read_dbs(paths: &[PathBuf]) -> Result<Vec<(String, &'static [EmuFile])>> {
    paths
        .iter()
        .enumerate()
        .filter(|(i, path)| *i == 0 || path.is_file())
        .map(|(_, path)| read_db(path))
        .collect()
}

fn read_db(path: &std::path::Path) -> Result<(String, &'static [EmuFile])> {
    // Other dbs ship already cut down to what is worth watching.
    let include = match path.file_stem().and_then(|s| s.to_str()) {
        Some("csdb") => vec![Regex::new(&format!(
            "^category:({})$",
            csdb_latest::CATEGORIES.join("|")
        ))?],
        _ => vec![],
    };
    let filter = DbFilter {
        include: &include,
        exclude: &[],
    };
    let mut files = vec![];
    let name = collect_db(path, &filter, &mut files)?;
    // Lower rank is better; 0 is unrated.
    files.sort_by_key(|f| {
        let demo = matches!(f.game_info.category, "Demo" | "One-File Demo");
        (f.game_info.rank == 0, f.game_info.rank, !demo)
    });
    Ok((name, files.leak()))
}

/// The csdb and demozoo entries of `overrides.toml`, read when the first
/// release is loaded.
fn db_overrides() -> &'static HashMap<DemoId, Override> {
    static OVERRIDES: OnceLock<HashMap<DemoId, Override>> = OnceLock::new();
    OVERRIDES.get_or_init(|| {
        let mut all = HashMap::new();
        for db in ["csdb", "zoo"] {
            match overrides::load_default_for(Some(db), crate::key_table::key_by_name) {
                Ok(found) => all.extend(found),
                Err(e) => tracing::warn!("{e:#}"),
            }
        }
        all
    })
}

fn prepare(file: EmuFile) -> Result<Demo> {
    let over = file.demo_id().and_then(|id| db_overrides().get(&id));
    prepare_with(file, over)
}

#[cfg(feature = "quest")]
fn create(file: EmuFile) -> Result<Vec<crate::disks::Disk>> {
    let over = file.demo_id().and_then(|id| db_overrides().get(&id));
    let meta = release_meta(&file, over);
    let (work, _, path) = download(file.path.clone(), Platform::of(&file), &meta, over)?;
    // What is done to the files in it is done again when it is loaded.
    let changed = over.is_some_and(|o| o.boot_file.is_some() || !o.patches.is_empty());
    let images = if changed { Vec::new() } else { disk_images(&work)? };
    crate::disks::save(&file, &path, &images)
}

/// The disk images an emulator gets with `work`.
#[cfg(feature = "quest")]
fn disk_images(work: &WorkFile) -> Result<Vec<PathBuf>> {
    if work.path.extension().is_some_and(|e| e == "m3u") {
        let files = release_io::m3u::M3u::from_file(&work.path)?.files;
        return Ok(files.iter().map(|file| work.path.with_file_name(file)).collect());
    }
    Ok(Some(work.path.clone()).filter(|path| crate::disks::is_image(path)).into_iter().collect())
}

fn release_meta(file: &EmuFile, over: Option<&Override>) -> HashMap<String, String> {
    let mut meta: HashMap<String, String> = file
        .meta_strings()
        .map(|(k, v)| (k.to_owned(), v.into_owned()))
        .collect();
    if over.is_some_and(|o| o.sfx) {
        meta.insert(release_io::SFX.into(), "true".into());
    }
    meta
}

/// Download and unpack what `source` has. Also the download itself.
fn download(
    mut source: FileSource,
    platform: Platform,
    meta: &HashMap<String, String>,
    over: Option<&Override>,
) -> Result<(WorkFile, Platform, PathBuf)> {
    // Open... picked the download already, and one that is kept is here.
    let kept = matches!(&source, FileSource::Path(path) if path.exists());
    let over_dl = over.filter(|_| !kept && !meta.contains_key(release_io::ARCHIVE_FILE));
    if let Some(url) = over_dl.and_then(|o| o.download_url) {
        source = FileSource::Url(UrlList::one(url));
    } else if let Some(name) = over_dl.and_then(|o| o.download) {
        source.pick_download(name);
    }
    loop {
        let mut attempt = source.clone();
        let (path, used) = attempt.resolve_with_progress(&|_, _| {})?;
        let err = match unpack_for(platform, path, meta, over) {
            Ok((work, found)) => return Ok((work, found, path.clone())),
            Err(e) => e,
        };
        // Try the release's other downloads before giving up.
        let FileSource::Url(urls) = &source else {
            return Err(err);
        };
        let rest: Vec<_> = urls.iter().filter(|u| !used.contains(u)).collect();
        if rest.is_empty() || rest.len() == urls.as_slice().len() {
            return Err(err);
        }
        tracing::warn!("{err:#}; trying the next download");
        source = FileSource::Url(UrlList::from(rest));
    }
}

fn prepare_with(file: EmuFile, over: Option<&Override>) -> Result<Demo> {
    let mut meta = release_meta(&file, over);
    let settings = crate::settings::get();
    if !settings.fast_load {
        meta.entry("c64_fast_load".into())
            .or_insert_with(|| "disabled".into());
    }
    if settings.disk_sound {
        meta.entry("vice_drive_sound_emulation".into())
            .or_insert_with(|| "20%".into());
        meta.entry("cap32_floppy_sound".into())
            .or_insert_with(|| "enabled".into());
    } else {
        for key in [
            "vice_drive_sound_emulation",
            "amiberry_floppy_sound",
            "cap32_floppy_sound",
        ] {
            meta.insert(key.into(), "disabled".into());
        }
    }
    if settings.autoplay {
        for key in ["pt2clone_song_end", "ft2clone_song_end"] {
            meta.insert(key.into(), "shutdown".into());
        }
    }
    csdb_latest::add_page_tags(&mut meta);
    let platform = Platform::of(&file);
    match platform {
        Platform::Amiga => check_kickstarts()?,
        Platform::AtariSt => crate::tos::check_tos(expected_machine(&file, over))?,
        _ => {}
    }
    let (mut work, platform, _) = download(file.path.clone(), platform, &meta, over)?;
    let mut events = vec![];
    if let Some(over) = over {
        // Again, so it also beats what `prepare` derived.
        apply_override_meta(&mut work, over);
        events.extend_from_slice(&over.events);
    }
    events.extend(release_io::c64::boot_events(&work));
    let defaults = match platform {
        Platform::Amiga => amiga::default_meta(),
        Platform::Dos => dos::default_meta(),
        Platform::AtariSt => atari_st::default_meta(),
        Platform::AtariXl => atari_xl::default_meta(),
        Platform::Spectrum => spectrum::default_meta(),
        Platform::Cpc => amstrad::default_meta(),
        _ => HashMap::new(),
    };
    for (key, val) in defaults {
        if !work.has_meta(key) {
            work.set_meta(key, val);
        }
    }
    if platform == Platform::Dos {
        cap_cycles(&mut work);
    }
    let info = info_text(&file);
    let picture = match platform {
        Platform::Picture => Some(decode_picture(&work.path)?),
        _ => None,
    };
    Ok(Demo {
        platform,
        work,
        events,
        info,
        picture,
    })
}

/// Make a fixed speed a phone may not reach the limit of an adaptive one.
/// Slower ones are left exact, as what they are for is timing.
fn cap_cycles(work: &mut WorkFile) {
    let cycles = work.get_meta_or("dosbox_pure_cycles", "");
    if cycles.parse().is_ok_and(|n: u32| n >= ADAPTIVE_CYCLES) {
        work.set_meta("dosbox_pure_cycles", "max");
        work.set_meta("dosbox_pure_cycles_max", cycles);
    }
}

fn check_kickstarts() -> Result<()> {
    let dir = amiga::amiga_system_dir();
    if let Err(e) = RomKind::Kickstart.import() {
        tracing::warn!("Could not import Kickstarts: {e:#}");
    }
    let missing = crate::amiga::missing_kickstarts(&dir);
    if !missing.is_empty() {
        let names: Vec<_> = missing.iter().map(|rom| rom.version).collect();
        return Err(MissingRoms {
            kind: RomKind::Kickstart,
            names: names.join(", "),
        }
        .into());
    }
    Ok(())
}

fn unpack_for(
    platform: Platform,
    path: &std::path::Path,
    meta: &HashMap<String, String>,
    over: Option<&Override>,
) -> Result<(WorkFile, Platform)> {
    let mut work = release_io::unpack_release(path, meta)
        .with_context(|| format!("Could not unpack {}", path.display()))?;
    if let Some(over) = over {
        release_io::apply_override(&mut work, over, &retro_core::system_dir())?;
    }
    match platform {
        Platform::C64 => {
            if !release_io::c64::prepare(&mut work, false, false)? && !sid_to_prg(&mut work)? {
                bail!("Nothing in this release runs on a C64");
            }
        }
        Platform::Amiga => {
            if !amiga::prepare(&mut work, &amiga::AmigaOpts::default())? {
                bail!("Nothing in this release runs on an Amiga");
            }
        }
        Platform::Dos => {
            if !dos::prepare(&mut work, dos::Accept::Programs)? {
                bail!("Nothing in this release runs in DOS");
            }
        }
        Platform::AtariSt => {
            if !atari_st::prepare(&mut work, false)? {
                bail!("Nothing in this release runs on an Atari ST");
            }
        }
        Platform::AtariXl => {
            if !atari_xl::prepare(&mut work)? {
                bail!("Nothing in this release runs on an Atari XL");
            }
        }
        Platform::Spectrum => {
            if !spectrum::prepare(&mut work)? {
                bail!("Nothing in this release runs on a ZX Spectrum");
            }
        }
        Platform::Cpc => {
            if !amstrad::prepare(&mut work)? {
                bail!("No Amstrad CPC disk in this release");
            }
        }
        Platform::Tic80 => {
            if !tic80::prepare(&mut work)? {
                bail!("No TIC-80 cartridge in this release");
            }
        }
        Platform::Picture => {
            let Some(found) = files_in(&work.path)
                .into_iter()
                .filter_map(|p| Some((picture_rank(&p)?, p)))
                .min_by_key(|(rank, _)| *rank)
            else {
                bail!("No picture in this release");
            };
            work.path = found.1;
        }
        Platform::Tracker(_) => {
            let Some((core, path)) = files_in(&work.path)
                .into_iter()
                .find_map(|p| Some((tracker_core(&p)?, p)))
            else {
                bail!("No ProTracker or Fasttracker module in this release");
            };
            work.path = path;
            return Ok((work, Platform::Tracker(core)));
        }
    }
    Ok((work, platform))
}

/// Turn the first SID tune in `work` into a program that plays it.
fn sid_to_prg(work: &mut WorkFile) -> Result<bool> {
    let is_sid = |p: &Path| {
        p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sid"))
            || release_io::utils::read_header(p, 4)
                .is_ok_and(|h| h == b"PSID" || h == b"RSID")
    };
    let Some(sid) = files_in(&work.path).into_iter().find(|p| is_sid(p)) else {
        return Ok(false);
    };
    let data = std::fs::read(&sid)?;
    let tune = psid64::SidFile::parse(&data)?;
    let prg = psid64::Psid64::default().convert_tune(&tune, None)?.prg;
    if work.temp_dir.is_none() {
        work.temp_dir = Some(tempfile::Builder::new().prefix("minimarc-").tempdir()?);
    }
    let name = Path::new(sid.file_name().unwrap_or_default()).with_extension("prg");
    let path = work.temp_dir.as_ref().unwrap().path().join(name);
    std::fs::write(&path, prg)?;
    work.path = path;
    if tune.sid_model == psid64::SidModel::Mos6581 {
        work.set_meta("vice_sid_model", "6581");
    }
    Ok(true)
}

fn info_text(file: &EmuFile) -> String {
    let GameInfo {
        title,
        group,
        category,
        ..
    } = file.game_info;
    if title.is_empty() {
        return String::new();
    }
    let year = match file.game_info.year() {
        0 => String::new(),
        year => format!(" ({year})"),
    };
    let platform = match Platform::of(file) {
        Platform::C64 => "C64",
        Platform::Dos => "MS-DOS",
        Platform::AtariSt => atari_platform(file).unwrap_or(""),
        Platform::AtariXl => ATARI_XL_PLATFORM,
        Platform::Spectrum => SPECTRUM_PLATFORM,
        Platform::Cpc => CPC_PLATFORM,
        Platform::Tic80 => "TIC-80",
        _ => amiga_platform(file).unwrap_or(""),
    };
    let format = format!("{platform} {category}");
    format!("\"{title}\"\n{group}{year}\n{}", format.trim())
        .trim_end()
        .to_owned()
}

#[cfg(test)]
#[path = "tests/load_tests.rs"]
mod tests;
