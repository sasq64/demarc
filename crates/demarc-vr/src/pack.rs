//! What `models/pack.py` writes: a magic, the length of the JSON, the JSON, then the data.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use glam::{Quat, Vec3};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::objects::Object;

pub(super) type Span = [usize; 2];

/// The JSON of a file, and the data.
pub(super) fn open<T: DeserializeOwned>(
    file: &'static [u8],
    magic: &[u8; 4],
) -> Result<(T, &'static [u8])> {
    ensure!(file.starts_with(magic), "not a pack");
    let size = file.get(4..8).context("cut off")?;
    let end = 8 + u32::from_le_bytes(size.try_into()?) as usize;
    let head = file.get(8..end).context("cut off")?;
    Ok((serde_json::from_slice(head)?, &file[end..]))
}

pub(super) fn part(data: &'static [u8], [start, end]: Span) -> Result<&'static [u8]> {
    data.get(start..end).context("cut off")
}

pub(super) fn vector(bytes: &[u8]) -> Vec3 {
    Vec3::from_array(std::array::from_fn(|i| {
        f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
    }))
}

/// An ASTC texture with all of its levels.
#[derive(Clone, Copy)]
pub(super) struct Texture<'a> {
    pub(super) size: u32,
    /// The side of a block, 4 or 8.
    pub(super) block: u32,
    pub(super) data: &'a [u8],
}

#[derive(Deserialize)]
pub(super) struct Image {
    pub(super) size: u32,
    pub(super) block: u32,
    pub(super) data: Span,
}

impl Image {
    pub(super) fn inflate(&self, data: &'static [u8]) -> Result<Inflated> {
        let mut out = Vec::new();
        let mut from = flate2::read::ZlibDecoder::new(part(data, self.data)?);
        std::io::Read::read_to_end(&mut from, &mut out)?;
        Ok(Inflated { size: self.size, block: self.block, data: out })
    }
}

/// An `Image` out of its file.
pub(super) struct Inflated {
    pub(super) size: u32,
    pub(super) block: u32,
    pub(super) data: Vec<u8>,
}

impl Inflated {
    pub(super) fn texture(&self) -> Texture<'_> {
        Texture { size: self.size, block: self.block, data: &self.data }
    }
}

#[derive(Deserialize)]
struct Textures {
    color: Image,
    normal: Image,
}

/// One of the file's nodes.
#[derive(Clone, Deserialize)]
pub(super) struct Part {
    pub(super) name: String,
    #[serde(rename = "at")]
    pub(super) position: Vec3,
    #[serde(rename = "turn")]
    pub(super) rotation: Quat,
    vertices: Span,
}

impl Part {
    pub(super) fn range(&self) -> Range<usize> {
        self.vertices[0]..self.vertices[1]
    }
}

#[derive(Deserialize)]
struct Head {
    parts: Vec<Part>,
    positions: Span,
    surface: Span,
    indices: Span,
    textures: serde_json::Value,
}

/// What a vertex has besides its position: the normal and the tangent as four signed 16 bit
/// fractions, the texture's u and v, and what it shines by itself, linear, as four unsigned ones.
/// Without textures that is its colour.
pub(super) const SURFACE_SIZE: usize = 32;

/// Where in it that is.
pub(super) const GLOW: Range<usize> = 24..30;
const METAL: Range<usize> = 30..32;

/// An object as it is drawn, where its pose is.
pub(super) struct Mesh {
    pub(super) parts: Vec<Part>,
    pub(super) positions: Vec<Vec3>,
    pub(super) normals: Vec<Vec3>,
    pub(super) surface: Cow<'static, [u8]>,
    pub(super) indices: Vec<u16>,
}

/// A model's file. It is not compressed in the APK, so this is mapped, not read.
#[cfg(target_os = "android")]
pub(super) fn asset(name: &str) -> &'static [u8] {
    let open = || {
        let file = std::ffi::CString::new(format!("packs/{name}.pack")).ok()?;
        let asset = crate::android::app()?.asset_manager().open(&file)?;
        Box::leak(Box::new(asset)).buffer().ok()
    };
    open().unwrap_or_else(|| panic!("no {name}.pack in the APK"))
}

/// A file of `models/`: an asset of the APK, or built in on the desktop.
macro_rules! packed {
    ($dir:literal, $name:literal) => {{
        #[cfg(target_os = "android")]
        let file: &'static [u8] = crate::pack::asset($name);
        #[cfg(not(target_os = "android"))]
        let file: &'static [u8] =
            include_bytes!(concat!("../../../models/", $dir, "/", $name, ".pack"));
        file
    }};
}
pub(super) use packed;

macro_rules! files {
    ($($name:literal),*) => {
        [$(($name, packed!("packs", $name))),*]
    };
}

