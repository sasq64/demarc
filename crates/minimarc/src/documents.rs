//! The PDFs of the Local folder, for the VR room.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use anyhow::{Context, Result, anyhow, ensure};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::page::Page;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use serde::Deserialize;

/// The directory in the Local folder.
const DOCUMENTS: &str = "Documents";
/// The longer side of a page's picture.
const PIXELS: f32 = 1448.0;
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
}

/// What the `.toml` beside a PDF of the same name says about it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Look {
    /// Of a sheet of two pages, in millimetres.
    #[serde(alias = "page_tickness")]
    page_thickness: Option<f32>,
    /// From 0 to 1 for pages like "1", "3-last" or "last". The last one that has a page counts.
    glossy: toml::Table,
    pub layout: Option<Layout>,
}

impl Look {
    fn parse(text: &str) -> Result<Self> {
        let look: Self = toml::from_str(text)?;
        for (pages, gloss) in &look.glossy {
            page_range(pages).with_context(|| format!("glossy: no pages: {pages}"))?;
            number(gloss).with_context(|| format!("glossy: no number for {pages}"))?;
        }
        Ok(look)
    }

    fn beside(pdf: &Path) -> Self {
        let path = pdf.with_extension("toml");
        let Ok(text) = std::fs::read_to_string(&path) else { return Self::default() };
        Self::parse(&text).unwrap_or_else(|e| {
            tracing::warn!("{}: {e:#}", path.display());
            Self::default()
        })
    }

    /// In metres.
    pub fn thickness(&self) -> Option<f32> {
        self.page_thickness.map(|thick| thick.clamp(0.01, 5.0) / 1000.0)
    }

    /// How glossy `page` of `pages` is, counted from 0.
    pub fn gloss(&self, page: usize, pages: usize) -> Option<f32> {
        let has = |text: &str| {
            page_range(text).is_some_and(|(first, last)| {
                (first.min(pages)..=last.min(pages)).contains(&(page + 1))
            })
        };
        let (_, gloss) = self.glossy.iter().rev().find(|(text, _)| has(text))?;
        number(gloss).map(|gloss| gloss.clamp(0.0, 1.0))
    }
}

/// The first and the last page, counted from 1. The document's last is `usize::MAX`.
fn page_range(text: &str) -> Option<(usize, usize)> {
    let page = |text: &str| match text.trim() {
        "last" => Some(usize::MAX),
        text => text.parse().ok().filter(|page| *page > 0),
    };
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    Some((page(first)?, page(last)?))
}

fn number(value: &toml::Value) -> Option<f32> {
    let whole = value.as_integer().map(|v| v as f64);
    value.as_float().or(whole).map(|v| v as f32).filter(|v| v.is_finite())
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
}

fn thread(name: &str, run: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().name(name.to_owned()).stack_size(STACK);
    if let Err(e) = thread.spawn(run) {
        tracing::warn!("{name}: {e}");
    }
}

/// Those in the Local folder `dir`, as they get ready.
pub fn load(dir: &Path) -> Receiver<Document> {
    let (sender, receiver) = channel();
    let dir = dir.join(DOCUMENTS);
    thread("documents", move || {
        for path in files(&dir) {
            match open(&path) {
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

fn files(dir: &Path) -> Vec<PathBuf> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|file| file.path());
    let is_hidden = |path: &Path| path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
    let is_pdf = |path: &PathBuf| release_io::utils::get_ext(path) == "pdf" && !is_hidden(path);
    let mut files: Vec<_> = files.filter(is_pdf).collect();
    files.sort();
    files
}

/// Some files make the renderer panic.
fn guarded<T>(run: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| Err(anyhow!("the renderer failed")))
}

fn parse(path: &Path) -> Result<Pdf> {
    Pdf::new(std::fs::read(path)?).map_err(|e| anyhow!("not a PDF that can be read: {e:?}"))
}

fn open(path: &Path) -> Result<Document> {
    guarded(|| {
        let pdf = parse(path)?;
        let pages = pdf.pages();
        let (first, last) = (pages.first().context("no pages")?, pages.last().context("no pages")?);
        let look = Look::beside(path);
        let (mut width, mut height) = first.render_dimensions();
        ensure!(width > 0.0 && height > 0.0, "a page without a size");
        let mut highest = HEIGHT.1;
        if look.layout.is_some() {
            (width, height) = (width.min(height), width.max(height));
            highest = FOLDED_HEIGHT;
        }
        let high = (height * POINT).clamp(HEIGHT.0, highest);
        let size = (high * (width / height).clamp(SHAPE.0, SHAPE.1), high);
        let cache = RenderCache::new();
        let meta = pdf.metadata();
        let texts = [&meta.keywords, &meta.subject, &meta.title];
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        Ok(Document {
            id: format!("{:08x}", crc32fast::hash(name.as_bytes())),
            pages: pages.len(),
            size,
            is_magazine: look.layout.is_some()
                || is_magazine(texts.map(|t| t.as_deref().map(text).unwrap_or_default()), pages.len()),
            cover: render(first, &cache, size, look.layout),
            back: render(last, &cache, size, look.layout),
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

/// How many pixels a page has.
fn pixels(size: (f32, f32)) -> (u32, u32) {
    // As sharp when it is larger.
    let scale = PIXELS / size.0.max(size.1) * (size.1 / HEIGHT.1).max(1.0);
    ((size.0 * scale).round() as u32, (size.1 * scale).round() as u32)
}

fn blank(size: (f32, f32)) -> Picture {
    let (width, height) = pixels(size);
    let white = vec![255; (width * height * 4) as usize];
    Picture { size: (width, height), pixels: crate::player::made::with_levels(white, width, height) }
}

/// `page` in the middle of a white one of `size`.
fn render<'a>(
    page: &'a Page<'a>,
    cache: &RenderCache<'a>,
    size: (f32, f32),
    layout: Option<Layout>,
) -> Picture {
    let (width, height) = pixels(size);
    let (w, h) = page.render_dimensions();
    let pixels = if layout == Some(Layout::Datormagazin) && w > h {
        turned(&draw(page, cache, (height, width)), height as usize)
    } else {
        draw(page, cache, (width, height))
    };
    Picture {
        size: (width, height),
        pixels: crate::player::made::with_levels(pixels, width, height),
    }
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
    /// `size` and `layout` are the document's.
    pub fn new(path: PathBuf, size: (f32, f32), layout: Option<Layout>) -> Self {
        let (wanted, requests) = channel();
        let (sender, pages) = channel();
        thread("reader", move || {
            let read = guarded(|| read(&parse(&path)?, size, layout, &requests, &sender));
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
    pdf: &Pdf,
    size: (f32, f32),
    layout: Option<Layout>,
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
        let Some(page) = pdf.pages().get(index) else { continue };
        let picture = guarded(|| Ok(render(page, &cache, size, layout))).unwrap_or_else(|e| {
            tracing::warn!("page {}: {e:#}", index + 1);
            blank(size)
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
