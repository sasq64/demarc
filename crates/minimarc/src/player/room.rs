//! The drawn room, as `models/room/pack_room.py` wrote it.

use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use glam::Vec3;
use serde::Deserialize;

use super::objects::Bounds;
use super::scene::Block;

const PACK: &[u8] = include_bytes!("../../../../models/room/room.pack");

/// What a vertex has: its position, the texture's u and v, and the lightmap's
/// as two 16 bit fractions.
pub(super) const VERTEX_SIZE: usize = 24;

#[derive(Deserialize)]
pub(super) struct Surface {
    /// One of `Head::textures`.
    pub(super) texture: String,
    pub(super) indices: Span,
    vertices: Span,
    /// It does not shine by itself.
    pub(super) lit: bool,
    pub(super) both_sides: bool,
}

type Span = [usize; 2];

#[derive(Deserialize)]
struct Image {
    size: u32,
    block: u32,
    data: Span,
}

/// The desk lamp's light. Half the cone's angle, how much of that fades, and the light at a metre.
#[derive(Deserialize)]
pub(super) struct Bulb {
    pub(super) at: Vec3,
    pub(super) aim: Vec3,
    pub(super) angle: f32,
    pub(super) blend: f32,
    pub(super) light: Vec3,
    /// For the edges of shadows.
    pub(super) size: f32,
}

#[derive(Deserialize)]
pub(super) struct Rod {
    pub(super) from: Vec3,
    pub(super) to: Vec3,
    pub(super) radius: f32,
}

/// The room as boxes, for the light and for what is put down.
#[derive(Deserialize)]
pub(super) struct Shapes {
    /// Seen from the inside.
    pub(super) room: Block,
    /// The furniture, the desk's top first.
    pub(super) blocks: Vec<Block>,
    pub(super) bulb: Bulb,
    /// The arms and the shade of the lamp.
    pub(super) lamp: Vec<Rod>,
    pub(super) lamp_foot: Bounds,
}

impl Shapes {
    pub(super) fn table(&self) -> &Block {
        &self.blocks[0]
    }
}

pub(super) static SHAPES: LazyLock<Shapes> =
    LazyLock::new(|| head().expect("the embedded room").0.shapes);

fn head() -> Result<(Head, &'static [u8])> {
    ensure!(PACK.starts_with(b"ROOM"), "not a room");
    let end = 8 + u32::from_le_bytes(PACK[4..8].try_into()?) as usize;
    Ok((serde_json::from_slice(&PACK[8..end])?, &PACK[end..]))
}

#[derive(Deserialize)]
struct Head {
    #[cfg_attr(not(test), allow(dead_code))]
    light_max: f32,
    shapes: Shapes,
    surfaces: Vec<Surface>,
    vertices: Span,
    normals: Span,
    indices: Span,
    textures: std::collections::HashMap<String, Image>,
}

/// An ASTC texture with all of its levels, sRGB.
#[derive(Clone, Copy)]
pub(super) struct Texture<'a> {
    pub(super) size: u32,
    /// The side of a block, 4 or 8.
    pub(super) block: u32,
    pub(super) data: &'a [u8],
}

pub(super) struct Room {
    head: Head,
    data: &'static [u8],
    pub(super) positions: Vec<Vec3>,
    pub(super) normals: Vec<Vec3>,
    /// As many of the vertices are lit by something else, the first ones.
    pub(super) lit: usize,
}

fn vector(bytes: &[u8]) -> Vec3 {
    Vec3::from_array(std::array::from_fn(|i| {
        f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
    }))
}

impl Room {
    pub(super) fn new() -> Result<Self> {
        let (head, data) = head()?;
        let part = |[start, end]: Span| data.get(start..end).context("the room is cut off");
        let positions = part(head.vertices)?.chunks_exact(VERTEX_SIZE);
        let normals = part(head.normals)?.chunks_exact(12);
        part(head.indices)?;
        for image in head.textures.values() {
            part(image.data)?;
        }
        let lit = head.surfaces.iter().filter(|s| s.lit);
        let lit = lit.map(|s| s.vertices[1]).max().unwrap_or(0);
        Ok(Self {
            positions: positions.map(vector).collect(),
            normals: normals.map(vector).collect(),
            lit,
            head,
            data,
        })
    }

