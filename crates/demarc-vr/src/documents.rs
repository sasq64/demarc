//! The PDFs and comics of the Local folder, for the VR room.

pub mod art;
mod comic;
pub mod library;
mod spine;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use anyhow::{Context, Result, anyhow, ensure};
use comic::Comic;
use library::Looks;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::page::Page;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use image::RgbaImage;
use serde::Deserialize;
use spine::Spine;

use crate::drawing::with_levels;
use crate::files::is_document;

/// The longer side of a page's picture, and of the covers of what is in a holder.
const PIXELS: f32 = 1448.0;
const SMALL_PIXELS: f32 = 512.0;
/// And of a page that only a part is cut out of.
const MOST_PIXELS: f32 = 4096.0;
/// From one point to the next, in metres.
const POINT: f32 = 0.0254 / 72.0;
/// How high a page is at least and at most.
const HEIGHT: (f32, f32) = (0.15, 0.3);
/// And at most in one that is folded.
const FOLDED_HEIGHT: f32 = 0.45;
/// How narrow and how wide it is, of its height.
const SHAPE: (f32, f32) = (0.3, 2.0);
/// With fewer pages it is a magazine, unless the file says something else.
const MAGAZINE_PAGES: usize = 100;
/// Fonts and forms can be in each other many times.
const STACK: usize = 16 << 20;

/// A page: sRGB with an alpha of 1, with all of its smaller copies.
pub struct Picture {
    pub size: (u32, u32),
    pub pixels: Vec<u8>,
}

/// How a document is folded, if it is.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub enum Layout {
    /// A magazine folded once across the middle. Its first page is printed sideways, with the front
    /// and the back of what is folded. Pages wider than high are turned to the left.
    #[serde(alias = "datormagazin")]
    Datormagazin,
    /// Not folded, whatever an earlier section says. `Look` has None for it.
    #[serde(alias = "flat")]
    Flat,
}

/// White pages that the file does not have.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(try_from = "toml::Value")]
pub struct Insert {
    /// How many pages of the file are before them.
    start: usize,
    count: usize,
}

impl TryFrom<toml::Value> for Insert {
    type Error = anyhow::Error;

    /// A start, or "start,count".
    fn try_from(value: toml::Value) -> Result<Self> {
        let text = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
        let (start, count) = text.split_once(',').unwrap_or((&text, "1"));
        let number = |text: &str| text.trim().parse::<u16>().with_context(|| format!("insert_page: {text:?} is not a number"));
        Ok(Self { start: number(start)?.into(), count: number(count)?.into() })
    }
}

impl Insert {
    /// Which page of the file, which has `pages`, is the one at `index`. None if that is an inserted one.
    fn source(self, index: usize, pages: usize) -> Option<usize> {
        let start = self.start.min(pages);
        if index < start { Some(index) } else { index.checked_sub(start + self.count).map(|after| start + after) }
    }
}

/// What `layout.toml` says about a document.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Look {
    pub layout: Option<Layout>,
    /// It is one, whatever the document says.
    magazine: Option<bool>,
    /// Of a page, in millimetres, whatever the document says.
    height: Option<f32>,
    /// The outside of the first page and of the last one.
    pub cover: Paper,
    pub pages: Paper,
    #[serde(rename = "insert_page")]
    pub insert: Insert,
    spine: Spine,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Paper {
    /// Of a sheet, in millimetres.
    thickness: Option<f32>,
    /// From 0 to 1.
    glossy: Option<f32>,
}

impl Paper {
    /// In metres.
    pub fn thickness(&self) -> Option<f32> {
        self.thickness.map(|thick| thick.clamp(0.01, 5.0) / 1000.0)
    }

    pub fn gloss(&self) -> Option<f32> {
        self.glossy.map(|gloss| gloss.clamp(0.0, 1.0))
    }
}

impl Look {
    fn parse(table: toml::Table) -> Result<Self> {
        let mut look: Self = table.try_into()?;
        look.layout = look.layout.filter(|layout| *layout != Layout::Flat);
        let numbers = [&look.cover, &look.pages].map(|paper| [paper.thickness, paper.glossy]);
        ensure!(numbers.iter().flatten().chain(&[look.height]).flatten().all(|v| v.is_finite()), "not a number");
        look.spine.check()?;
        Ok(look)
    }

    /// What `table` says about the file `name`.
    fn of(table: toml::Table, name: &str) -> Self {
        Self::parse(table).unwrap_or_else(|e| {
            tracing::warn!("{name}: {e:#}");
            Self::default()
        })
    }
}

