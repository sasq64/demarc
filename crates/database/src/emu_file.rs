use anyhow::{Result, anyhow, bail};
use release_io::SongName;
use release_io::fetch::is_download_cached;
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::HashSet,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use tracing::warn;
use url::Url;

use crate::fetch::{OnProgress, fetch_url_with_progress};

pub struct DownloadCounter {
    pub downloads_in_progress: AtomicUsize,
}

impl DownloadCounter {
    pub fn started(&self) {
        self.downloads_in_progress.fetch_add(1, Ordering::Relaxed);
    }
    pub fn ended(&self) {
        let _ = self
            .downloads_in_progress
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                Some(n.saturating_sub(1))
            });
    }
}

pub static DOWNLOAD_COUNTER: DownloadCounter = DownloadCounter {
    downloads_in_progress: AtomicUsize::new(0),
};

// `Override` and `Patch` live beside the systems that consume them.
pub use release_io::{Override, Patch};

// The byte gauge itself lives with the only thing that writes it, `fetch`.
pub use release_io::fetch::bytes_in_progress;

/// A release id, which is only unique within the db it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DemoId {
    pub db: &'static str,
    pub id: u32,
}

impl DemoId {
    /// `db` is a db name (`Demozoo`, `csdb.txt`) or an overrides section (`zoo`);
    /// None for a db that has no ids to key on.
    pub fn new(db: &str, id: u32) -> Option<Self> {
        let stem = db.split('.').next().unwrap_or("");
        let db = match stem.to_ascii_lowercase().as_str() {
            "zoo" | "demozoo" => "zoo",
            "csdb" => "csdb",
            _ => return None,
        };
        Some(Self { db, id })
    }
}

/// The download URLs of one release, kept as the `&'static str` slices they
/// were parsed out of rather than as [`Url`]s.
///
/// A db is mostly URLs — one line often carries several — and a parsed [`Url`]
/// costs a `String` plus the byte offsets into it, where the text it was sliced
/// out of is already `'static` and alive for the whole run (see [`EmuFile`]).
/// So the URLs are parsed once on the way in, to warn about and drop anything
/// that isn't one, and the text of the survivors is what gets kept.
///
/// Nearly everything downstream wants that text and nothing more, fetching
/// included — though what actually reaches the download cache is normalized
/// first, see [`cache_keys`]. The one caller that needs to take a URL apart
/// parses on demand — see [`Self::urls`].
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct UrlList(Box<[&'static str]>);

impl UrlList {
    /// The URLs of a db `download` field: `;`-separated, with anything that
    /// doesn't parse as a URL logged and left out. An empty list means the
    /// entry has nothing to fetch and is dropped by the caller.
    pub fn parse_field(field: &'static str) -> Self {
        let urls = field.split(';').filter(|p| match Url::parse(p) {
            Ok(_) => true,
            Err(err) => {
                warn!("Skipping unparseable URL {p:?}: {err}");
                false
            }
        });
        Self(boxed(urls))
    }

    /// A list of the one URL that was picked out of a longer one, so a load
    /// fetches that and nothing else.
    pub fn one(url: &'static str) -> Self {
        Self(Box::new([url]))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn first(&self) -> Option<&'static str> {
        self.get(0)
    }

    pub fn get(&self, index: usize) -> Option<&'static str> {
        self.0.get(index).copied()
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &'static str> + '_ {
        self.0.iter().copied()
    }

    pub fn as_slice(&self) -> &[&'static str] {
        &self.0
    }
}

impl From<Vec<&'static str>> for UrlList {
    fn from(urls: Vec<&'static str>) -> Self {
        Self(boxed(urls))
    }
}

/// Where an [`EmuFile`]'s data comes from: either an already-local path or one
/// or more remote URLs that are downloaded on demand (see [`FileSource::resolve`]).
#[derive(Clone, Debug)]
pub enum FileSource {
    Url(UrlList),
    Path(PathBuf),
}

impl Default for FileSource {
    fn default() -> Self {
        FileSource::Path(PathBuf::new())
    }
}

impl From<PathBuf> for FileSource {
    fn from(path: PathBuf) -> Self {
        FileSource::Path(path)
    }
}

impl From<&Path> for FileSource {
    fn from(path: &Path) -> Self {
        FileSource::Path(path.to_owned())
    }
}

/// The lowercase extension of a URL's *path*, so a `?query` or `#fragment`
/// trailing the file name can't be mistaken for one.
fn url_extension(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    Path::new(url.path())
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
}

/// The file name at the end of a URL's *path*, percent-decoded, so it can be
/// compared with the name an override names. `None` for a URL with no path at
/// all, e.g. `https://example.com`.
pub fn url_file_name(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    let name = Path::new(url.path()).file_name()?.to_str()?;
    Some(
        percent_encoding::percent_decode_str(name)
            .decode_utf8_lossy()
            .into_owned(),
    )
}

/// Whether `url` ends with `name` at a path boundary, matched on the
/// percent-decoded URL and ignoring case, so an override can name a file
/// plainly (`inside.zip`) or with as much of the path before it as it takes to
/// be unambiguous (`mekka/inside.zip`).
fn url_ends_with(url: &str, name: &str) -> bool {
    let url = percent_encoding::percent_decode_str(url)
        .decode_utf8_lossy()
        .to_ascii_lowercase();
    url.strip_suffix(&name.to_ascii_lowercase())
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('/'))
}

