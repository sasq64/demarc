//! A 3D model out of a `.glb` file, as a thing that is only carried.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use glam::{Mat3, Mat4, Vec2, Vec3};
use gltf::image::Source;
use image::{Rgba, RgbaImage};

use super::book::Shape;
use super::objects::Bounds;
use crate::documents::Picture;
use crate::documents::art;

/// How long it is at most, in metres, and its vertices, whose indices have 16 bits.
const LONGEST: f32 = 0.5;
const VERTICES: usize = 65_535;
/// How large the picture of one of its materials is at most.
const PIXELS: u32 = 1024;
const GLOSS: f32 = 0.4;

pub(super) struct Prop {
    /// The middle of its foot is at 0.
    pub(super) shape: Shape,
    pub(super) picture: Picture,
    pub(super) bounds: Bounds,
}

/// Three corners: where they are, their normals, and where on the picture of a material.
struct Triangle {
    at: [Vec3; 3],
    normals: [Vec3; 3],
    uvs: [Vec2; 3],
    material: usize,
}

impl Prop {
    pub(super) fn open(path: &Path) -> Result<Self> {
        Self::read(&std::fs::read(path)?)
    }

    fn read(file: &[u8]) -> Result<Self> {
        let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(file)?;
        let blob = blob.context("its data is in another file: save it as a .glb")?;
        let scene = document.default_scene().or_else(|| document.scenes().next()).context("no scene")?;
        // What has no material gets the one after the others.
        let plain = document.materials().len();
        let mut triangles = Vec::new();
        let mut nodes: Vec<_> = scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect();
        while let Some((node, parent)) = nodes.pop() {
            let place = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            for part in node.mesh().iter().flat_map(|mesh| mesh.primitives()) {
                add(&mut triangles, &part, &blob, place, plain)?;
            }
            nodes.extend(node.children().map(|child| (child, place)));
        }
        ensure!(!triangles.is_empty(), "no triangles");
        ensure!(triangles.len() * 3 <= VERTICES, "more than {} triangles", VERTICES / 3);
        let corners = || triangles.iter().flat_map(|own| own.at);
        ensure!(corners().all(|at| at.is_finite()), "not a number");
        let (min, max) = corners().fold((Vec3::MAX, Vec3::MIN), |(a, b), at| (a.min(at), b.max(at)));
        let size = max - min;
        ensure!(size.max_element() <= LONGEST, "larger than {LONGEST} m: {size}");
        // A flat one can be hit too.
        let half = size.max(Vec3::splat(0.001)).with_y(0.0) / 2.0;
        let bounds = Bounds { min: -half, max: half.with_y(size.y.max(0.001)) };

        let pictures = document.materials().map(|own| picture(&own, &blob)).collect::<Result<Vec<_>>>()?;
        let grey = RgbaImage::from_pixel(8, 8, Rgba([200, 200, 200, 255]));
        let pictures: Vec<_> = pictures.iter().chain([&grey]).collect();
        let (picture, places) = art::atlas(&pictures);
        let foot = ((min + max) / 2.0).with_y(min.y);
        let mut shape = Shape::with_gloss(GLOSS);
        for Triangle { at, normals, uvs, material } in triangles {
            let (min, max) = places[material];
            // One that repeats goes on over the edge of the picture at most.
            let whole = uvs[0].min(uvs[1]).min(uvs[2]).floor();
            for ((at, normal), uv) in at.into_iter().zip(normals).zip(uvs) {
                let uv = min + (max - min) * (uv - whole).clamp(Vec2::ZERO, Vec2::ONE);
                shape.indices.push(shape.positions.len() as u16);
                shape.add(at - foot, normal, normal.any_orthonormal_vector(), uv);
            }
        }
        Ok(Self { shape, picture, bounds })
    }
}

fn add(triangles: &mut Vec<Triangle>, part: &gltf::Primitive, blob: &[u8], place: Mat4, plain: usize) -> Result<()> {
    if part.mode() != gltf::mesh::Mode::Triangles {
        return Ok(());
    }
    let reader = part.reader(|buffer| matches!(buffer.source(), gltf::buffer::Source::Bin).then_some(blob));
    let positions: Vec<_> = reader.read_positions().context("no positions")?.map(Vec3::from).collect();
    let normals: Option<Vec<_>> = reader.read_normals().map(|all| all.map(Vec3::from).collect());
    let uvs: Option<Vec<_>> = reader.read_tex_coords(0).map(|all| all.into_f32().map(Vec2::from).collect());
    let indices: Vec<_> = match reader.read_indices() {
        Some(all) => all.into_u32().map(|i| i as usize).collect(),
        None => (0..positions.len()).collect(),
    };
    let turn = Mat3::from_mat4(place);
    let mirrors = turn.determinant() < 0.0;
    let upright = turn.inverse().transpose();
    let material = part.material();
    let own = material.index().unwrap_or(plain);
    for corners in indices.as_chunks::<3>().0 {
        let mut corners = *corners;
        if mirrors {
            corners.swap(1, 2);
        }
        ensure!(corners.iter().all(|i| *i < positions.len()), "no such vertex");
        let at = corners.map(|i| place.transform_point3(positions[i]));
        let flat = (at[1] - at[0]).cross(at[2] - at[0]).normalize_or(Vec3::Y);
        let normal = |i: usize| Some((upright * *normals.as_ref()?.get(i)?).normalize_or(flat));
        let normals = corners.map(|i| normal(i).unwrap_or(flat));
        let uvs = corners.map(|i| uvs.as_ref().and_then(|all| all.get(i)).copied().unwrap_or_default());
        triangles.push(Triangle { at, normals, uvs, material: own });
        if material.double_sided() {
            let back = |own: [Vec3; 3]| [own[0], own[2], own[1]];
            triangles.push(Triangle {
                at: back(at),
                normals: back(normals).map(|normal| -normal),
                uvs: [uvs[0], uvs[2], uvs[1]],
                material: own,
            });
        }
    }
    Ok(())
}

/// The base colour of a material, with its factor.
fn picture(material: &gltf::Material, blob: &[u8]) -> Result<RgbaImage> {
    let base = material.pbr_metallic_roughness();
    let factor = base.base_color_factor();
    let mut picture = match base.base_color_texture() {
        Some(texture) => {
            let Source::View { view, .. } = texture.texture().source().source() else {
                anyhow::bail!("a picture in another file");
            };
            let bytes = blob.get(view.offset()..view.offset() + view.length()).context("a picture that is cut off")?;
            art::no_larger(image::load_from_memory(bytes)?.into_rgba8(), PIXELS)
        }
        None => RgbaImage::from_pixel(8, 8, Rgba([255; 4])),
    };
    // The factor is linear.
    let factor = [0, 1, 2].map(|i| factor[i].clamp(0.0, 1.0).powf(1.0 / 2.2));
    for pixel in picture.pixels_mut() {
        for (value, factor) in pixel.0.iter_mut().zip(factor) {
            *value = (*value as f32 * factor).round() as u8;
        }
        pixel.0[3] = 255;
    }
    Ok(picture)
}

#[cfg(test)]
#[path = "tests/prop_tests.rs"]
pub(super) mod tests;