    fn part(&self, [start, end]: Span) -> &'static [u8] {
        &self.data[start..end]
    }

    pub(super) fn vertices(&self) -> &'static [u8] {
        self.part(self.head.vertices)
    }

    /// 16 bits each.
    pub(super) fn indices(&self) -> &'static [u8] {
        self.part(self.head.indices)
    }

    pub(super) fn surfaces(&self) -> &[Surface] {
        &self.head.surfaces
    }

    /// The vertices, with the texture's coordinates of what lies in each of `rects` (left,
    /// top, right, bottom) from 0 to 1, and the indices of that.
    #[cfg(feature = "quest")]
    pub(super) fn sheets(&self, rects: &[[f32; 4]]) -> (Vec<u8>, Vec<std::ops::Range<usize>>) {
        let mut vertices = self.vertices().to_vec();
        let mut sheets = vec![0..0; rects.len()];
        let surface = self.surfaces().iter().find(|s| s.texture == "posters");
        let Some(surface) = surface else {
            return (vertices, sheets);
        };
        let [first, last] = surface.vertices;
        let mut of = vec![None; last - first];
        let own = vertices.chunks_exact_mut(VERTEX_SIZE).skip(first);
        for (vertex, of) in own.zip(&mut of) {
            let get = |at: usize| f32::from_le_bytes(vertex[at..at + 4].try_into().unwrap());
            let (u, v) = (get(12), get(16));
            *of = rects.iter().position(|[left, top, right, bottom]| {
                (left - 1e-5..=right + 1e-5).contains(&u) && (top - 1e-5..=bottom + 1e-5).contains(&v)
            });
            if let Some([left, top, right, bottom]) = of.map(|i| rects[i]) {
                vertex[12..16].copy_from_slice(&((u - left) / (right - left)).to_le_bytes());
                vertex[16..20].copy_from_slice(&((v - top) / (bottom - top)).to_le_bytes());
            }
        }
        let [start, end] = surface.indices;
        let indices = self.indices()[start * 2..end * 2].chunks_exact(2);
        for (i, index) in (start..).zip(indices) {
            let vertex = u16::from_le_bytes([index[0], index[1]]) as usize;
            if let Some(sheet) = of[vertex - first] {
                let sheet: &mut std::ops::Range<usize> = &mut sheets[sheet];
                // Each is in one piece.
                let first = if sheet.start == sheet.end { i } else { sheet.start };
                *sheet = first..i + 1;
            }
        }
        (vertices, sheets)
    }

    /// Mix what each lit vertex has with its neighbours', `times` over.
    pub(super) fn smooth<const N: usize>(
        &self,
        mut values: Vec<[f32; N]>,
        times: usize,
    ) -> Vec<[f32; N]> {
        let indices = self.indices().chunks_exact(2);
        let indices: Vec<_> = indices
            .map(|i| u16::from_le_bytes([i[0], i[1]]) as usize)
            .collect();
        let lit = |t: &&[usize]| t.iter().all(|&i| i < values.len());
        let triangles: Vec<_> = indices.chunks_exact(3).filter(lit).collect();
        for _ in 0..times {
            let mut sums: Vec<_> = values.iter().map(|v| (*v, 1.0)).collect();
            for t in &triangles {
                for (a, b) in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)] {
                    let (sum, count) = &mut sums[t[a]];
                    for (sum, v) in sum.iter_mut().zip(values[t[b]]) {
                        *sum += v;
                    }
                    *count += 1.0;
                }
            }
            for (value, (sum, count)) in values.iter_mut().zip(sums) {
                *value = sum.map(|v| v / count);
            }
        }
        values
    }

    /// That of a surface, or a lightmap: "light" with the lamp on, "night" without.
    pub(super) fn texture(&self, name: &str) -> Result<Texture<'static>> {
        let image = self.head.textures.get(name).context("no such texture")?;
        Ok(Texture {
            size: image.size,
            block: image.block,
            data: self.part(image.data),
        })
    }
}

impl Texture<'_> {
    /// RGBA, for a GPU without ASTC.
    #[cfg(all(feature = "quest", not(target_os = "android")))]
    pub(super) fn decode(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut data = self.data;
        for level in 0..=self.size.ilog2() {
            let size = (self.size >> level) as usize;
            let block = self.block as usize;
            let (blocks, rest) = data.split_at(size.div_ceil(block).pow(2) * 16);
            data = rest;
            let mut pixels = vec![0; size * size];
            texture2ddecoder::decode_astc(blocks, size, size, block, block, &mut pixels)
                .map_err(anyhow::Error::msg)?;
            for pixel in pixels {
                let [b, g, r, a] = pixel.to_le_bytes();
                out.extend_from_slice(&[r, g, b, a]);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "../tests/room_tests.rs"]
mod tests;