fn is_disk_image_url(url: &str) -> bool {
    const DISK_IMAGE_EXTENSIONS: [&str; 12] = [
        "d64", "d81", "adf", "dms", "msa", "st", "stx", "dim", "atr", "xex", "cue", "chd",
    ];
    url_extension(url).is_some_and(|e| DISK_IMAGE_EXTENSIONS.contains(&e.as_str()))
}

/// A song in `urls` and the file it needs beside it, if both are there. They
/// are no use apart, and stems can't tell them from alternatives (`a.sng` and
/// `a.ins`), so they are fetched together like the disks of a set.
fn song_files<'a>(urls: &[&'a str]) -> Option<[&'a str; 2]> {
    urls.iter().find_map(|&url| {
        let name = url_file_name(url)?;
        let secondary = SongName::parse(&name)?.secondary()?;
        let other = urls
            .iter()
            .find(|u| url_file_name(u).is_some_and(|n| n.eq_ignore_ascii_case(&secondary)))?;
        Some([url, *other])
    })
}

/// The file name of a disk image URL without its extension, lowercased — what
/// tells two copies of one disk apart from two disks of one set.
///
/// Demozoo lists both `Andromeda-dos.adf` and `ANDROMEDA-DOS.dms` for D.O.S. by
/// Andromeda: one disk, twice, in two archive formats. A real multi-disk set
/// numbers or names its disks apart instead, so their stems differ. A URL with
/// no file name at all keeps the whole URL, which groups with nothing.
fn disk_stem(url: &str) -> String {
    let name = url_file_name(url).unwrap_or_else(|| url.to_owned());
    let stem = Path::new(&name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&name);
    stem.to_ascii_lowercase()
}

/// One way of getting at a release's data, as [`release_downloads`] reads the
/// `download` field: a whole disk set, or a single file.
#[derive(Debug, PartialEq, Eq)]
pub enum Download<'a> {
    /// A disk set: one entry per disk, each holding that disk's alternatives
    /// best first. Every disk has to land — half a set won't boot — so the
    /// alternatives are what a dead link falls back on, and they are fetched
    /// side by side into one directory.
    Disks(Vec<Vec<&'a str>>),
    /// A single file: an archive, an executable, whatever the release ships as.
    File(&'a str),
}

impl Download<'_> {
    /// What to call this download in a log line.
    fn label(&self) -> String {
        match self {
            Download::File(url) => (*url).to_owned(),
            Download::Disks(disks) => match disks.split_first() {
                Some((first, [])) => first[0].to_owned(),
                Some((first, rest)) => format!("{} (+{} disks)", first[0], rest.len()),
                None => String::new(),
            },
        }
    }
}

/// The downloads of one release, in the order they are worth trying.
///
/// A `download` field mixes three things: the release itself, extras (music
/// rips, scans, ...), and alternative copies of the release — a mirror, a
/// reupload, the same demo packed as `.adf` and as `.dms`. Alternatives and the
/// disks of a set look alike and want opposite handling, so they are told apart
/// by [`disk_stem`]: same stem, same disk.
///
/// If any URL is a disk image the release is disk based, and those images make
/// up the first attempt, one disk per distinct stem. Everything that isn't a
/// disk image then follows as an attempt of its own, so a release whose disk
/// links have all died still loads from the `.zip` beside them.
///
/// Disk images are kept whatever their format, since the disks of one set may
/// well be archived differently: Hardwired by The Silents & Crionics has side A
/// as a `.dms` and side B as an `.adf`, and keying on the extension alone would
/// silently fetch only one of the two.
///
/// Known extras are left out: they are never the release, and loading the
/// soundtrack because the demo 404'd is worse than failing. Dropping everything
/// would leave nothing to fetch at all, so a filter that empties the list is
/// itself dropped and every URL becomes an attempt.
///
/// Last come the disks of a multi-disk set one by one, since two differently
/// named images may just as well be the same disk from two archives.
pub fn release_downloads<'a>(urls: &[&'a str]) -> Vec<Download<'a>> {
    /// Extensions that are never the main file of a release.
    const IGNORED_EXTENSIONS: [&str; 3] = ["sid", "pdf", "rtf"];

    if let Some(files) = song_files(urls) {
        return vec![Download::Disks(files.map(|url| vec![url]).into())];
    }

    let mut disks: Vec<(String, Vec<&'a str>)> = Vec::new();
    for url in urls.iter().copied().filter(|u| is_disk_image_url(u)) {
        let stem = disk_stem(url);
        match disks.iter_mut().find(|(s, _)| *s == stem) {
            Some((_, alternatives)) => alternatives.push(url),
            None => disks.push((stem, vec![url])),
        }
    }

    let singles: Vec<Download<'a>> = match disks.len() {
        0 | 1 => Vec::new(),
        _ => disks
            .iter()
            .map(|(_, disk)| Download::Disks(vec![disk.clone()]))
            .collect(),
    };
    let mut downloads = Vec::new();
    if !disks.is_empty() {
        downloads.push(Download::Disks(
            disks.into_iter().map(|(_, disk)| disk).collect(),
        ));
    }
    downloads.extend(
        urls.iter()
            .copied()
            .filter(|u| !is_disk_image_url(u))
            .filter(|u| !url_extension(u).is_some_and(|e| IGNORED_EXTENSIONS.contains(&e.as_str())))
            .map(Download::File),
    );
    if downloads.is_empty() {
        downloads = urls.iter().copied().map(Download::File).collect();
    }
    downloads.extend(singles);
    downloads
}

