//! A box of a game, as the `container.toml` of its directory has it, and what is printed on it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use glam::Vec2;
use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use serde::Deserialize;
use toml::Table;

use super::Picture;
use super::spine::{Spine, color, edge};
use crate::disks::{self, Disk};
use crate::drawing::with_levels;
use crate::files::{self, CONTAINER, is_document, is_prop};

/// How many pixels the longer side of its front has.
const PIXELS: f32 = 1024.0;
/// How far each picture goes on at its edges, for its smaller copies.
const PAD: u32 = 8;
/// In metres, the least and the most of each side.
const SIZES: (f32, f32) = (0.01, 0.6);
const CARDBOARD: Rgba<u8> = Rgba([150, 130, 105, 255]);

/// How it opens.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum BoxType {
    /// By a flap at its top.
    Simple,
    /// With a lid that comes off.
    Lid,
    /// As a book.
    Book,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    /// Of the cover or the lid.
    Inside,
}

impl Side {
    const ALL: [Self; 7] =
        [Self::Left, Self::Front, Self::Right, Self::Back, Self::Inside, Self::Top, Self::Bottom];
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Container {
    r#type: BoxType,
    /// Its width, height and depth in mm.
    size: [f32; 3],
    /// From its left, top, right and bottom to where things lie in it, in mm.
    margins: Option<[f32; 4]>,
    color: Option<String>,
    contents: Option<Vec<String>>,
    front: Option<Table>,
    back: Option<Table>,
    left: Option<Table>,
    right: Option<Table>,
    top: Option<Table>,
    bottom: Option<Table>,
    inside: Option<Table>,
}

/// A part of a picture or of a page of a document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    image: Option<String>,
    pdf: Option<String>,
    /// From 1.
    page: Option<usize>,
    /// The left, top, width and height, of 1.
    rect: Option<[f32; 4]>,
    /// With it the picture keeps its shape, on that colour, and lies as a spine's text does.
    bg_color: Option<String>,
}

/// What is on one side.
enum Print {
    Cut(Cut),
    Spine(Spine),
}

impl Print {
    fn parse(table: Table) -> Result<Self> {
        if !table.contains_key("image") && !table.contains_key("pdf") {
            let spine: Spine = table.try_into()?;
            spine.check()?;
            return Ok(Self::Spine(spine));
        }
        let cut: Cut = table.try_into()?;
        ensure!(cut.image.is_none() || cut.pdf.is_none() && cut.page.is_none(), "either an image or a page of a pdf");
        ensure!(cut.page != Some(0), "the first page is 1");
        cut.bg_color.as_deref().map(color).transpose()?;
        let [x, y, w, h] = cut.rect.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let is_inside = x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0 && x + w <= 1.001 && y + h <= 1.001;
        ensure!(is_inside, "not on the page: {:?}", cut.rect);
        Ok(Self::Cut(cut))
    }
}

/// Something in a box, which stays its own.
#[derive(Clone)]
pub enum Content {
    Document(PathBuf),
    Disk(Box<Disk>),
    /// A 3D model.
    Prop(PathBuf),
}

impl Content {
    fn path(&self) -> &Path {
        match self {
            Self::Document(path) | Self::Prop(path) => path,
            Self::Disk(disk) => &disk.image,
        }
    }
}

pub struct Package {
    pub dir: PathBuf,
    pub kind: BoxType,
    /// Its width, height and depth in metres.
    pub size: [f32; 3],
    /// From its left, top, right and bottom to where things lie in it, in metres. With 0 it is its cardboard.
    pub margins: [f32; 4],
    color: Rgba<u8>,
    contents: Option<Vec<String>>,
    /// In the order of `Side::ALL`.
    prints: [Option<Print>; 7],
}

/// Whether `table`, of a `container.toml`, is about a box of a game.
pub(super) fn is_package(table: &Table) -> bool {
    table.contains_key("type")
}

