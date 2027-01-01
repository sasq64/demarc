//! The room itself, and the textures from a pack.

use super::*;

pub(super) const DESK_SHADE: wgpu::Extent3d = wgpu::Extent3d {
    width: scene::DESK_SHADE.0 as u32,
    height: scene::DESK_SHADE.1 as u32,
    depth_or_array_layers: 1,
};

/// The dirt on the glass, from `models/glass.py`.
const DIRT: &[u8] = include_bytes!("../../../models/glass.png");

/// `Scene::bake_desk`.
pub(super) struct Desk {
    pub(super) placed: Placed,
    pub(super) fine: bool,
    pub(super) shade: Vec<u8>,
}

impl Desk {
    pub(super) fn new(scene: &Scene, placed: Placed, threads: usize) -> Self {
        let fine = crate::settings::get().fine_shadows;
        let shade = scene.bake_desk(&placed, fine, threads);
        Self { placed, fine, shade }
    }
}

/// The drawn room.
pub(super) struct Interior {
    pub(super) vertices: wgpu::Buffer,
    pub(super) indices: wgpu::Buffer,
    /// `Baked::room`.
    pub(super) light: wgpu::Buffer,
    /// Those of each of `Room::surfaces`.
    pub(super) textures: Vec<wgpu::BindGroup>,
    /// The indices of each picture on the wall, and its textures as above.
    pub(super) posters: Vec<(Range<u32>, wgpu::BindGroup)>,
    /// How far out each of `Shapes::drawers` is drawn, and its vertices when shut.
    pub(super) drawers: Vec<(f32, Vec<u8>)>,
    /// Which one it is.
    pub(super) location: Location,
    /// Its lightmaps.
    maps: [wgpu::TextureView; 2],
}

impl Interior {
    pub(super) fn new(xr: &Device, layout: &wgpu::BindGroupLayout, room: &room::Room, location: Location) -> Result<Self> {
        let started = Instant::now();
        let load = |name: &str| astc_texture(xr, room.texture(name)?.texture(), true);
        let light = load("light")?;
        // A hall has no lamp to turn off.
        let night = load("night").unwrap_or_else(|_| light.clone());
        let maps = [light, night];
        let group = |color: &wgpu::TextureView| textures(xr, layout, color, &maps);
        let textures = room.surfaces().iter();
        let textures = textures.map(|surface| Ok(group(&load(&surface.texture)?)));
        let textures = textures.collect::<Result<_>>()?;
        let hung = room.surfaces().iter().any(|s| s.texture == "posters");
        let slots = if hung { posters::slots()? } else { Vec::new() };
        let pictures = posters::load(&slots);
        let rects: Vec<_> = pictures.iter().map(|p| slots[p.slot].uv).collect();
        let (vertices, sheets) = room.sheets(&rects);
        let posters = pictures.iter().zip(sheets).map(|(picture, sheet)| {
            let color = astc_texture(xr, picture.texture(), true)?;
            Ok((sheet.start as u32..sheet.end as u32, group(&color)))
        });
        let posters = posters.collect::<Result<_>>()?;
        info!("loaded the room in {:?}", started.elapsed());
        let size = (room.positions.len() * size_of::<scene::RoomLight>()) as u64;
        let drawers = room::shapes(location).drawers.iter();
        let shut = |[start, end]: [usize; 2]| vertices[start * room::VERTEX_SIZE..end * room::VERTEX_SIZE].to_vec();
        let drawers = drawers.map(|drawer| (0.0, shut(drawer.vertices))).collect();
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        Ok(Self {
            drawers,
            vertices: buffer(&xr.device, &vertices, usage),
            indices: buffer(&xr.device, room.indices(), wgpu::BufferUsages::INDEX),
            light: changing(&xr.device, size),
            textures,
            posters,
            location,
            maps,
        })
    }

    /// Those for something with that `color` and the room's light.
    pub(super) fn textures(&self, xr: &Device, layout: &wgpu::BindGroupLayout, color: &wgpu::TextureView) -> wgpu::BindGroup {
        textures(xr, layout, color, &self.maps)
    }

    /// The parts of `indices` that are not a picture's.
    pub(super) fn rest(&self, [start, end]: [u32; 2]) -> impl Iterator<Item = Range<u32>> {
        let inside = |sheet: &&Range<u32>| start <= sheet.start && sheet.end <= end;
        let sheets = self.posters.iter().map(|(sheet, _)| sheet);
        let mut sheets: Vec<_> = sheets.filter(inside).cloned().collect();
        sheets.sort_by_key(|sheet| sheet.start);
        let starts = std::iter::once(start).chain(sheets.clone().into_iter().map(|s| s.end));
        let ends = sheets.into_iter().map(|s| s.start).chain([end]);
        starts.zip(ends).map(|(start, end)| start..end)
    }
}

fn textures(
    xr: &Device,
    layout: &wgpu::BindGroupLayout,
    color: &wgpu::TextureView,
    [light, night]: &[wgpu::TextureView; 2],
) -> wgpu::BindGroup {
    let entry = |binding, view| wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    };
    xr.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("room"),
        layout,
        entries: &[entry(0, color), entry(1, light), entry(2, night)],
    })
}

pub(super) fn astc_texture(xr: &Device, from: pack::Texture, srgb: bool) -> Result<wgpu::TextureView> {
    let size = (from.size, from.size);
    #[cfg(not(target_os = "android"))]
    if !xr
        .device
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC)
    {
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        return Ok(texture(xr, size, format, &from.decode()?));
    }
    let format = wgpu::TextureFormat::Astc {
        block: match from.block {
            4 => wgpu::AstcBlock::B4x4,
            8 => wgpu::AstcBlock::B8x8,
            other => anyhow::bail!("blocks of {other}"),
        },
        channel: if srgb {
            wgpu::AstcChannel::UnormSrgb
        } else {
            wgpu::AstcChannel::Unorm
        },
    };
    Ok(texture(xr, size, format, from.data))
}

/// Those of a file.
pub(super) fn textures_of<'a>(
    textures: &'a [(&'static str, wgpu::BindGroup)],
    model: &str,
) -> Option<&'a wgpu::BindGroup> {
    let mut textures = textures.iter();
    Some(&textures.find(|(own, _)| *own == model)?.1)
}

/// With smaller copies, or the specks flicker as the head moves.
pub(super) fn dirt_texture(xr: &Device) -> Result<wgpu::TextureView> {
    let mut image = image::load_from_memory(DIRT)?.into_luma8();
    let (width, height) = image.dimensions();
    let levels = width.min(height).ilog2() + 1;
    let mut data = Vec::new();
    for level in 0..levels {
        if level > 0 {
            let (w, h) = (width >> level, height >> level);
            image = image::imageops::resize(&image, w, h, image::imageops::FilterType::Triangle);
        }
        data.extend_from_slice(image.as_raw());
    }
    Ok(texture(
        xr,
        (width, height),
        wgpu::TextureFormat::R8Unorm,
        &data,
    ))
}

/// `data` has all of its levels.
pub(super) fn texture(
    xr: &Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    data: &[u8],
) -> wgpu::TextureView {
    let texture = xr.device.create_texture_with_data(
        &xr.queue,
        &wgpu::TextureDescriptor {
            label: Some("scene"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: width.min(height).ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        Default::default(),
        data,
    );
    texture.create_view(&Default::default())
}