static FILES: LazyLock<[(&str, &[u8]); 30]> = LazyLock::new(|| {
    files!(
        "phone", "mouse", "tac2", "c64", "a1200", "1084", "cm14", "tv", "cassette", "floppy525", "floppy35",
        "cartridge", "1541", "bigscreen", "spectrum", "atari800xl", "atari1050", "a1010", "1702", "1950", "sc1224", "rq2102",
        "magholder", "diskbox35", "diskbox525", "atarist", "ps2_55sx", "modelm", "trashcan", "corkboard"
    )
});

fn load(model: &str) -> Result<(Head, &'static [u8])> {
    let file = FILES.iter().find(|(name, _)| *name == model);
    open(file.context("no such model")?.1, b"MODL")
}

impl Mesh {
    pub(super) fn new(object: &Object) -> Result<Self> {
        let (head, data) = load(&object.model)?;
        let mut mesh = Self {
            positions: part(data, head.positions)?
                .as_chunks::<12>()
                .0
                .iter()
                .map(|p| vector(p))
                .collect(),
            normals: Vec::new(),
            surface: Cow::Borrowed(part(data, head.surface)?),
            indices: Vec::new(),
            parts: head.parts,
        };
        let indices = part(data, head.indices)?.as_chunks::<2>().0.iter();
        mesh.indices = indices.map(|i| u16::from_le_bytes([i[0], i[1]])).collect();
        if let Some(node) = &object.node {
            let own = mesh.parts.iter().find(|part| part.name == *node);
            let own = own.context("no such node")?.range();
            mesh.parts.clear();
            mesh.positions = mesh.positions[own.clone()].to_vec();
            let own_surface = own.start * SURFACE_SIZE..own.end * SURFACE_SIZE;
            mesh.surface = Cow::Borrowed(&part(data, head.surface)?[own_surface]);
            mesh.indices.retain(|i| own.contains(&(*i as usize)));
            for i in &mut mesh.indices {
                *i -= own.start as u16;
            }
        }
        for position in &mut mesh.positions {
            *position = object.origin + *position * object.scale;
        }
        for part in &mut mesh.parts {
            part.position = object.origin + part.position * object.scale;
        }
        let normals = mesh.surface.as_chunks::<SURFACE_SIZE>().0.iter().map(|v| {
            let axis = |i: usize| i16::from_le_bytes([v[i * 2], v[i * 2 + 1]]) as f32;
            Vec3::from_array([0, 1, 2].map(axis)).normalize_or_zero()
        });
        mesh.normals = normals.collect();
        Ok(mesh)
    }
}

impl Mesh {
    /// The indices of one of its nodes.
    pub(super) fn part(&self, name: &str) -> Option<Range<u32>> {
        Some(self.indices_of(&self.parts.iter().find(|part| part.name == name)?.range()))
    }

    /// The indices of the vertices of one or more whole nodes.
    pub(super) fn indices_of(&self, vertices: &Range<usize>) -> Range<u32> {
        let at = |vertex| self.indices.partition_point(|i| (*i as usize) < vertex) as u32;
        at(vertices.start)..at(vertices.end)
    }

    /// Whether any of these vertices is metal.
    pub(super) fn is_metal(&self, vertices: &[u16]) -> bool {
        let surface = self.surface.as_chunks::<SURFACE_SIZE>().0;
        vertices.iter().any(|vertex| surface[*vertex as usize][METAL] != [0; 2])
    }

    /// The indices of its labels, which are its last parts: their picture is not the model's.
    pub(super) fn label(&self) -> Option<Range<u32>> {
        let first = self.parts.iter().find(|part| part.name.starts_with("Label"))?.vertices[0];
        let start = self.indices.partition_point(|i| (*i as usize) < first);
        Some(start as u32..self.indices.len() as u32)
    }
}

/// The colour of a model, sRGB with how open it is to the light as alpha, and its normals'
/// x and y as red and alpha.
pub(super) struct Images([Inflated; 2]);

impl Images {
    /// None for a model without.
    pub(super) fn new(model: &str) -> Result<Option<Self>> {
        let (head, data) = load(model)?;
        if head.textures.as_object().is_none_or(|t| t.is_empty()) {
            return Ok(None);
        }
        let Textures { color, normal } = serde_json::from_value(head.textures)?;
        let (color, normal) = std::thread::scope(|scope| {
            let normal = scope.spawn(|| normal.inflate(data));
            (color.inflate(data), normal.join().unwrap())
        });
        Ok(Some(Self([color?, normal?])))
    }

    pub(super) fn textures(&self) -> [Texture<'_>; 2] {
        self.0.each_ref().map(Inflated::texture)
    }
}

impl Texture<'_> {
    /// RGBA, for a GPU without ASTC.
    #[cfg(not(target_os = "android"))]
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
#[path = "tests/pack_tests.rs"]
mod tests;
