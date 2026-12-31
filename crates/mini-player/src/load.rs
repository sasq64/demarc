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

use crate::platform::{FALCON_PLATFORM, FASTTRACKER_CORE, PROTRACKER_CORE, Platform, atari_platform};
use crate::roms::{MissingRoms, RomKind};

mod boot;
mod picture;
mod platform;

pub use boot::{Boot, Booted, c64_disk};
pub use picture::*;
use platform::*;

pub enum Loaded {
    Db(Result<Vec<(String, &'static [EmuFile])>>),
    /// A release ready to start, tagged with the load it answers.
    Demo(u32, Result<Box<Demo>>),
    /// A download asked for with [`Loader::fetch`] is in the cache.
    Fetched(Result<()>),
    /// Whether [`Loader::sync_db`] downloaded anything.
    DbSynced(Result<bool>),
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

pub struct Demo {
    pub platform: Platform,
    pub work: WorkFile,
    /// Keys to press, by core frame.
    pub events: Vec<(u32, InputEvent)>,
    /// Title, author and format, a line each; empty for a release without a title.
    pub info: String,
    pub picture: Option<Picture>,
    /// It is a machine without a release, see [`Boot`].
    pub booted: Option<Booted>,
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
            let _ = tx.send(Loaded::Demo(id, prepare(file).and_then(with_core)));
        });
    }

    pub fn boot(&mut self, boot: Boot) {
        self.current += 1;
        let (tx, id) = (self.tx.clone(), self.current);
        std::thread::spawn(move || {
            let _ = tx.send(Loaded::Demo(id, boot::boot(&boot).and_then(with_core)));
        });
    }

    /// Drop what is being loaded.
    pub fn cancel(&mut self) {
        self.current += 1;
    }

    pub fn fetch(&self, url: &'static str) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = release_io::fetch::fetch_url_with_progress(url, &|_, _| {});
            let _ = tx.send(Loaded::Fetched(result.map(|_| ())));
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
pub fn db_overrides() -> &'static HashMap<DemoId, Override> {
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

/// Download the core `demo` needs, if it is not here. A phone has them in the app.
fn with_core(demo: Demo) -> Result<Box<Demo>> {
    let name = demo.platform.info().core;
    if !cfg!(any(target_os = "android", target_os = "ios"))
        && demo.picture.is_none()
        && retro_core::find_core(name).is_none()
    {
        release_io::libloader::get_libretro(name)
            .with_context(|| format!("Could not download the {name} core"))?;
    }
    Ok(Box::new(demo))
}

fn prepare(file: EmuFile) -> Result<Demo> {
    let over = file.demo_id().and_then(|id| db_overrides().get(&id));
    prepare_with(file, over)
}

pub fn release_meta(file: &EmuFile, over: Option<&Override>) -> HashMap<String, String> {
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
pub fn download(
    mut source: FileSource,
    platform: Platform,
    meta: &HashMap<String, String>,
    over: Option<&Override>,
) -> Result<(WorkFile, Platform, PathBuf)> {
    // Open... picked the download already, and one that is kept is here.
    let kept = matches!(&source, FileSource::Path(path) if path.exists());
    if let Some(over) = over.filter(|_| !kept && !meta.contains_key(release_io::ARCHIVE_FILE)) {
        source.apply_override(over);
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

fn set_disk_sound(meta: &mut HashMap<String, String>) {
    if crate::settings::get().disk_sound {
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
}

/// What `work` does not say.
fn set_defaults(platform: Platform, work: &mut WorkFile) {
    for (key, val) in (platform.info().default_meta)() {
        if !work.has_meta(key) {
            work.set_meta(key, val);
        }
    }
}

fn prepare_with(file: EmuFile, over: Option<&Override>) -> Result<Demo> {
    let mut meta = release_meta(&file, over);
    let settings = crate::settings::get();
    if !settings.fast_load {
        meta.entry("c64_fast_load".into())
            .or_insert_with(|| "disabled".into());
    }
    set_disk_sound(&mut meta);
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
    set_defaults(platform, &mut work);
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
        booted: None,
    })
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
    let platform = Platform::of(file).name(file);
    let format = format!("{platform} {category}");
    format!("\"{title}\"\n{group}{year}\n{}", format.trim())
        .trim_end()
        .to_owned()
}

#[cfg(test)]
#[path = "tests/load_tests.rs"]
mod tests;
