//! The pictures in the Local folder's `Wall`, as the posters of the drawn room.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use glam::Vec3;
use image::imageops::{self, FilterType};
use release_io::cache::FileCache;
use serde::Deserialize;
use tracing::{info, warn};

use super::pack::Texture;

/// A texture's side. The picture is squeezed into it.
const SIZE: u32 = 1024;
const BLOCK: u32 = 4;
/// Change this when `convert` gives something else.
const VERSION: u32 = 1;
const CACHE_LIMIT: u64 = 64 << 20;
/// The wall behind the screen, in the coordinates of `Slot::centre`: what is near it gets
/// a picture first.
const FRONT: Vec3 = Vec3::new(0.75, 1.8, 1.18);

/// In the Local folder.
const DIR: &str = "Wall";

/// Where a poster hangs, from `models/room/posters.py`.
#[derive(Deserialize)]
pub(super) struct Slot {
    centre: [f32; 3],
    size: [f32; 2],
    /// Its part of the atlas: left, top, right, bottom.
    pub(super) uv: [f32; 4],
}

pub(super) fn slots() -> Result<Vec<Slot>> {
    #[derive(Deserialize)]
    struct Slots {
        slots: Vec<Slot>,
    }
    let json = include_str!("../../../../../models/room/posters.json");
    Ok(serde_json::from_str::<Slots>(json)?.slots)
}

pub(super) struct Poster {
    /// One of `slots`.
    pub(super) slot: usize,
    data: Vec<u8>,
}

impl Poster {
    pub(super) fn texture(&self) -> Texture<'_> {
        Texture {
            size: SIZE,
            block: BLOCK,
            data: &self.data,
        }
    }
}

pub(super) fn load(slots: &[Slot]) -> Vec<Poster> {
    load_from(&crate::paths::local_dir().join(DIR), &FileCache::new("posters", CACHE_LIMIT), slots)
}

fn load_from(dir: &Path, cache: &FileCache, slots: &[Slot]) -> Vec<Poster> {
    let files = match std::fs::read_dir(dir) {
        Ok(files) => files,
        Err(e) => {
            info!("No posters in {}: {e}", dir.display());
            return Vec::new();
        }
    };
    let mut files: Vec<_> = files.flatten().map(|file| file.path()).collect();
    files.sort();
    let sized = files.into_iter().filter_map(|file| {
        let reader = image::ImageReader::open(&file).ok()?;
        match reader.with_guessed_format().ok()?.into_dimensions() {
            Ok((w, h)) => Some((file, w as f32 / h as f32)),
            Err(e) => {
                warn!("Not a poster, {}: {e}", file.display());
                None
            }
        }
    });
    let (files, shapes): (Vec<_>, Vec<_>) = sized.unzip();
    std::thread::scope(|scope| {
        let threads: Vec<_> = assign(&shapes, slots)
            .into_iter()
            .zip(&files)
            .filter_map(|(slot, file)| {
                if slot.is_none() {
                    warn!("No room on the wall for {}", file.display());
                }
                let slot = slot?;
                Some((file, slot, scope.spawn(move || read(file, &slots[slot], cache))))
            })
            .collect();
        let posters = threads.into_iter().filter_map(|(file, slot, thread)| {
            match thread.join().expect("converting a poster failed") {
                Ok(data) => Some(Poster { slot, data }),
                Err(e) => {
                    warn!("No poster of {}: {e:#}", file.display());
                    None
                }
            }
        });
        posters.collect()
    })
}

/// The slot of each picture, if there is one left: the free one nearest its shape, and of
/// equals the one nearest `FRONT`. Wide pictures get the wide slots before the others choose.
fn assign(shapes: &[f32], slots: &[Slot]) -> Vec<Option<usize>> {
    let mut free: Vec<_> = (0..slots.len()).collect();
    let mut found = vec![None; shapes.len()];
    let is_wide = |slot: usize| slots[slot].size[0] > slots[slot].size[1];
    for wide_only in [true, false] {
        for (shape, found) in shapes.iter().zip(&mut found) {
            if found.is_some() || (wide_only && *shape <= 1.0) {
                continue;
            }
            let rank = |slot: usize| {
                let Slot { size, centre, .. } = &slots[slot];
                let off = (shape * size[1] / size[0]).ln().abs();
                let away = Vec3::from_array(*centre).distance(FRONT);
                ((off * 1000.0).round(), away)
            };
            let fits = (0..free.len()).filter(|&i| !wide_only || is_wide(free[i]));
            let best = fits.min_by(|&a, &b| {
                let (a, b) = (rank(free[a]), rank(free[b]));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            });
            *found = best.map(|i| free.remove(i));
        }
    }
    found
}

fn read(file: &Path, slot: &Slot, cache: &FileCache) -> Result<Vec<u8>> {
    let bytes = std::fs::read(file)?;
    let [w, h] = slot.size;
    let key = format!("{VERSION} {:08x} {} {w}x{h}", crc32fast::hash(&bytes), bytes.len());
    let path = cache.get_file(&key, "poster.astc", |path| {
        let image = image::load_from_memory(&bytes)?.into_rgb8();
        std::fs::write(path, convert(&image, w / h)).context("writing it")?;
        info!("Converted {}", file.display());
        Ok(())
    })?;
    let data = std::fs::read(path)?;
    let blocks: u32 = levels().map(|size| size.div_ceil(BLOCK).pow(2)).sum();
    ensure!(data.len() == blocks as usize * 16, "a bad file in the cache");
    Ok(data)
}