pub struct Document {
    pub path: PathBuf,
    /// The same at the next start.
    pub id: String,
    pub pages: usize,
    /// Of a page, in metres.
    pub size: (f32, f32),
    pub is_magazine: bool,
    pub look: Look,
    pub cover: Picture,
    pub back: Picture,
    pub has_small_covers: bool,
    /// None if it is as the edge of the cover.
    pub spine: Option<Picture>,
}

/// How thick a document is, by the size of a page, how many it has, and whether it is a magazine.
pub type Thickness = fn((f32, f32), usize, bool, &Look) -> f32;

fn thread(name: &str, run: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().name(name.to_owned()).stack_size(STACK);
    if let Err(e) = thread.spawn(run) {
        tracing::warn!("{name}: {e}");
    }
}

/// Those of `paths` in the Local folder `local`, as they get ready, with small covers and as magazines when
/// they are `in_holder`.
pub fn load(local: &Path, paths: Vec<PathBuf>, in_holder: bool, thickness: Thickness) -> Receiver<Document> {
    let (sender, receiver) = channel();
    let local = local.to_owned();
    thread("documents", move || {
        let looks = Looks::read(&local);
        for path in paths {
            match open(&path, &looks, in_holder, thickness) {
                Ok(document) => {
                    if sender.send(document).is_err() {
                        return;
                    }
                }
                Err(e) => tracing::warn!("{}: {e:#}", path.display()),
            }
        }
    });
    receiver
}

/// The PDFs and comics in `dir`, by name.
pub fn files(dir: &Path) -> Vec<PathBuf> {
    let mut files = crate::files::visible(dir);
    files.retain(|path| is_document(path));
    files.sort_by_cached_key(|path| by_number(&path.to_string_lossy()));
    files
}

/// What to sort names by for 2 to come before 10.
pub fn by_number(name: &str) -> (String, String) {
    let mut key = String::new();
    for part in name.to_lowercase().split_inclusive(|c: char| !c.is_ascii_digit()) {
        let digits = part.trim_end_matches(|c: char| !c.is_ascii_digit());
        if !digits.is_empty() {
            key += &format!("{digits:0>12}");
        }
        key += &part[digits.len()..];
    }
    (key, name.to_owned())
}

/// Some files make the renderer panic.
fn guarded<T>(run: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| Err(anyhow!("the renderer failed")))
}

enum Source {
    Pdf(Pdf),
    Comic(Comic),
}

enum Sheet<'a> {
    Pdf(&'a Page<'a>),
    Picture(RgbaImage),
}

impl Source {
    fn open(path: &Path) -> Result<Self> {
        if release_io::utils::get_ext(path) != "pdf" {
            return Ok(Self::Comic(Comic::open(path)?));
        }
        let pdf = Pdf::new(std::fs::read(path)?);
        Ok(Self::Pdf(pdf.map_err(|e| anyhow!("not a PDF that can be read: {e:?}"))?))
    }

    fn pages(&self) -> usize {
        match self {
            Self::Pdf(pdf) => pdf.pages().len(),
            Self::Comic(comic) => comic.pages(),
        }
    }

    fn page(&self, index: usize) -> Result<Sheet<'_>> {
        Ok(match self {
            Self::Pdf(pdf) => Sheet::Pdf(pdf.pages().get(index).context("no such page")?),
            Self::Comic(comic) => Sheet::Picture(comic.page(index)?),
        })
    }

    /// The keywords, the subject and the title.
    fn texts(&self) -> [String; 3] {
        let Self::Pdf(pdf) = self else { return Default::default() };
        let meta = pdf.metadata();
        [&meta.keywords, &meta.subject, &meta.title].map(|t| t.as_deref().map(text).unwrap_or_default())
    }
}

impl Sheet<'_> {
    /// In points.
    fn dimensions(&self) -> (f32, f32) {
        match self {
            Self::Pdf(page) => page.render_dimensions(),
            Self::Picture(picture) => comic::dimensions(picture),
        }
    }
}

