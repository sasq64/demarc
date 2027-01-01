//! The drawn room, as `models/room/pack_room.py` wrote it.

use std::sync::LazyLock;

use anyhow::{Context, Result};
use glam::{Quat, Vec3};
use serde::Deserialize;

use super::objects::Bounds;
use super::pack::{self, Image, Inflated, Span, vector};
use super::panel::Pose;
use super::scene::{Block, SCREEN_CENTER, SCREEN_SIZE};
use crate::settings::Location;

static PACK: LazyLock<&[u8]> = LazyLock::new(|| pack::packed!("room", "room"));
/// The hall of `models/party/pack_party.py`, with a seat for each `Location` there.
static PARTY: LazyLock<&[u8]> = LazyLock::new(|| pack::packed!("party", "party"));
/// The basement of `models/recroom/pack_recroom.py`.
static REC_ROOM: LazyLock<&[u8]> = LazyLock::new(|| pack::packed!("recroom", "recroom"));

/// What a vertex has: its position, the texture's u and v, and the lightmap's
/// as two 16 bit fractions.
pub(super) const VERTEX_SIZE: usize = 24;

#[derive(Deserialize)]
pub(super) struct Surface {
    /// One of `Head::textures`.
    pub(super) texture: String,
    pub(super) indices: Span,
    vertices: Span,
    /// What its indices count from.
    #[serde(default)]
    pub(super) base: usize,
    /// It does not shine by itself.
    pub(super) lit: bool,
    pub(super) both_sides: bool,
}

/// The light of the desk lamp, or of the wall lamp by the bed. Half the cone's angle, how much of that fades, and the light at a metre.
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

/// One of the lights that the lightmap has a channel for.
#[derive(Deserialize)]
pub(super) struct Light {
    pub(super) color: Vec3,
    /// Of the window light: how bright it is at a metre.
    pub(super) brightness: Option<f32>,
    /// Where that light is, if not at what switches it.
    #[serde(default)]
    pub(super) at: Option<Vec3>,
    /// How much of it is on what is on each of `Shapes::tops`, which is then all that it does to what moves about.
    #[serde(default)]
    pub(super) ambient: Vec<f32>,
    /// It is a screen's, and has its picture's colour times this.
    #[serde(default)]
    pub(super) picture: Option<f32>,
    /// What is pointed at to switch it.
    pub(super) hit: Option<Bounds>,
}

/// Where one sits to read.
#[derive(Deserialize)]
pub(super) struct Reading {
    /// What is pointed at to sit there: the bed.
    pub(super) hit: Bounds,
    pub(super) eyes: Vec3,
    /// Of the view about the vertical, in degrees.
    pub(super) turn: f32,
    /// What is pointed at from there to get back.
    pub(super) desk: Bounds,
    /// The lamp beside it goes on for who sits down, and is what one reads by.
    #[serde(default = "yes")]
    pub(super) lamp: bool,
}

fn yes() -> bool {
    true
}

/// A screen in the drawn room that shows the monitor's picture too.
#[derive(Deserialize)]
pub(super) struct Television {
    pub(super) middle: Vec3,
    pub(super) size: glam::Vec2,
    /// Of what it faces about the vertical, in degrees, from the monitor's.
    pub(super) turn: f32,
}

/// A drawer of the furniture, which slides.
#[derive(Deserialize)]
pub(super) struct Drawer {
    pub(super) vertices: Span,
    /// To where it is out.
    pub(super) slide: Vec3,
    /// Its front when shut, which is pointed at.
    pub(super) hit: Bounds,
    /// The space in it that comes out, when shut.
    pub(super) inside: Bounds,
}

#[derive(Deserialize)]
pub(super) struct Rod {
    pub(super) from: Vec3,
    pub(super) to: Vec3,
    pub(super) radius: f32,
}

/// The room as boxes, for the light and for what falls on the desk.
#[derive(Deserialize)]
pub(super) struct Shapes {
    /// Seen from the inside.
    pub(super) room: Block,
    /// The furniture, the desk's top first.
    pub(super) blocks: Vec<Block>,
    /// What else things are put down on: the bed, the shelves and the top of the bookcase.
    #[serde(default)]
    pub(super) rests: Vec<Bounds>,
    /// The top of the shelf over the desk, where disk boxes stand.
    #[serde(default)]
    pub(super) box_shelf: Option<Bounds>,
    /// The top of the nightstand.
    #[serde(default)]
    pub(super) nightstand: Option<Bounds>,
    pub(super) bulb: Bulb,
    #[serde(default)]
    pub(super) wall_bulb: Option<Bulb>,
    /// The arms and the shade of the lamp.
    pub(super) lamp: Vec<Rod>,
    pub(super) lamp_foot: Bounds,
    pub(super) reading: Option<Reading>,
    /// More such places.
    #[serde(default)]
    pub(super) sits: Vec<Reading>,
    /// More tops that things are put down on, as the nightstand's.
    #[serde(default)]
    pub(super) tables: Vec<Bounds>,
    #[serde(default)]
    pub(super) tv: Option<Television>,
    /// The lightmap's red, green, blue and alpha: the desk lamp, the street, and what else can be switched.
    /// A hall has none, and its lightmap is the light.
    #[serde(default)]
    pub(super) lights: Vec<Light>,
    #[serde(default)]
    pub(super) drawers: Vec<Drawer>,
    /// What is pointed at to go from the room to the party, or back.
    #[serde(default)]
    pub(super) doors: Vec<Bounds>,
    /// Where the pack's mesh is, seen from here.
    #[serde(default)]
    pub(super) at: Vec3,
    /// A hall's own light on what faces up, in place of a lamp's.
    #[serde(default)]
    pub(super) sky: Option<Vec3>,
    /// What a white picture adds where the lightmap's alpha is 1. Without it the vertices have
    /// the screen's light.
    #[serde(default)]
    pub(super) big: f32,
}