fn levels() -> impl Iterator<Item = u32> {
    (0..=SIZE.ilog2()).map(|level| SIZE >> level)
}

/// The middle of the picture that has the `shape` (width by height), as ASTC with all levels.
fn convert(image: &image::RgbImage, shape: f32) -> Vec<u8> {
    let (w, h) = image.dimensions();
    let width = ((h as f32 * shape).round() as u32).clamp(1, w);
    let height = ((w as f32 / shape).round() as u32).clamp(1, h);
    let (x, y) = ((w - width) / 2, (h - height) / 2);
    let cut = imageops::crop_imm(image, x, y, width, height);
    let mut level = imageops::resize(&*cut, SIZE, SIZE, FilterType::CatmullRom);
    let mut out = Vec::new();
    for size in levels() {
        if size < SIZE {
            level = imageops::resize(&level, size, size, FilterType::Triangle);
        }
        for y in (0..size).step_by(4) {
            for x in (0..size).step_by(4) {
                let texels = std::array::from_fn(|i| {
                    let (x, y) = (x + i as u32 % 4, y + i as u32 / 4);
                    let texel = level.get_pixel(x.min(size - 1), y.min(size - 1));
                    Vec3::from_array(texel.0.map(f32::from))
                });
                out.extend_from_slice(&block(&texels).to_le_bytes());
            }
        }
    }
    out
}

/// An ASTC block of 4x4 opaque texels: two colours of 8 bits a channel, and for each
/// texel 3 bits of where it is between them.
fn block(texels: &[Vec3; 16]) -> u128 {
    /// 4x4 weights of 8 steps, one partition, and the colours as plain RGB.
    const MODE: u128 = 0x53 | 8 << 13;
    const STEPS: f32 = 7.0;
    let mean = texels.iter().sum::<Vec3>() / 16.0;
    let spread = |axis: Vec3| -> Vec3 {
        let along = texels.iter().map(|t| (t - mean) * (t - mean).dot(axis));
        along.sum()
    };
    // The way they differ most.
    let mut axis = [Vec3::X, Vec3::Y, Vec3::Z]
        .map(spread)
        .into_iter()
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        .unwrap()
        .normalize_or_zero();
    for _ in 0..4 {
        axis = spread(axis).normalize_or_zero();
    }
    let along = texels.map(|t| (t - mean).dot(axis));
    let low = along.into_iter().fold(f32::INFINITY, f32::min);
    let high = along.into_iter().fold(f32::NEG_INFINITY, f32::max);
    let round = |color: Vec3| color.round().clamp(Vec3::ZERO, Vec3::splat(255.0));
    let mut ends = [low, high].map(|at| round(mean + axis * at));
    let weigh = |[from, to]: [Vec3; 2]| {
        let way = to - from;
        let scale = STEPS / way.length_squared().max(1.0);
        texels.map(|t| ((t - from).dot(way) * scale).round().clamp(0.0, STEPS))
    };
    let miss = |[from, to]: [Vec3; 2], weights: &[f32; 16]| -> f32 {
        let texels = texels.iter().zip(weights);
        texels
            .map(|(t, w)| from.lerp(to, w / STEPS).distance_squared(*t))
            .sum()
    };
    let mut weights = weigh(ends);

    // The colours that fit these weights best.
    let (mut aa, mut ab, mut bb) = (0.0, 0.0, 0.0);
    let (mut a_sum, mut b_sum) = (Vec3::ZERO, Vec3::ZERO);
    for (t, w) in texels.iter().zip(weights) {
        let b = w / STEPS;
        let a = 1.0 - b;
        (aa, ab, bb) = (aa + a * a, ab + a * b, bb + b * b);
        (a_sum, b_sum) = (a_sum + t * a, b_sum + t * b);
    }
    let det = aa * bb - ab * ab;
    if det > 1e-3 {
        let fitted = [a_sum * bb - b_sum * ab, b_sum * aa - a_sum * ab].map(|c| round(c / det));
        let new = weigh(fitted);
        if miss(fitted, &new) < miss(ends, &weights) {
            (ends, weights) = (fitted, new);
        }
    }

    // The other way round means something else.
    if ends[0].element_sum() > ends[1].element_sum() {
        ends.swap(0, 1);
        weights = weights.map(|w| STEPS - w);
    }
    let mut bits = MODE;
    for i in 0..6 {
        bits |= (ends[i % 2][i / 2] as u128) << (17 + 8 * i);
    }
    // From the top down.
    let weights = weights.iter().enumerate();
    let weights = weights.fold(0u128, |all, (i, w)| all | (*w as u128) << (3 * i));
    bits | weights.reverse_bits()
}

#[cfg(test)]
#[path = "../../tests/posters_tests.rs"]
mod tests;