fn open(path: &Path, looks: &Looks, in_holder: bool, thickness: Thickness) -> Result<Document> {
    guarded(|| {
        let source = Source::open(path)?;
        let pages = source.pages();
        ensure!(pages > 0, "no pages");
        let first = source.page(0)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let look = looks.of(path);
        let (mut width, mut height) = first.dimensions();
        ensure!(width > 0.0 && height > 0.0, "a page without a size");
        let mut highest = HEIGHT.1;
        if look.layout.is_some() {
            (width, height) = (width.min(height), width.max(height));
            highest = FOLDED_HEIGHT;
        }
        let high = look.height.map_or(height * POINT, |mm| mm / 1000.0).clamp(HEIGHT.0, highest);
        let size = (high * (width / height).clamp(SHAPE.0, SHAPE.1), high);
        let cache = RenderCache::new();
        let is_magazine = look.magazine.unwrap_or_else(|| {
            in_holder || look.layout.is_some() || is_magazine(source.texts(), pages)
        });
        let longest = if in_holder { SMALL_PIXELS } else { PIXELS };
        let all = pages + look.insert.count;
        let outside = |index| match look.insert.source(index, pages) {
            Some(page) => render_at(&source.page(page)?, &cache, size, look.layout, longest),
            None => Ok(blank(size, longest)),
        };
        let (cover, back) = (outside(0)?, outside(all - 1)?);
        let pages = all;
        let thick = thickness(size, pages, is_magazine, &look);
        let spine = if is_magazine { None } else { look.spine.picture(&looks.local, &cover, thick / size.1) };
        Ok(Document {
            id: format!("{:08x}", crc32fast::hash(name.as_bytes())),
            pages,
            size,
            is_magazine,
            cover,
            spine,
            back,
            has_small_covers: in_holder,
            look,
            path: path.to_owned(),
        })
    })
}

/// As the file has its strings: UTF-16 or UTF-8 when it starts with their mark.
fn text(bytes: &[u8]) -> String {
    match bytes {
        [0xfe, 0xff, rest @ ..] => {
            let units: Vec<_> = rest.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
            String::from_utf16_lossy(&units)
        }
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => bytes.iter().map(|&b| b as char).collect(),
    }
}

fn is_magazine([keywords, subject, title]: [String; 3], pages: usize) -> bool {
    let has = |text: &str, wanted: &str| {
        let mut words = text.split(|c: char| !c.is_alphanumeric());
        words.any(|word| word.to_lowercase() == wanted)
    };
    if has(&keywords, "book") {
        return false;
    }
    [keywords, subject, title].iter().any(|text| has(text, "magazine")) || pages < MAGAZINE_PAGES
}

/// How many pixels a page has, with `longest` on the longer side.
fn pixels(size: (f32, f32), longest: f32) -> (u32, u32) {
    // As sharp when it is larger.
    let scale = longest / size.0.max(size.1) * (size.1 / HEIGHT.1).max(1.0);
    ((size.0 * scale).round() as u32, (size.1 * scale).round() as u32)
}

fn blank(size: (f32, f32), longest: f32) -> Picture {
    let (width, height) = pixels(size, longest);
    let white = vec![255; (width * height * 4) as usize];
    Picture { size: (width, height), pixels: with_levels(white, width, height) }
}

/// `page` in the middle of a white one of `size`.
fn render<'a>(
    page: &Sheet<'a>,
    cache: &RenderCache<'a>,
    size: (f32, f32),
    layout: Option<Layout>,
) -> Result<Picture> {
    render_at(page, cache, size, layout, PIXELS)
}

fn render_at<'a>(
    page: &Sheet<'a>,
    cache: &RenderCache<'a>,
    size: (f32, f32),
    layout: Option<Layout>,
    longest: f32,
) -> Result<Picture> {
    let (width, height) = pixels(size, longest);
    let (w, h) = page.dimensions();
    let draw = |size| match page {
        Sheet::Pdf(page) => Ok(draw(page, cache, size)),
        Sheet::Picture(picture) => comic::draw(picture, size),
    };
    let pixels = if layout == Some(Layout::Datormagazin) && w > h {
        turned(&draw((height, width))?, height as usize)
    } else {
        draw((width, height))?
    };
    Ok(Picture {
        size: (width, height),
        pixels: with_levels(pixels, width, height),
    })
}

/// The part `rect` of a page of the document at `path`, sharp enough for `size`.
fn cut(path: &Path, page: usize, rect: [f32; 4], size: (u32, u32)) -> Result<RgbaImage> {
    guarded(|| {
        let source = Source::open(path)?;
        ensure!(page < source.pages(), "it has {} pages", source.pages());
        let sheet = source.page(page)?;
        let (w, h) = sheet.dimensions();
        ensure!(w > 0.0 && h > 0.0, "a page without a size");
        let scale = (size.0 as f32 / (rect[2] * w)).max(size.1 as f32 / (rect[3] * h));
        let scale = scale.min(MOST_PIXELS / w.max(h));
        let all = [w, h].map(|v| ((v * scale).round() as u32).max(1));
        let pixels = match &sheet {
            Sheet::Pdf(page) => draw(page, &RenderCache::new(), all.into()),
            Sheet::Picture(picture) => comic::stretch(picture, all.into())?,
        };
        let picture = RgbaImage::from_raw(all[0], all[1], pixels).context("as large as it was made")?;
        Ok(art::part(&picture, rect))
    })
}

