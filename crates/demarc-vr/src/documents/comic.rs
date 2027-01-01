//! A comic: an archive with a picture for each page, a zip (`.cbz`) or a rar (`.cbr`).

use std::cell::RefCell;
use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::imageops;
use image::{ImageReader, Rgba, RgbaImage};
use zip::ZipArchive;

use super::{POINT, by_number};

/// How high a page is, in metres: the pictures do not say.
const HEIGHT: f32 = 0.26;
/// A picture this near to the shape of the page fills it, as no two scans are of the same size.
const NEAR: f32 = 0.03;
const PICTURES: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "bmp"];

enum Archive {
    Zip(RefCell<ZipArchive<BufReader<File>>>),
    Rar(PathBuf),
}

pub struct Comic {
    archive: Archive,
    /// Which file of the archive each page is.
    pages: Vec<usize>,
}

fn is_page(name: &str) -> bool {
    // A Mac adds a `._` file for each picture.
    let name = Path::new(name);
    !crate::files::is_hidden(name) && PICTURES.contains(&release_io::utils::get_ext(name).as_str())
}

impl Comic {
    /// What the file is counts, as many a `.cbr` is a zip.
    pub fn open(path: &Path) -> Result<Self> {
        let mut start = Vec::new();
        File::open(path)?.take(4).read_to_end(&mut start)?;
        let (archive, names) = if start == b"Rar!" {
            let files = unrar::Archive::new(path).open_for_listing()?;
            let names: Result<Vec<_>, _> =
                files.map(|file| file.map(|file| file.filename.to_string_lossy().into_owned())).collect();
            (Archive::Rar(path.to_owned()), names?)
        } else {
            let zip = ZipArchive::new(BufReader::new(File::open(path)?))?;
            let names = (0..zip.len()).map(|i| zip.name_for_index(i).unwrap_or_default().to_owned());
            let names = names.collect();
            (Archive::Zip(RefCell::new(zip)), names)
        };
        let mut pages: Vec<_> = (0..names.len()).filter(|&i| is_page(&names[i])).collect();
        pages.sort_by_cached_key(|&i| by_number(&names[i]));
        ensure!(!pages.is_empty(), "no pictures in it");
        Ok(Self { archive, pages })
    }

    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    pub fn page(&self, index: usize) -> Result<RgbaImage> {
        let file = *self.pages.get(index).context("no such page")?;
        let bytes = match &self.archive {
            Archive::Zip(zip) => {
                let mut bytes = Vec::new();
                zip.borrow_mut().by_index(file)?.read_to_end(&mut bytes)?;
                bytes
            }
            Archive::Rar(path) => unrar_file(path, file)?,
        };
        let mut picture = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?.decode()?.into_rgba8();
        ensure!(picture.width() > 0 && picture.height() > 0, "a page without a size");
        for Rgba([r, g, b, a]) in picture.pixels_mut().filter(|pixel| pixel.0[3] < 255) {
            for value in [r, g, b] {
                *value = 255 - ((255 - *value) as u32 * *a as u32 / 255) as u8;
            }
            *a = 255;
        }
        Ok(picture)
    }
}

fn unrar_file(path: &Path, file: usize) -> Result<Vec<u8>> {
    let mut archive = unrar::Archive::new(path).open_for_processing()?;
    for _ in 0..file {
        archive = archive.read_header()?.context("the archive is shorter")?.skip()?;
    }
    Ok(archive.read_header()?.context("the archive is shorter")?.read()?.0)
}

/// Of a page, in points.
pub fn dimensions(picture: &RgbaImage) -> (f32, f32) {
    let high = HEIGHT / POINT;
    (high * picture.width() as f32 / picture.height() as f32, high)
}

/// The pixels of `picture` in that size.
pub fn stretch(picture: &RgbaImage, (width, height): (u32, u32)) -> Result<Vec<u8>> {
    let from = ImageRef::new(picture.width(), picture.height(), picture.as_raw(), PixelType::U8x4)?;
    let mut drawn = Image::new(width, height, PixelType::U8x4);
    let filter = ResizeAlg::Convolution(FilterType::CatmullRom);
    let options = ResizeOptions::new().resize_alg(filter).use_alpha(false);
    Resizer::new().resize(&from, &mut drawn, &options)?;
    Ok(drawn.into_vec())
}

/// `picture` in the middle of a white page.
pub fn draw(picture: &RgbaImage, (width, height): (u32, u32)) -> Result<Vec<u8>> {
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    let (across, down) = (width as f32 / w, height as f32 / h);
    let scale = across.min(down);
    let is_near = (across / down - 1.0).abs() < NEAR;
    let (w, h) = if is_near {
        (width, height)
    } else {
        (((w * scale).round() as u32).clamp(1, width), ((h * scale).round() as u32).clamp(1, height))
    };
    let drawn = stretch(picture, (w, h))?;
    if is_near {
        return Ok(drawn);
    }
    let drawn = RgbaImage::from_raw(w, h, drawn).context("as large as it was made")?;
    let mut page = RgbaImage::from_pixel(width, height, Rgba([255; 4]));
    imageops::replace(&mut page, &drawn, ((width - w) / 2).into(), ((height - h) / 2).into());
    Ok(page.into_raw())
}

#[cfg(test)]
#[path = "../tests/comic_tests.rs"]
pub(crate) mod tests;
