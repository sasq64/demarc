//! Just enough of glTF for the models: the textured meshes of a `.glb`, all with
//! the same textures. Nodes may be moved and turned, but not scaled.

use anyhow::{Context, Result, ensure};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use image::RgbImage;
use serde_json::Value;

pub(super) struct Vertex {
    pub(super) position: Vec3,
    pub(super) normal: Vec3,
    pub(super) uv: Vec2,
    /// Where u grows, and the side that v does.
    pub(super) tangent: Vec4,
    /// What it shines by itself, linear.
    pub(super) glow: Vec3,
}

/// One of the file's nodes.
pub(super) struct Part {
    pub(super) name: String,
    pub(super) position: Vec3,
    pub(super) rotation: Quat,
    pub(super) vertices: std::ops::Range<usize>,
}

#[derive(Default)]
pub(super) struct Mesh {
    pub(super) parts: Vec<Part>,
    pub(super) vertices: Vec<Vertex>,
    pub(super) indices: Vec<u32>,
}

/// The textures' smaller copies follow them, from the largest.
pub(super) struct Textures {
    /// sRGB, with how open it is to the light as alpha.
    pub(super) color: Vec<u8>,
    pub(super) color_size: u32,
    /// Linear.
    pub(super) normal: Vec<u8>,
    pub(super) normal_size: u32,
}

/// Normals larger than this are halved.
const NORMAL_SIZE: u32 = 2048;

struct Glb<'a> {
    json: Value,
    data: &'a [u8],
}

fn index(value: &Value) -> Result<usize> {
    value
        .as_u64()
        .map(|i| i as usize)
        .context("missing from the model")
}

impl<'a> Glb<'a> {
    fn new(file: &'a [u8]) -> Result<Self> {
        let size = file.get(12..16).context("not a model")?;
        let end = 20 + u32::from_le_bytes(size.try_into()?) as usize;
        ensure!(file.len() >= end + 8, "the model is cut off");
        Ok(Self {
            json: serde_json::from_slice(&file[20..end])?,
            data: &file[end + 8..],
        })
    }

    fn view(&self, view: &Value) -> Result<&'a [u8]> {
        let view = &self.json["bufferViews"][index(view)?];
        let start = view["byteOffset"].as_u64().unwrap_or(0) as usize;
        let len = index(&view["byteLength"])?;
        self.data.get(start..start + len).context("out of range")
    }

    /// Tightly packed, which is how Blender has them.
    fn floats<const N: usize>(&self, accessor: &Value) -> Result<Vec<[f32; N]>> {
        let accessor = &self.json["accessors"][index(accessor)?];
        ensure!(accessor["componentType"] == 5126, "not floats");
        let bytes = self.view(&accessor["bufferView"])?.chunks_exact(4 * N);
        Ok(bytes
            .map(|b| {
                std::array::from_fn(|i| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()))
            })
            .collect())
    }

    fn indices(&self, accessor: &Value) -> Result<Vec<u32>> {
        let accessor = &self.json["accessors"][index(accessor)?];
        let bytes = self.view(&accessor["bufferView"])?;
        Ok(match accessor["componentType"].as_u64() {
            Some(5123) => bytes
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]) as u32)
                .collect(),
            Some(5125) => bytes
                .chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .collect(),
            _ => anyhow::bail!("unknown indices"),
        })
    }

    /// The nodes with a mesh below `nodes`, and where they are.
    fn place<'b>(&'b self, nodes: &Value, parent: Mat4, out: &mut Vec<(&'b Value, Mat4)>) {
        for node in nodes.as_array().into_iter().flatten() {
            let node = &self.json["nodes"][node.as_u64().unwrap_or(u64::MAX) as usize];
            let float = |key, i: usize| node[key][i].as_f64().map(|v| v as f32);
            let moved = Vec3::from_array([0, 1, 2].map(|i| float("translation", i).unwrap_or(0.0)));
            let turned = Quat::from_array(
                [0, 1, 2, 3].map(|i| float("rotation", i).unwrap_or(Quat::IDENTITY.to_array()[i])),
            );
            let at = parent * Mat4::from_rotation_translation(turned, moved);
            if node["mesh"].is_u64() {
                out.push((node, at));
            }
            self.place(&node["children"], at, out);
        }
    }

    /// The primitives with a texture, their materials, nodes and where they are.
    fn textured(&self) -> impl Iterator<Item = (&Value, &Value, &Value, Mat4)> {
        let mut meshes = Vec::new();
        self.place(
            &self.json["scenes"][0]["nodes"],
            Mat4::IDENTITY,
            &mut meshes,
        );
        meshes
            .into_iter()
            .flat_map(|(node, at)| {
                let mesh = node["mesh"].as_u64().unwrap_or(u64::MAX) as usize;
                let primitives = self.json["meshes"][mesh]["primitives"].as_array();
                primitives.into_iter().flatten().map(move |p| (p, node, at))
            })
            .filter_map(|(primitive, node, at)| {
                let material = primitive["material"].as_u64()? as usize;
                let material = &self.json["materials"][material];
                material["pbrMetallicRoughness"]
                    .get("baseColorTexture")
                    .map(|_| (primitive, material, node, at))
            })
    }

    fn image(&self, texture: &Value) -> Result<RgbImage> {
        let texture = &self.json["textures"][index(&texture["index"])?];
        let image = &self.json["images"][index(&texture["source"])?];
        let bytes = self.view(&image["bufferView"])?;
        let image = image::load_from_memory(bytes)?.into_rgb8();
        ensure!(
            image.width() == image.height() && image.width().is_power_of_two(),
            "a texture of {}x{}",
            image.width(),
            image.height()
        );
        Ok(image)
    }
}