impl Television {
    /// Where the monitor's picture would be, and how large, to be this one's.
    pub(super) fn pose(&self, place: &Pose) -> Pose {
        let scale = place.scale * self.size.x / SCREEN_SIZE.x;
        let rotation = place.rotation * Quat::from_rotation_y(self.turn.to_radians());
        Pose { position: place.at(self.middle) - rotation * (SCREEN_CENTER * scale), rotation, scale }
    }
}

impl Shapes {
    pub(super) fn table(&self) -> &Block {
        &self.blocks[0]
    }

    /// Where else one sits, besides the desk.
    pub(super) fn seats(&self) -> impl Iterator<Item = &Reading> {
        self.reading.iter().chain(&self.sits)
    }

    /// A party's hall, lit by its lightmaps alone.
    pub(super) fn is_hall(&self) -> bool {
        self.big > 0.0
    }
}

/// Those of each `Location`.
static SHAPES: LazyLock<[Shapes; 4]> = LazyLock::new(|| {
    let head = |file| pack::open::<Head>(file, b"ROOM").expect("the embedded room").0;
    let (room, hall, rec_room) = (head(*PACK), head(*PARTY), head(*REC_ROOM));
    let [floor] = hall.seats.try_into().ok().expect("a seat on the floor");
    [room.shapes, hall.shapes, floor, rec_room.shapes]
});

pub(super) fn shapes(location: Location) -> &'static Shapes {
    &SHAPES[location as usize]
}

fn head(location: Location) -> Result<(Head, &'static [u8])> {
    let file = match location {
        Location::Room => *PACK,
        Location::Tower | Location::Floor => *PARTY,
        Location::RecRoom => *REC_ROOM,
    };
    pack::open(file, b"ROOM")
}

#[derive(Deserialize)]
struct Head {
    #[cfg_attr(not(test), allow(dead_code))]
    light_max: f32,
    shapes: Shapes,
    /// Of the other seats.
    #[serde(default)]
    seats: Vec<Shapes>,
    surfaces: Vec<Surface>,
    vertices: Span,
    normals: Span,
    indices: Span,
    textures: std::collections::HashMap<String, Image>,
}

pub(super) struct Room {
    head: Head,
    data: &'static [u8],
    pub(super) positions: Vec<Vec3>,
    pub(super) normals: Vec<Vec3>,
    /// As many of the vertices are lit by something else, the first ones.
    pub(super) lit: usize,
    /// Its lightmap has the screen's light.
    pub(super) by_map: bool,
    /// `Shapes::at`.
    at: Vec3,
}

impl Room {
    pub(super) fn new(location: Location) -> Result<Self> {
        let (head, data) = head(location)?;
        let shapes = shapes(location);
        let part = |span| pack::part(data, span);
        let positions = part(head.vertices)?.as_chunks::<VERTEX_SIZE>().0;
        let normals = part(head.normals)?.as_chunks::<12>().0;
        part(head.indices)?;
        for image in head.textures.values() {
            part(image.data)?;
        }
        let lit = head.surfaces.iter().filter(|s| s.lit);
        let lit = lit.map(|s| s.vertices[1]).max().unwrap_or(0);
        Ok(Self {
            positions: positions.iter().map(|p| vector(p)).collect(),
            normals: normals.iter().map(|n| vector(n)).collect(),
            lit,
            by_map: shapes.is_hall(),
            at: shapes.at,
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

    /// 16 bits each, from each surface's `base`.
    pub(super) fn indices(&self) -> &'static [u8] {
        self.part(self.head.indices)
    }

    pub(super) fn surfaces(&self) -> &[Surface] {
        &self.head.surfaces
    }

    /// The vertices, with the texture's coordinates of what lies in each of `rects` (left,
    /// top, right, bottom) from 0 to 1, and the indices of that.
    pub(super) fn sheets(&self, rects: &[[f32; 4]]) -> (Vec<u8>, Vec<std::ops::Range<usize>>) {
        let mut vertices = self.vertices().to_vec();
        if self.at != Vec3::ZERO {
            for vertex in vertices.as_chunks_mut::<VERTEX_SIZE>().0 {
                let at = (vector(vertex) + self.at).to_array();
                vertex[..12].copy_from_slice(bytemuck::cast_slice(&at));
            }
        }
        let mut sheets = vec![0..0; rects.len()];
        let surface = self.surfaces().iter().find(|s| s.texture == "posters");
        let Some(surface) = surface else {
            return (vertices, sheets);
        };
        let [first, last] = surface.vertices;
        let mut of = vec![None; last - first];
        let own = vertices.as_chunks_mut::<VERTEX_SIZE>().0.iter_mut().skip(first);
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
        let indices = self.indices()[start * 2..end * 2].as_chunks::<2>().0;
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
        let indices = self.indices().as_chunks::<2>().0.iter();
        let indices: Vec<_> = indices
            .map(|i| u16::from_le_bytes([i[0], i[1]]) as usize)
            .collect();
        let lit = |t: &&[usize; 3]| t.iter().all(|&i| i < values.len());
        let triangles: Vec<_> = indices.as_chunks::<3>().0.iter().filter(lit).collect();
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

    /// That of a surface, or the lightmap, "light". A hall has "night" too, which is not used.
    pub(super) fn texture(&self, name: &str) -> Result<Inflated> {
        let image = self.head.textures.get(name).context("no such texture")?;
        image.inflate(self.data)
    }
}

#[cfg(test)]
#[path = "tests/room_tests.rs"]
mod tests;