/// A picture that is `width` wide, a quarter to the left.
fn turned(pixels: &[u8], width: usize) -> Vec<u8> {
    let pixels = pixels.as_chunks::<4>().0;
    let columns = (0..width).rev();
    columns.flat_map(|x| pixels.iter().skip(x).step_by(width).copied()).flatten().collect()
}

fn draw<'a>(page: &'a Page<'a>, cache: &RenderCache<'a>, (width, height): (u32, u32)) -> Vec<u8> {
    let (w, h) = page.render_dimensions();
    // The renderer rounds down.
    let scale = (width as f32 / w).min(height as f32 / h) * 1.0001;
    let settings = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
    let mut pixels = vec![255; (width * height * 4) as usize];
    if scale.is_finite() && w * scale >= 1.0 && h * scale >= 1.0 {
        let drawn = hayro::render(
            page,
            cache,
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &settings,
        );
        let (w, h) = (drawn.width() as usize, drawn.height() as usize);
        let (own, high) = (width as usize, height as usize);
        let (wide, left, top) = (w.min(own), own.saturating_sub(w) / 2, high.saturating_sub(h) / 2);
        let rows = drawn.data_as_u8_slice().chunks_exact(w * 4);
        for (to, from) in pixels.chunks_exact_mut(own * 4).skip(top).zip(rows) {
            to[left * 4..(left + wide) * 4].copy_from_slice(&from[..wide * 4]);
        }
    }
    pixels
}

/// Renders the pages of a document that is open, for as long as it is there.
pub struct Reader {
    wanted: Sender<Vec<usize>>,
    pages: Receiver<(usize, Picture)>,
    /// There will be no more pages.
    pub has_ended: bool,
}

impl Reader {
    /// `size`, `layout` and `insert` are the document's.
    pub fn new(path: PathBuf, size: (f32, f32), layout: Option<Layout>, insert: Insert) -> Self {
        let (wanted, requests) = channel();
        let (sender, pages) = channel();
        thread("reader", move || {
            let read = guarded(|| read(&Source::open(&path)?, size, layout, insert, &requests, &sender));
            if let Err(e) = read {
                tracing::warn!("{}: {e:#}", path.display());
            }
        });
        Self { wanted, pages, has_ended: false }
    }

    /// Render these next, the first one first, and nothing that was wanted before.
    pub fn want(&self, pages: Vec<usize>) {
        let _ = self.wanted.send(pages);
    }

    /// One that is ready, counted from 0.
    pub fn take(&mut self) -> Option<(usize, Picture)> {
        let page = self.pages.try_recv();
        self.has_ended = matches!(page, Err(TryRecvError::Disconnected));
        page.ok()
    }
}

fn read(
    source: &Source,
    size: (f32, f32),
    layout: Option<Layout>,
    insert: Insert,
    requests: &Receiver<Vec<usize>>,
    sender: &Sender<(usize, Picture)>,
) -> Result<()> {
    let cache = RenderCache::new();
    let mut wanted = Vec::new();
    loop {
        if wanted.is_empty() {
            let Ok(new) = requests.recv() else { return Ok(()) };
            wanted = new;
            continue;
        }
        let index = wanted.remove(0);
        if index >= source.pages() + insert.count {
            continue;
        }
        let picture = insert.source(index, source.pages()).map_or_else(
            || Ok(blank(size, PIXELS)),
            |page| guarded(|| render(&source.page(page)?, &cache, size, layout)),
        );
        let picture = picture.unwrap_or_else(|e| {
            tracing::warn!("page {}: {e:#}", index + 1);
            blank(size, PIXELS)
        });
        // Asked for before this one gets there, which they may have too.
        loop {
            match requests.try_recv() {
                Ok(new) => wanted = new.into_iter().filter(|page| *page != index).collect(),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        if sender.send((index, picture)).is_err() {
            return Ok(());
        }
    }
}

#[cfg(test)]
#[path = "tests/documents_tests.rs"]
pub(crate) mod tests;