impl Package {
    pub fn read(dir: PathBuf) -> Result<Self> {
        let table = super::library::read(&dir.join(CONTAINER));
        let Container { r#type, size, margins, color: own, contents, front, back, left, right, top, bottom, inside } =
            table.try_into()?;
        let size = size.map(|mm| mm / 1000.0);
        ensure!(size.iter().all(|v| (SIZES.0..=SIZES.1).contains(v)), "size: each is from 10 to 600 mm");
        let margins = margins.unwrap_or_default().map(|mm| mm / 1000.0);
        ensure!(r#type != BoxType::Simple || margins == [0.0; 4], "margins: not with a flap");
        ensure!(margins.iter().all(|v| *v >= 0.0), "margins: none is less than 0");
        let is_open = (0..2).all(|i| size[i] - margins[i] - margins[i + 2] >= SIZES.0);
        ensure!(is_open, "margins: at least 10 mm must be left");
        let warn = |e: anyhow::Error| tracing::warn!("{}: {e:#}", dir.display());
        let prints = [left, front, right, back, inside, top, bottom];
        let prints = prints.map(|own| Print::parse(own?).inspect_err(|e| tracing::warn!("{}: {e:#}", dir.display())).ok());
        let own = own.and_then(|own| color(&own).map_err(warn).ok());
        Ok(Self { kind: r#type, size, margins, color: own.unwrap_or(CARDBOARD), contents, prints, dir })
    }

    /// What is in it: what it says, or else all there is.
    pub fn contents(&self) -> Vec<Content> {
        let documents = super::files(&self.dir).into_iter().map(Content::Document);
        let disks = disks::all(&self.dir).into_iter().map(|disk| Content::Disk(Box::new(disk)));
        let mut props: Vec<_> = files::visible(&self.dir).into_iter().filter(|path| is_prop(path)).collect();
        props.sort();
        let mut all: Vec<_> = documents.chain(disks).chain(props.into_iter().map(Content::Prop)).collect();
        let Some(names) = &self.contents else { return all };
        let own = names.iter().filter_map(|name| {
            let at = all.iter().position(|own| own.path().file_name().is_some_and(|own| *own == **name));
            if at.is_none() {
                tracing::warn!("{}: {name} is not there", self.dir.display());
            }
            Some(all.remove(at?))
        });
        own.collect()
    }

    fn print(&self, side: Side) -> Option<&Print> {
        self.prints[Side::ALL.iter().position(|own| *own == side)?].as_ref()
    }

    /// A side's picture as `cut` has it, in that size.
    fn cut(&self, cut: &Cut, size: (u32, u32)) -> Result<RgbaImage> {
        let name = cut.image.as_ref().or(cut.pdf.as_ref()).context("no picture")?;
        let path = self.dir.join(name);
        let rect = cut.rect.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let bg_color = &cut.bg_color;
        let cut = if cut.pdf.is_some() {
            ensure!(is_document(&path), "no document");
            super::cut(&path, cut.page.unwrap_or(1) - 1, rect, size)
        } else {
            let open = || Ok(image::ImageReader::open(&path)?.with_guessed_format()?.decode()?.into_rgba8());
            open().map(|picture| part(&picture, rect))
        };
        let mut cut = cut.with_context(|| name.clone())?;
        let own = bg_color.as_deref().and_then(|own| color(own).ok());
        let back = own.unwrap_or(self.color);
        for pixel in cut.pixels_mut().filter(|pixel| pixel.0[3] < 255) {
            let alpha = pixel.0[3] as u32;
            pixel.0 = std::array::from_fn(|i| ((pixel.0[i] as u32 * alpha + back.0[i] as u32 * (255 - alpha)) / 255) as u8);
            pixel.0[3] = 255;
        }
        let stretch = |size: (u32, u32)| {
            RgbaImage::from_raw(size.0, size.1, super::comic::stretch(&cut, size)?).context("its size")
        };
        if own.is_none() {
            return stretch(size);
        }
        let (w, h) = (cut.width() as f32, cut.height() as f32);
        let scale = (size.0 as f32 / w).min(size.1 as f32 / h);
        let fit = stretch([w, h].map(|v| ((v * scale).round() as u32).max(1)).into())?;
        let mut whole = RgbaImage::from_pixel(size.0, size.1, back);
        let middle = |whole: u32, own: u32| (whole as i64 - own as i64) / 2;
        imageops::overlay(&mut whole, &fit, middle(size.0, fit.width()), middle(size.1, fit.height()));
        Ok(whole)
    }

    /// What is on `side`, seen from outside with the top up, or for the top and the bottom with the front on that side.
    fn side(&self, side: Side, (width, height): (u32, u32), front: &RgbaImage) -> RgbaImage {
        // Lying, the sides have the front up or down.
        let is_down = matches!(side, Side::Left | Side::Right);
        let size = if is_down { (height, width) } else { (width, height) };
        let back = if side == Side::Inside { self.color } else { edge(front, side) };
        let lying = match self.print(side) {
            Some(Print::Cut(cut)) => match self.cut(cut, if cut.bg_color.is_some() { size } else { (width, height) }) {
                Ok(picture) if cut.bg_color.is_some() => picture,
                Ok(picture) => return picture,
                Err(e) => {
                    tracing::warn!("{}: {e:#}", self.dir.display());
                    RgbaImage::from_pixel(size.0, size.1, back)
                }
            },
            Some(Print::Spine(spine)) => spine.draw(&self.dir, front, size, back),
            None => RgbaImage::from_pixel(size.0, size.1, back),
        };
        // All around a lid they are read with the front up.
        let is_over = self.kind == BoxType::Lid && matches!(side, Side::Top | Side::Right);
        let lying = if is_over { imageops::rotate180(&lying) } else { lying };
        if is_down { imageops::rotate90(&lying) } else { lying }
    }

    pub fn art(&self) -> Art {
        let [width, height, depth] = self.size;
        let scale = PIXELS / width.max(height);
        let [w, h, d] = [width, height, depth].map(|v| ((v * scale).round() as u32).max(1));
        let blank = RgbaImage::from_pixel(w, h, self.color);
        let front = match self.print(Side::Front) {
            Some(Print::Cut(cut)) => self.cut(cut, (w, h)).unwrap_or_else(|e| {
                tracing::warn!("{}: {e:#}", self.dir.display());
                blank
            }),
            Some(Print::Spine(spine)) => spine.draw(&self.dir, &blank, (w, h), self.color),
            None => blank,
        };
        let mut sides = Vec::new();
        for side in Side::ALL {
            let size = match side {
                Side::Front | Side::Back => (w, h),
                Side::Left | Side::Right => (d, h),
                Side::Top | Side::Bottom => (w, d),
                Side::Inside if self.print(side).is_none() => continue,
                Side::Inside => (w, h),
            };
            let picture = if side == Side::Front { front.clone() } else { self.side(side, size, &front) };
            sides.push((Some(side), picture));
        }
        sides.push((None, RgbaImage::from_pixel(PAD, PAD, self.color)));
        Art::new(&sides)
    }
}

/// The part `rect` of `picture`.
pub(super) fn part(picture: &RgbaImage, [x, y, w, h]: [f32; 4]) -> RgbaImage {
    let (width, height) = (picture.width() as f32, picture.height() as f32);
    let pixels = |v: f32| v.round() as u32;
    let size = (pixels(w * width).max(1), pixels(h * height).max(1));
    imageops::crop_imm(picture, pixels(x * width), pixels(y * height), size.0, size.1).to_image()
}

/// Pictures beside each other in one.
pub struct Art {
    pub picture: Picture,
    pub regions: Regions,
}

/// Where each is in that: its least and its most u and v.
#[derive(Clone, Default)]
pub struct Regions(Vec<(Option<Side>, Vec2, Vec2)>);

impl Regions {
    /// Where a point of a side's picture is. With none it is the plain cardboard.
    pub fn at(&self, side: Option<Side>, uv: Vec2) -> Vec2 {
        let find = |side| self.0.iter().find(|(own, ..)| *own == side);
        let (own, min, max) = match find(side).or_else(|| find(None)) {
            Some(own) => own,
            None => return Vec2::ZERO,
        };
        let uv = if own.is_none() { Vec2::splat(0.5) } else { uv.clamp(Vec2::ZERO, Vec2::ONE) };
        *min + (*max - *min) * uv
    }
}

impl Art {
    fn new(sides: &[(Option<Side>, RgbaImage)]) -> Self {
        let pictures: Vec<_> = sides.iter().map(|(_, picture)| picture).collect();
        let (picture, places) = atlas(&pictures);
        let regions = sides.iter().zip(places).map(|((side, _), (min, max))| (*side, min, max)).collect();
        Self { picture, regions: Regions(regions) }
    }
}

/// One picture of all of `pictures`, and the least and the most u and v of each in that.
pub fn atlas(pictures: &[&RgbaImage]) -> (Picture, Vec<(Vec2, Vec2)>) {
    // In rows, the first of which is as wide as four of the largest.
    let widest = pictures.iter().map(|own| own.width() + 2 * PAD).max().unwrap_or(1);
    let most = (4 * widest).min(4096).max(widest);
    let (mut at, mut row, mut wide) = ((0, 0), 0, 1);
    let mut places = Vec::new();
    for own in pictures {
        let size = (own.width() + 2 * PAD, own.height() + 2 * PAD);
        if at.0 + size.0 > most {
            at = (0, at.1 + row);
            row = 0;
        }
        places.push((at.0 + PAD, at.1 + PAD));
        at.0 += size.0;
        (row, wide) = (row.max(size.1), wide.max(at.0));
    }
    // Textures have sides that can be halved a few times.
    let (width, height) = (wide.next_multiple_of(16), (at.1 + row).max(1).next_multiple_of(16));
    let mut all = RgbaImage::from_pixel(width, height, Rgba([255; 4]));
    for (own, (left, top)) in pictures.iter().zip(&places) {
        let (w, h) = own.dimensions();
        for y in 0..h + 2 * PAD {
            for x in 0..w + 2 * PAD {
                let from = (x.saturating_sub(PAD).min(w - 1), y.saturating_sub(PAD).min(h - 1));
                all.put_pixel(left + x - PAD, top + y - PAD, *own.get_pixel(from.0, from.1));
            }
        }
    }
    let whole = Vec2::new(width as f32, height as f32);
    let regions = pictures.iter().zip(places).map(|(own, (left, top))| {
        let min = Vec2::new(left as f32, top as f32);
        (min / whole, (min + Vec2::new(own.width() as f32, own.height() as f32)) / whole)
    });
    let regions = regions.collect();
    let picture = Picture { size: (width, height), pixels: with_levels(all.into_raw(), width, height) };
    (picture, regions)
}

/// `picture` no larger than `most` on either side.
pub fn no_larger(picture: RgbaImage, most: u32) -> RgbaImage {
    let long = picture.width().max(picture.height());
    if long <= most {
        return picture;
    }
    let size = |v: u32| (v * most / long).max(1);
    imageops::resize(&picture, size(picture.width()), size(picture.height()), FilterType::Triangle)
}

#[cfg(test)]
#[path = "../tests/art_tests.rs"]
mod tests;