pub(super) fn mesh(file: &[u8]) -> Result<Mesh> {
    let glb = Glb::new(file)?;
    let mut mesh = Mesh::default();
    for (primitive, material, node, at) in glb.textured() {
        let attributes = &primitive["attributes"];
        let positions = glb.floats::<3>(&attributes["POSITION"])?;
        let normals = glb.floats::<3>(&attributes["NORMAL"])?;
        let uvs = glb.floats::<2>(&attributes["TEXCOORD_0"])?;
        let tangents = glb.floats::<4>(&attributes["TANGENT"])?;
        let glow = Vec3::from_array(std::array::from_fn(|i| {
            material["emissiveFactor"][i].as_f64().unwrap_or(0.0) as f32
        }));
        let first = mesh.vertices.len() as u32;
        let vertices = positions
            .iter()
            .zip(&normals)
            .zip(uvs.iter().zip(&tangents));
        mesh.vertices
            .extend(vertices.map(|((p, n), (uv, tangent))| {
                Vertex {
                    position: at.transform_point3(Vec3::from_array(*p)),
                    normal: at.transform_vector3(Vec3::from_array(*n)),
                    uv: Vec2::from_array(*uv),
                    tangent: at
                        .transform_vector3(Vec4::from_array(*tangent).truncate())
                        .extend(tangent[3]),
                    glow,
                }
            }));
        let (_, rotation, position) = at.to_scale_rotation_translation();
        mesh.parts.push(Part {
            name: node["name"].as_str().unwrap_or_default().to_owned(),
            position,
            rotation,
            vertices: first as usize..mesh.vertices.len(),
        });
        let indices = glb.indices(&primitive["indices"])?;
        mesh.indices.extend(indices.iter().map(|i| first + i));
    }
    Ok(mesh)
}

pub(super) fn textures(file: &[u8]) -> Result<Textures> {
    let glb = Glb::new(file)?;
    let (_, material, _, _) = glb.textured().next().context("no textures")?;
    let load = |texture: &Value| glb.image(texture);
    let (color, normal) = std::thread::scope(|scope| {
        let open = scope.spawn(|| load(&material["occlusionTexture"]));
        let normal = scope.spawn(|| -> Result<_> {
            let normal = load(&material["normalTexture"])?;
            let size = normal.width();
            let full = rgba(&normal, |_| 255);
            if size <= NORMAL_SIZE {
                return Ok((with_levels(full, size), size));
            }
            Ok((with_levels(halve(&full, size), size / 2), size / 2))
        });
        let color = load(&material["pbrMetallicRoughness"]["baseColorTexture"]);
        let open = open.join().unwrap();
        let color = color.and_then(|color| {
            let (size, open) = (color.width(), open?);
            ensure!(open.width() <= size, "more occlusion than colour");
            let shrink = size / open.width();
            let open = |i: usize| {
                let (x, y) = (i as u32 % size, i as u32 / size);
                open.get_pixel(x / shrink, y / shrink)[0]
            };
            Ok((with_levels(rgba(&color, open), size), size))
        });
        (color, normal.join().unwrap())
    });
    let ((color, color_size), (normal, normal_size)) = (color?, normal?);
    Ok(Textures {
        color,
        color_size,
        normal,
        normal_size,
    })
}

fn rgba(image: &RgbImage, alpha: impl Fn(usize) -> u8) -> Vec<u8> {
    let pixels = image.as_raw().chunks_exact(3).enumerate();
    let mut out = Vec::with_capacity(image.as_raw().len() / 3 * 4);
    for (i, p) in pixels {
        out.extend_from_slice(&[p[0], p[1], p[2], alpha(i)]);
    }
    out
}

/// An RGBA image of `size` squared at half of that.
fn halve(from: &[u8], size: u32) -> Vec<u8> {
    let row = size as usize * 4;
    let mut out = Vec::with_capacity(from.len() / 4);
    for rows in from.chunks_exact(row * 2) {
        let (a, b) = rows.split_at(row);
        for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
            for c in 0..4 {
                let sum = a[c] as u16 + a[c + 4] as u16 + b[c] as u16 + b[c + 4] as u16;
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    out
}

fn with_levels(mut image: Vec<u8>, size: u32) -> Vec<u8> {
    let mut start = 0;
    let mut size = size;
    while size > 1 {
        let next = halve(&image[start..], size);
        start = image.len();
        image.extend_from_slice(&next);
        size /= 2;
    }
    image
}

#[cfg(test)]
#[path = "../tests/glb_tests.rs"]
mod tests;