/// The URLs of [`release_downloads`] one by one, best first, without the
/// extras that are never the release.
pub fn viable_downloads<'a>(urls: &[&'a str]) -> Vec<&'a str> {
    let mut out: Vec<&'a str> = vec![];
    for download in release_downloads(urls) {
        let found = match download {
            Download::File(url) => vec![url],
            Download::Disks(disks) => disks.into_iter().flatten().collect(),
        };
        for url in found {
            if !out.contains(&url) {
                out.push(url);
            }
        }
    }
    out
}

/// Download the first of `urls` that succeeds, using `fetch` for each attempt.
///
/// The URLs grouped together here are alternatives — a mirror, a reupload, the
/// same file under a second link class — so a link that is dead, 404s or times
/// out only rules out that one URL. Every failure is logged and the last one is
/// returned if none of them work; with nothing downloaded the caller has only
/// one failure to report, and the last is the one that ran out of alternatives.
///
/// Note that each URL is itself tried against every mirror its link class has
/// (see [`crate::fetch`]); reaching the next URL here means all of those failed.
///
/// `fetch` is a parameter so the walk can be tested without a network.
fn fetch_first_available(
    urls: &[impl AsRef<str>],
    fetch: &mut impl FnMut(&str) -> Result<PathBuf>,
) -> Result<PathBuf> {
    let mut last_error = None;
    for url in urls {
        let url = url.as_ref();
        match fetch(url) {
            Ok(path) => return Ok(path),
            Err(e) => {
                warn!("download failed for {url}: {e:#}");
                last_error = Some(e);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow!("no download url")))
}

/// Fetch everything one [`Download`] needs, and report where it landed: the
/// file itself for a [`Download::File`], or a directory holding one file per
/// disk for a [`Download::Disks`].
///
/// A disk falls back through its own alternatives, but a disk that can't be
/// fetched at all fails the whole set: half a set won't boot, and the caller
/// has other downloads to fall back on.
///
/// `fetch` is told whether to report progress for the URL it is given.
fn fetch_download(
    download: &Download<'_>,
    fetch: &mut impl FnMut(&str, bool) -> Result<PathBuf>,
) -> Result<PathBuf> {
    // Normalized rather than passed on as they are stored — see `cache_keys`
    // for why the cache wants that form.
    match download {
        Download::File(url) => fetch(&cache_key(url), true),
        Download::Disks(disks) => {
            let mut files = Vec::with_capacity(disks.len());
            for alternatives in disks {
                // A disk set is several downloads in a row, so nothing is
                // reported: forwarding each one's byte count would restart the
                // progress bar on every disk.
                files.push(fetch_first_available(
                    &cache_keys(alternatives),
                    &mut |url| fetch(url, false),
                )?);
            }
            crate::fetch::gather_files(&files)
        }
    }
}

/// Download the first of `downloads` that succeeds, using `fetch` for each URL.
///
/// The attempts [`release_downloads`] builds are alternative ways of getting
/// the same release, so a whole attempt failing — every disk alternative and
/// every mirror under it — only rules out that attempt. As in
/// [`fetch_first_available`], the last failure is the one reported.
fn fetch_release(
    downloads: &[Download<'_>],
    mut fetch: impl FnMut(&str, bool) -> Result<PathBuf>,
) -> Result<(PathBuf, Vec<String>)> {
    let failed = RefCell::new(HashSet::new());
    let fetched = RefCell::new(Vec::new());
    // Wrap fetch() with inspection code to report failures
    let mut fetch = |url: &str, report: bool| {
        fetch(url, report)
            .inspect(|_| fetched.borrow_mut().push(url.to_owned()))
            .inspect_err(|_| {
                failed.borrow_mut().insert(url.to_owned());
            })
    };
    let mut last_error = None;
    for download in downloads {
        if let Download::Disks(disks) = download
            && disks
                .iter()
                .flatten()
                .all(|url| failed.borrow().contains(&cache_key(url)))
        {
            continue;
        }
        fetched.borrow_mut().clear();
        match fetch_download(download, &mut fetch) {
            Ok(path) => return Ok((path, fetched.take())),
            Err(e) => {
                warn!("download failed for {}: {e:#}", download.label());
                last_error = Some(e);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow!("no download url")))
}

/// The URLs in the form the download cache keys its entries on.
///
/// NOTE: that form is the *normalized* URL — what [`Url`] prints back — not the
/// db's own text, which is what [`UrlList`] holds since it stopped keeping
/// parsed [`Url`]s. The two differ wherever parsing rewrites a URL (a bare host
/// gaining its trailing slash, an escape being canonicalised), and feeding the
/// raw text to [`crate::fetch`] would orphan every entry downloaded up to now
/// and quietly re-fetch it. Normalizing here keeps the existing cache matching.
///
/// The comment on [`crate::fetch::fetch_url_with_progress`] describes the key
/// as the URL as the db writes it, which is what the raw text would give — so
/// this is the thing to drop if the cache is ever allowed to churn once.
///
/// A URL that doesn't parse is passed through untouched. [`UrlList`] drops
/// those on the way in, so this only stands in for the lists built by hand.
fn cache_keys(urls: &[&str]) -> Vec<String> {
    urls.iter().copied().map(cache_key).collect()
}

/// One URL in that form; see [`cache_keys`].
pub fn cache_key(url: &str) -> String {
    Url::parse(url).map_or_else(|_| url.to_owned(), |parsed| parsed.to_string())
}

impl FileSource {
    /// Have the download that `over` names, if it names one.
    pub fn apply_override(&mut self, over: &Override) {
        if let Some(url) = over.download_url {
            *self = FileSource::Url(UrlList::one(url));
        } else if let Some(name) = over.download {
            self.pick_download(name);
        }
    }

    /// Narrow a URL-backed source down to the first URL ending with `name`,
    /// for an [`Override`] that says which of a release's downloads is the
    /// demo.
    ///
    /// A demozoo release often lists the demo, its soundtrack and a scan of the
    /// disk label side by side, and [`release_downloads`] can only guess
    /// between them from the extensions. Naming the file settles it.
    ///
    /// It is the tail of the whole URL that has to match, not just the file
    /// name, so `name` can carry as much of the path as it takes to pick one of
    /// two downloads that share a file name: `demo.zip` matches any link ending
    /// that way, `1997/demo.zip` only the one under that directory.
    ///
    /// A name that matches nothing leaves the list alone and warns: the entry
    /// still has its URLs, so the load falls back to guessing rather than
    /// failing outright — which is what happens when a mirror renames a file
    /// out from under an override written months ago.
    pub fn pick_download(&mut self, name: &str) {
        let FileSource::Url(urls) = self else {
            return;
        };
        let picked = urls.iter().find(|url| url_ends_with(url, name));
        match picked {
            Some(url) => *urls = UrlList::one(url),
            None => warn!("No download named {name:?} among {:?}", urls.as_slice()),
        }
    }

    /// Ensure the data is available locally — downloading the URL (cached, see
    /// [`crate::fetch::fetch_url_with_progress`]) the first time — and return the resulting
    /// local path. A [`FileSource::Path`] is returned as-is.
    ///
    /// This blocks for as long as the download takes, so on the main thread it
    /// is only safe for a source that is already a path. Loads that may hit the
    /// network go through `load_async`,
    /// which runs this on the I/O pool.
    pub fn resolve(&mut self) -> Result<&PathBuf> {
        Ok(self.resolve_with_progress(&|_, _| {})?.0)
    }

    /// [`resolve`](Self::resolve) reporting download progress, for the
    /// background job that a URL-backed load runs on.
    ///
    /// A multi-disk set reports nothing: it is several downloads in a row, and
    /// forwarding each one's byte count would restart the bar on every disk.
    /// A single file falling back to the next URL after a failure does restart
    /// it, which is the honest thing to show — that transfer really is starting
    /// over somewhere else.
    /// Also returns the URLs that were downloaded, as the db writes them.
    pub fn resolve_with_progress(
        &mut self,
        on_progress: OnProgress<'_>,
    ) -> Result<(&PathBuf, Vec<&'static str>)> {
        self.resolve_downloads(on_progress, false)
    }

    /// [`resolve_with_progress`](Self::resolve_with_progress) fetching every
    /// download as one disk of a set, for an override's `disk_set`.
    pub fn resolve_disk_set_with_progress(
        &mut self,
        on_progress: OnProgress<'_>,
    ) -> Result<(&PathBuf, Vec<&'static str>)> {
        self.resolve_downloads(on_progress, true)
    }

    fn resolve_downloads(
        &mut self,
        on_progress: OnProgress<'_>,
        disk_set: bool,
    ) -> Result<(&PathBuf, Vec<&'static str>)> {
        let mut used = vec![];
        if let FileSource::Url(urls) = self
            && let Some(id) = urls.first().and_then(crate::demozoo_latest::production_id)
        {
            *urls = crate::demozoo_latest::download_urls(id)?;
        }
        if let FileSource::Url(urls) = self {
            // The release's downloads as ways of getting at it, best first: a
            // disk set that sits together in one directory (built into an m3u
            // later), an archive, a reupload. The first that lands wins.
            let downloads = if disk_set {
                vec![Download::Disks(urls.iter().map(|u| vec![u]).collect())]
            } else {
                release_downloads(urls.as_slice())
            };
            let (p, fetched) = fetch_release(&downloads, |url, report| {
                fetch_url_with_progress(url, if report { on_progress } else { &|_, _| {} })
            })?;
            used = urls
                .iter()
                .filter(|url| fetched.contains(&cache_key(url)))
                .collect();
            *self = FileSource::Path(p);
        }
        let FileSource::Path(p) = self else {
            unreachable!("just converted to Path above")
        };
        Ok((p, used))
    }

    /// Whether any of the release's downloads is already in the cache in full:
    /// a file, or a copy of every disk of a set.
    fn is_cached(&self) -> bool {
        let FileSource::Url(urls) = self else {
            return true;
        };
        let cached = |url: &&str| is_download_cached(&cache_key(url));
        release_downloads(urls.as_slice())
            .iter()
            .any(|download| match download {
                Download::File(url) => cached(url),
                Download::Disks(disks) => disks.iter().all(|disk| disk.iter().any(cached)),
            })
    }
}

#[derive(Debug, Copy, Clone, Default, PartialOrd, Ord, PartialEq, Eq)]
pub struct CompactDate(u32);
impl CompactDate {
    pub fn new(year: u32, month: u32, day: u32) -> Result<Self> {
        if year > 3000 || month > 12 || day > 31 {
            bail!("Data can't be represented");
        }
        Ok(Self((year << 9) | (month << 5) | day))
    }
    pub fn parse(date: &str) -> Result<Self> {
        let date_s: Vec<&str> = date.split(['-', '/', '.']).collect();
        let year_s = date_s[0];
        let year = year_s.parse::<u32>()?;
        let part = |i: usize| date_s.get(i).and_then(|s| s.parse::<u32>().ok());
        let month = part(1).filter(|m| *m <= 12).unwrap_or(0);
        let day = part(2).filter(|d| *d <= 31 && month != 0).unwrap_or(0);
        Self::new(year, month, day)
    }
    pub fn year(&self) -> u32 {
        self.0 >> 9
    }
}

// pouet:cncd,thumbs,rank,winners,nominees

// Compact awards: |winner:5|vt:1|cdc:7|
#[derive(Debug, Copy, Clone, Default, PartialOrd, Ord, PartialEq, Eq)]
pub struct Awards(u32);
impl Awards {
    pub fn cdc(&self) -> usize {
        (self.0 & 0xff) as usize
    }
    pub fn new(cdc: u32, vt: bool) -> Self {
        Self((cdc & 0xff) | if vt { 0x100 } else { 0 })
    }
}

macro_rules! awards {
    ($($name:ident = $id:literal,)*) => {
        /// Every award a release can carry, as the numeric ids the db writes them as
        /// (see `docs/AWARDS.md`). The ids are one flat space shared by several
        /// competitions, so the few names that collide between them are qualified.
        #[derive(Debug, Copy, Clone, PartialOrd, Ord, PartialEq, Eq)]
        #[repr(u32)]
        pub enum Award {
            $($name = $id,)*
        }

        impl Award {
            /// `None` for an id no competition has handed out.
            pub fn from_id(id: u32) -> Option<Self> {
                match id {
                    $($id => Some(Award::$name),)*
                    _ => None,
                }
            }
        }
    };
}

awards! {
// scene.org Awards
BestDemo = 1,
BestIntro = 2,
Best64kIntro = 3,
Best4kIntro = 4,
BestEffects = 5,
BestGraphics = 6,
BestSoundtrack = 7,
BestDirection = 8,
MostOriginalConcept = 9,
BestBreakthroughPerformance = 10,
PublicsChoice = 11,
BestOldschoolDemo = 12,
BestAnimation = 13,
BestTechnicalAchievement = 14,
ViewingTip = 15,

// The Meteoriks
MeteoriksPublicsChoice = 18,
BestHighEndDemo = 19,
BestHighEndIntro = 20,
BestHighEndGraphics = 21,
BestHighEndSoundtrack = 22,
BestLowEndDemo = 23,
BestLowEndIntro = 24,
BestLowEndGraphics = 25,
BestLowEndSoundtrack = 26,
NewTalent = 27,
Interactive = 28,
BestTinyIntro = 29,
AlternativePlatforms = 30,
BestArtDirection = 31,
BestLowEndPixelGraphics = 32,
BestStorytelling = 33,
NotPossibleOnThisPlatform = 38,
BestLowEndProduction = 40,
BestSmallHighEndIntro = 41,
BestHighEnd64kIntro = 42,
BestVisuals = 43,
OutstandingTechnicalAchievement = 44,
OutstandingConcept = 45,
BestExecutableGraphics = 48,
SceneSpirit = 49,
BestOldschoolProduction = 50,
BestMidschoolProduction = 51,

// The Nano Awards
BestOldschoolTinyIntro = 46,
NanoBestHighEndIntro = 47,
BestFantasyConsoleTinyIntro = 56,

// 30 Years Of Assembly
AssemblyGameDev = 52,
AssemblyRestricted = 53,
AssemblyGroundBreakingProduction = 54,
AssemblyDemo = 55,}

impl Award {
    /// The competition handing out this award, and whether it is held yearly.
    pub fn series(&self) -> (&'static str, bool) {
        match *self as u32 {
            1..=15 => ("Scene.org", true),
            46 | 47 | 56 => ("The Nano Awards", true),
            52..=55 => ("30 Years Of Assembly", false),
            _ => ("The Meteoriks", true),
        }
    }
}

impl std::fmt::Display for Award {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use Award::*;
        let name = match self {
            BestDemo => "Best demo",
            BestIntro => "Best intro",
            Best64kIntro => "Best 64K intro",
            Best4kIntro => "Best 4k intro",
            BestEffects => "Best effects",
            BestGraphics => "Best graphics",
            BestSoundtrack => "Best soundtrack",
            BestDirection => "Best direction",
            MostOriginalConcept => "Most original concept",
            BestBreakthroughPerformance => "Best breakthrough performance",
            PublicsChoice | MeteoriksPublicsChoice => "Publics choice",
            BestOldschoolDemo => "Best demo on an oldschool platform",
            BestAnimation => "Best animation",
            BestTechnicalAchievement => "Best technical achievement",
            ViewingTip => "Viewing Tip",
            BestHighEndDemo => "Best High-end demo",
            BestHighEndIntro | NanoBestHighEndIntro => "Best High-end intro",
            BestHighEndGraphics => "Best High-end graphics",
            BestHighEndSoundtrack => "Best High-end soundtrack",
            BestLowEndDemo => "Best Low-end demo",
            BestLowEndIntro => "Best Low-end intro",
            BestLowEndGraphics => "Best Low-end graphics",
            BestLowEndSoundtrack => "Best Low-end soundtrack",
            NewTalent => "New Talent",
            Interactive => "Interactive",
            BestTinyIntro => "Best Tiny intro",
            AlternativePlatforms => "Alternative platforms",
            BestArtDirection => "Best Art direction",
            BestLowEndPixelGraphics => "Best Pixel Graphics in a Low-End Demo or Intro",
            BestStorytelling => "Best storytelling",
            NotPossibleOnThisPlatform => "That's not Possible on this Platform!",
            BestLowEndProduction => "Best Low-End Production",
            BestSmallHighEndIntro => "Best Small High-End Intro",
            BestHighEnd64kIntro => "Best High-End 64k Intro",
            BestVisuals => "Best visuals",
            OutstandingTechnicalAchievement => "Outstanding Technical Achievement",
            OutstandingConcept => "Outstanding Concept",
            BestExecutableGraphics => "Best executable graphics",
            SceneSpirit => "Scene Spirit Award",
            BestOldschoolProduction => "Best Oldschool production",
            BestMidschoolProduction => "Best Midschool Production",
            BestOldschoolTinyIntro => "Best Oldschool Tiny Intro",
            BestFantasyConsoleTinyIntro => "Best Fantasy Console Tiny Intro",
            AssemblyGameDev => "Game Dev",
            AssemblyRestricted => "Restricted",
            AssemblyGroundBreakingProduction => "Ground Breaking Production",
            AssemblyDemo => "Demo",
        };
        f.write_str(name)
    }
}

/// The whole file list lives for the run (see [`EmuFile`]), so the strings here
/// are `&'static str` — either literals, slices of the leaked db text, or
/// individually leaked (see [`crate::files`]).
#[derive(Default, Debug, Clone, Copy)]
pub struct GameInfo {
    pub title: &'static str,
    pub group: &'static str,
    pub date: CompactDate,
    pub category: &'static str,
    pub rank: u32,
    pub awards: Awards,
    // ..|Pp|Ss|*|cccccccc
    // awards: u32,
}

type Pair = (&'static str, &'static str);

/// What every line below a db's header comments shares.
#[derive(Debug)]
pub(crate) struct DbHeader {
    pub meta: Vec<Pair>,
    pub db: Option<&'static str>,
}

/// An entry's `key=value` fields.
#[derive(Clone, Debug)]
pub struct Meta(MetaRepr);

#[derive(Clone, Debug)]
enum MetaRepr {
    Pairs(Box<[Pair]>),
    /// A line of a leaked db text, parsed when asked for.
    Line(&'static str, &'static DbHeader),
}

/// The fields of a db line that are meta.
fn line_pairs(line: &'static str) -> impl Iterator<Item = Pair> {
    line.split('\t')
        .filter_map(|field| field.split_once(':'))
        .filter(|(k, v)| !matches!(*k, "platform" | "category") && !v.trim().is_empty())
}

/// What [`line_pairs`] has for `key`, if it is there once.
fn line_get(line: &'static str, key: &str) -> Option<&'static str> {
    if matches!(key, "platform" | "category") {
        return None;
    }
    line.split('\t').find_map(|field| {
        field
            .strip_prefix(key)?
            .strip_prefix(':')
            .filter(|v| !v.trim().is_empty())
    })
}

/// Whether [`Meta::from_line`] can stand for a line with these fields: it takes
/// the first of a key, and never looks for `year` or `db`.
pub(crate) fn is_plain(fields: &[Pair]) -> bool {
    fields.iter().enumerate().all(|(i, (key, _))| {
        !matches!(*key, "year" | "db") && fields[..i].iter().all(|(k, _)| k != key)
    })
}

/// Add the pairs that come from no field of their own.
pub(crate) fn add_derived(pairs: &mut Vec<Pair>, db: Option<&'static str>) {
    let date = pairs.iter().find(|p| p.0 == "date").map(|p| p.1);
    if let Some(year) = date.and_then(year_of) {
        set_pair(pairs, "year", year);
    }
    if let Some(db) = db
        && !pairs.iter().any(|p| p.0 == "db")
    {
        pairs.push(("db", db));
    }
}

fn year_of(date: &'static str) -> Option<&'static str> {
    date.split(['-', '/', '.']).next().filter(|y| !y.is_empty())
}

impl Meta {
    /// The line has to have [`is_plain`] fields.
    pub(crate) fn from_line(line: &'static str, header: &'static DbHeader) -> Self {
        Self(MetaRepr::Line(line, header))
    }

    pub fn get(&self, key: &str) -> Option<&'static str> {
        let find = |pairs: &[Pair], key: &str| pairs.iter().find(|p| p.0 == key).map(|p| p.1);
        match &self.0 {
            MetaRepr::Pairs(pairs) => find(pairs, key),
            MetaRepr::Line(line, header) => {
                let field = |key: &str| line_get(line, key).or_else(|| find(&header.meta, key));
                match key {
                    "year" => field("date")
                        .and_then(year_of)
                        .or_else(|| find(&header.meta, key)),
                    "db" => find(&header.meta, key).or(header.db),
                    _ => field(key),
                }
            }
        }
    }

    fn pairs(&self) -> Cow<'_, [Pair]> {
        match &self.0 {
            MetaRepr::Pairs(pairs) => Cow::Borrowed(pairs),
            MetaRepr::Line(line, header) => {
                let mut pairs = header.meta.clone();
                for (key, val) in line_pairs(line) {
                    set_pair(&mut pairs, key, val);
                }
                add_derived(&mut pairs, header.db);
                Cow::Owned(pairs)
            }
        }
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn insert(&mut self, key: &'static str, val: &'static str) {
        let mut pairs = self.pairs().into_owned();
        set_pair(&mut pairs, key, val);
        *self = pairs.into();
    }

    pub fn insert_if_absent(&mut self, key: &'static str, val: &'static str) {
        if !self.contains_key(key) {
            self.insert(key, val);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = Pair> + use<> {
        self.pairs().into_owned().into_iter()
    }

    pub fn len(&self) -> usize {
        self.pairs().len()
    }

    pub fn is_empty(&self) -> bool {
        self.pairs().is_empty()
    }
}

impl Default for Meta {
    fn default() -> Self {
        Self(MetaRepr::Pairs(Box::default()))
    }
}

impl PartialEq for Meta {
    fn eq(&self, other: &Self) -> bool {
        self.pairs() == other.pairs()
    }
}

/// Insert or replace `key` in a list of pairs being built into a [`Meta`].
pub fn set_pair(
    pairs: &mut Vec<(&'static str, &'static str)>,
    key: &'static str,
    val: &'static str,
) {
    match pairs.iter_mut().find(|(k, _)| *k == key) {
        Some(pair) => pair.1 = val,
        None => pairs.push((key, val)),
    }
}

/// The keys must already be unique (built with [`set_pair`]).
impl From<Vec<(&'static str, &'static str)>> for Meta {
    fn from(pairs: Vec<(&'static str, &'static str)>) -> Self {
        pairs.as_slice().into()
    }
}

impl From<&[(&'static str, &'static str)]> for Meta {
    fn from(pairs: &[(&'static str, &'static str)]) -> Self {
        Meta(MetaRepr::Pairs(pairs.into()))
    }
}

/// Later duplicates replace earlier ones.
impl FromIterator<(&'static str, &'static str)> for Meta {
    fn from_iter<I: IntoIterator<Item = (&'static str, &'static str)>>(iter: I) -> Self {
        let mut pairs = Vec::new();
        for (k, v) in iter {
            set_pair(&mut pairs, k, v);
        }
        pairs.into()
    }
}

impl<const N: usize> From<[(&'static str, &'static str); N]> for Meta {
    fn from(pairs: [(&'static str, &'static str); N]) -> Self {
        pairs.into_iter().collect()
    }
}

const TWEAK_CAT: &[(&str, f32)] = &[
    ("Demo", 1.07),
    ("One-File Demo", 1.07),
    ("Invitation", 1.03),
    ("Crack", 0.8),
    ("Game", 0.9),
    ("Game Preview", 0.9),
    ("EasyFlash Release", 0.9),
    ("REU Release", 0.9),
    ("Tool", 0.5),
    ("Other Platform C64 Tool", 0.5),
];

impl GameInfo {
    pub fn new(meta: &Meta, categories: &[&'static str]) -> Self {
        Self::from_fields(|key| meta.get(key), categories)
    }

    pub(crate) fn from_fields(
        get: impl Fn(&str) -> Option<&'static str>,
        categories: &[&'static str],
    ) -> Self {
        let title = get("title").unwrap_or("");
        let author = get("author").unwrap_or("");
        let category = categories.first().copied().unwrap_or("");

        let date = CompactDate::parse(get("date").unwrap_or("")).unwrap_or_default();

        let tweak = TWEAK_CAT
            .iter()
            .find(|(c, _)| *c == category)
            .map_or(1.0, |(_, t)| *t);

        let mut rank = 0;
        let mut cdc = 0;
        let mut vt = false;
        if let Some(pouet) = get("pouet") {
            let fields: Vec<&str> = pouet.split(',').collect();
            let field = |i: usize| fields.get(i).copied().unwrap_or("");
            cdc = field(0).parse::<u32>().unwrap_or(0);
            rank = field(2).trim().parse().unwrap_or(0);
            vt = field(3).split(' ').any(|s| s == "15");
        } else if let Some(rating) = get("rating") {
            // A 0-10 rating mapped onto pouet's rank, where lower is better:
            // 10 → 10, 0 → 1010. Ratings above 10.1 saturate to 0.
            let rating = rating.parse::<f32>().unwrap_or(0.0) * tweak;
            rank = ((12.0 - rating) * 100.0) as u32;
        }

        GameInfo {
            title,
            group: author,
            category,
            rank,
            date,
            awards: Awards::new(cdc, vt),
        }
    }

    pub fn year(&self) -> u32 {
        self.date.year()
    }
}

trait StripFirst {
    fn strip_first(&self, c: char) -> &str;
}

impl StripFirst for str {
    fn strip_first(&self, c: char) -> &str {
        self.strip_prefix(c).unwrap_or(self)
    }
}

// EmuFile can be:
// * Single PRG, ADF or other
// * Parsed M3U for loading
//   - Amiga or C64 with disks listed, path = m3u
// * Parsed M3U but not supported for loading
//   - No files listed, path = directory
// * Directory (if leaf)
// * Archive (sytem type unknown)

/// The list of these is built once at startup and kept for the whole run, so
/// every string an entry holds is `&'static str`: the db is read into a leaked
/// text the fields are sliced out of, and the few strings built at runtime
/// (m3u tags, file stems) are leaked one by one. That keeps entries cheap to
/// clone and hand around — no per-entry `String` allocations at all.
#[derive(Default, Clone, Debug)]
pub struct EmuFile {
    pub path: FileSource,
    pub meta: Meta,
    pub game_info: GameInfo,
    pub platforms: Box<[&'static str]>,
    pub categories: Box<[&'static str]>,
}

/// Collect into an allocation of exactly the right size. Scudo, Android's
/// malloc, shrinks in place, so a collected `Vec` would keep its spare room.
pub(crate) fn boxed<T: Copy>(items: impl IntoIterator<Item = T>) -> Box<[T]> {
    Box::from(items.into_iter().collect::<Vec<_>>().as_slice())
}

/// Split a `;`-separated `platform`/`category` value into its parts.
pub fn split_values(val: &'static str) -> Box<[&'static str]> {
    boxed(val.split(';').map(str::trim).filter(|v| !v.is_empty()))
}

impl EmuFile {
    pub fn new(title: &'static str, path: PathBuf) -> Self {
        EmuFile {
            path: FileSource::Path(path),
            meta: Meta::default(),
            game_info: GameInfo {
                title,
                ..Default::default()
            },
            platforms: Box::new([]),
            categories: Box::new([]),
        }
    }

    /// The meta plus `platform` and `category`, joined with `;`.
    pub fn meta_strings(&self) -> impl Iterator<Item = (&'static str, Cow<'static, str>)> + '_ {
        let lists = [
            ("platform", &self.platforms),
            ("category", &self.categories),
        ]
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| match **v {
            [one] => (k, Cow::Borrowed(one)),
            _ => (k, Cow::Owned(v.join(";"))),
        });
        self.meta
            .iter()
            .map(|(k, v)| (k, Cow::Borrowed(v)))
            .chain(lists)
    }

    pub fn is_cached(&self) -> bool {
        self.path.is_cached()
    }

    pub fn get_meta(&self, name: &str) -> &'static str {
        self.meta.get(name).unwrap_or("")
    }

    pub fn demo_id(&self) -> Option<DemoId> {
        DemoId::new(self.get_meta("db"), self.get_meta("id").parse().ok()?)
    }

    pub fn get_party(&self) -> &'static str {
        let Some(party) = self.meta.get("party") else {
            return "";
        };
        party.split(";").next().unwrap_or("")
    }
    pub fn get_compo(&self) -> &'static str {
        let Some(party) = self.meta.get("party") else {
            return "";
        };
        party.split(";").nth(1).unwrap_or("")
    }
    pub fn get_party_and_compo(&self) -> (&'static str, &'static str) {
        let Some(party) = self.meta.get("party") else {
            return ("", "");
        };
        let mut parts = party.splitn(3, ";");
        (
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
        )
    }

    pub fn get_numeric_place(&self) -> i32 {
        let Some(party) = self.meta.get("party") else {
            return 255;
        };
        party
            .splitn(3, ";")
            .nth(2)
            .unwrap_or("254")
            .strip_first('=')
            .parse::<i32>()
            .unwrap_or(253)
    }

    pub fn cdc(&self) -> usize {
        self.game_info.awards.cdc()
    }
    fn get_awards(&self, index: usize) -> impl Iterator<Item = Award> + use<> {
        self.meta
            .get("pouet")
            .and_then(|pouet| pouet.split(',').nth(index))
            .unwrap_or("")
            .split(' ')
            .filter_map(|a| Award::from_id(a.parse().ok()?))
    }
    pub fn get_wins(&self) -> impl Iterator<Item = Award> + use<> {
        self.get_awards(3)
    }
    pub fn get_nominees(&self) -> impl Iterator<Item = Award> + use<> {
        self.get_awards(4)
    }
}

#[cfg(test)]
#[path = "tests/emu_file_tests.rs"]
mod tests;
