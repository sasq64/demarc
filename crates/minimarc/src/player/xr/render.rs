//! Draws the room around the screen, once for each eye.

use std::ops::Range;
use std::thread::JoinHandle;

use wgpu::util::DeviceExt;

use glam::Mat4;

use super::scene::{self, Baked, Placed, Scene};
use super::*;
use crate::player::{glb, posters, room};
use objects::{Object, Role};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
/// Bytes of the shader's `Uniforms`.
const UNIFORMS: u64 = 336;
pub(super) const NEAR: f32 = 0.02;
/// How much smaller the phone's hole is than the UI, or what is behind shows
/// between them.
const HOLE_INSET: f32 = 0.001;
/// The keyboard's keys are seen at a slant.
const ANISOTROPY: u16 = 4;
/// The larger, the faster a key gets where it goes.
const KEY_SPEED: f32 = 45.0;

const DESK_SHADE: wgpu::Extent3d = wgpu::Extent3d {
    width: scene::DESK_SHADE.0 as u32,
    height: scene::DESK_SHADE.1 as u32,
    depth_or_array_layers: 1,
};

/// The dirt on the glass, from `models/glass.py`.
const DIRT: &[u8] = include_bytes!("../../../models/glass.png");

/// Where an eye is, and the tangents of how far it sees left, right, up and
/// down.
pub(super) struct View {
    pub(super) position: Vec3,
    pub(super) rotation: Quat,
    pub(super) tan: [f32; 4],
}

struct Eye {
    target: Target,
    /// For the room, the keyboard and the monitor.
    uniforms: [wgpu::Buffer; 3],
    bind_groups: [wgpu::BindGroup; 3],
}

/// The scene, and what of it is on the GPU.
struct Model {
    scene: Arc<Scene>,
    baked: Baked,
    /// Its light with things somewhere else.
    baking: Option<JoinHandle<Baked>>,
    /// Where they were last drawn.
    placed: Placed,
    light: wgpu::Buffer,
    positions: wgpu::Buffer,
    /// How far down each of the keys is.
    depths: Vec<f32>,
    colors: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// What each of `Scene::surfaces` has.
    surfaces: Vec<wgpu::Buffer>,
}

impl Model {
    fn new(device: &wgpu::Device, mixed: bool, objects: &[&'static Object]) -> Self {
        let started = Instant::now();
        let of = |role| objects.iter().find(|object| object.role == role).unwrap();
        let scene = Scene::new(mixed, of(Role::Screen), of(Role::Keys));
        let baked = scene.bake(Placed::HOME, scene::cores());
        info!(
            "baked {} vertices in {:?}",
            scene.positions.len(),
            started.elapsed()
        );
        let vertex = wgpu::BufferUsages::VERTEX;
        let indices: Vec<u8> = scene.indices.iter().flat_map(|i| i.to_ne_bytes()).collect();
        Self {
            light: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("light"),
                size: scene.positions.len() as u64 * 12,
                usage: vertex | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            positions: buffer(
                device,
                vectors(&scene.positions),
                vertex | wgpu::BufferUsages::COPY_DST,
            ),
            depths: vec![0.0; scene.keys.len()],
            colors: buffer(device, vectors(&scene.colors), vertex),
            indices: buffer(device, &indices, wgpu::BufferUsages::INDEX),
            surfaces: scene
                .surfaces
                .iter()
                .map(|surface| {
                    let values = surface.vertices.iter().flatten().copied();
                    buffer(device, &floats(values), vertex)
                })
                .collect(),
            scene: Arc::new(scene),
            baked,
            baking: None,
            placed: Placed::HOME,
        }
    }

    /// Have the monitor and the keyboard at `placed`, and once they are still the
    /// light for that. Whether there is new light.
    fn place(&mut self, placed: Placed) -> bool {
        let baked = self.baking.take_if(|baking| baking.is_finished());
        let lit = baked.is_some();
        if let Some(baked) = baked {
            self.baked = baked.join().expect("baking failed");
        }
        let still = self.placed == placed;
        self.placed = placed;
        if still && self.baking.is_none() && !self.baked.placed.is_near(&placed) {
            let scene = self.scene.clone();
            // The rest are for the emulator and the display.
            let threads = (scene::cores() / 2).max(1);
            self.baking = Some(std::thread::spawn(move || scene.bake(placed, threads)));
        }
        lit
    }
}

/// The drawn room.
struct Interior {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// `Baked::room`.
    light: wgpu::Buffer,
    /// Those of each of `Room::surfaces`, with the lamp off and on.
    textures: Vec<[wgpu::BindGroup; 2]>,
    /// The indices of each picture on the wall, and its textures as above.
    posters: Vec<(Range<u32>, [wgpu::BindGroup; 2])>,
}

impl Interior {
    fn new(xr: &Device, layout: &wgpu::BindGroupLayout, room: &room::Room) -> Result<Self> {
        let started = Instant::now();
        let load = |name: &str| room_texture(xr, room.texture(name)?);
        let lights = [load("night")?, load("light")?];
        let groups = |color: &wgpu::TextureView| {
            let entry = |binding, view| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            };
            lights.each_ref().map(|light| {
                xr.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("room"),
                    layout,
                    entries: &[entry(0, color), entry(1, light)],
                })
            })
        };
        let textures = room.surfaces().iter();
        let textures = textures.map(|surface| Ok(groups(&load(&surface.texture)?)));
        let textures = textures.collect::<Result<_>>()?;
        let slots = posters::slots()?;
        let pictures = posters::load(&slots);
        let rects: Vec<_> = pictures.iter().map(|p| slots[p.slot].uv).collect();
        let (vertices, sheets) = room.sheets(&rects);
        let posters = pictures.iter().zip(sheets).map(|(picture, sheet)| {
            let color = room_texture(xr, picture.texture())?;
            Ok((sheet.start as u32..sheet.end as u32, groups(&color)))
        });
        let posters = posters.collect::<Result<_>>()?;
        info!("loaded the room in {:?}", started.elapsed());
        let size = (room.positions.len() * size_of::<scene::RoomLight>()) as u64;
        Ok(Self {
            vertices: buffer(&xr.device, &vertices, wgpu::BufferUsages::VERTEX),
            indices: buffer(&xr.device, room.indices(), wgpu::BufferUsages::INDEX),
            light: changing(&xr.device, size),
            textures,
            posters,
        })
    }

    /// The parts of `indices` that are not a picture's.
    fn rest(&self, [start, end]: [u32; 2]) -> impl Iterator<Item = Range<u32>> {
        let inside = |sheet: &&Range<u32>| start <= sheet.start && sheet.end <= end;
        let sheets = self.posters.iter().map(|(sheet, _)| sheet);
        let mut sheets: Vec<_> = sheets.filter(inside).cloned().collect();
        sheets.sort_by_key(|sheet| sheet.start);
        let starts = std::iter::once(start).chain(sheets.clone().into_iter().map(|s| s.end));
        let ends = sheets.into_iter().map(|s| s.start).chain([end]);
        starts.zip(ends).map(|(start, end)| start..end)
    }
}

fn room_texture(xr: &Device, from: room::Texture) -> Result<wgpu::TextureView> {
    let size = (from.size, from.size);
    #[cfg(not(target_os = "android"))]
    if !xr
        .device
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC)
    {
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        return Ok(texture(xr, size, format, &from.decode()?));
    }
    let format = wgpu::TextureFormat::Astc {
        block: match from.block {
            4 => wgpu::AstcBlock::B4x4,
            8 => wgpu::AstcBlock::B8x8,
            other => anyhow::bail!("blocks of {other}"),
        },
        channel: wgpu::AstcChannel::UnormSrgb,
    };
    Ok(texture(xr, size, format, from.data))
}

/// The phone or the mouse, in the scene's own coordinates.
struct Slab {
    model: scene::Loose,
    /// Where it was last drawn, and the monitor.
    at: Option<(Pose, Pose)>,
    positions: wgpu::Buffer,
    colors: wgpu::Buffer,
    light: wgpu::Buffer,
    indices: wgpu::Buffer,
}

fn changing(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("loose"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Slab {
    fn new(device: &wgpu::Device, model: scene::Loose) -> Self {
        let colors = model.colors();
        let colors = vectors(&colors);
        let indices: Vec<u8> = model.indices.iter().flat_map(|i| i.to_ne_bytes()).collect();
        Self {
            at: None,
            positions: changing(device, colors.len() as u64),
            light: changing(device, colors.len() as u64),
            colors: buffer(device, colors, wgpu::BufferUsages::VERTEX),
            indices: buffer(device, &indices, wgpu::BufferUsages::INDEX),
            model,
        }
    }

    /// Whether it or the monitor was somewhere else.
    fn place(&mut self, queue: &wgpu::Queue, pose: Pose, monitor: Pose, mixed: bool) -> bool {
        if self.at == Some((pose, monitor)) {
            return false;
        }
        self.at = Some((pose, monitor));
        self.model.place(&pose, &monitor, mixed);
        queue.write_buffer(&self.positions, 0, vectors(&self.model.positions));
        true
    }

    fn set_light(
        &self,
        queue: &wgpu::Queue,
        patches: &scene::Patches,
        level: f32,
        light: &mut Vec<Vec3>,
    ) {
        self.model.light(patches, level, light);
        queue.write_buffer(&self.light, 0, vectors(light));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_vertex_buffer(0, self.positions.slice(..));
        pass.set_vertex_buffer(1, self.colors.slice(..));
        pass.set_vertex_buffer(2, self.light.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.model.indices.len() as u32, 0, 0..1);
    }
}

/// A `Slab` with textures: the mouse, or a book.
struct Prop {
    slab: Slab,
    model: &'static [u8],
    /// As `Model::surfaces`.
    surface: wgpu::Buffer,
}

impl Prop {
    fn new(device: &wgpu::Device, object: &Object) -> Self {
        let model = scene::Loose::new(object);
        let size = model.surface(Quat::IDENTITY).len() as u64 * 36;
        Self {
            model: scene::model(object).expect("a model with textures"),
            slab: Slab::new(device, model),
            surface: changing(device, size),
        }
    }

    /// As `Slab::place`.
    fn place(&mut self, queue: &wgpu::Queue, pose: Pose, monitor: Pose, mixed: bool) -> bool {
        let turned = self.slab.at.map(|(at, _)| at.rotation) != Some(pose.rotation);
        if !self.slab.place(queue, pose, monitor, mixed) {
            return false;
        }
        if turned {
            let surface = self.slab.model.surface(pose.rotation);
            let surface = floats(surface.into_iter().flatten());
            queue.write_buffer(&self.surface, 0, &surface);
        }
        true
    }

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_vertex_buffer(3, self.surface.slice(..));
        self.slab.draw(pass);
    }
}

/// One of the user's hands.
struct Hand {
    mesh: hands::Mesh,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    seen: bool,
}

/// The corners of the phone's screen, with it at `pose`.
fn hole(pose: &Pose) -> Vec<u8> {
    let corners = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].map(|(x, y)| {
        let at = Vec2::new(x, y) * (scene::PHONE_SCREEN - HOLE_INSET);
        let p = pose.at(at.extend(0.0));
        [p.x, p.y, p.z, at.x, at.y]
    });
    floats(corners.into_iter().flatten())
}

pub(super) struct Renderer {
    model: Model,
    /// Unless `mixed`.
    room: Option<Interior>,
    /// For what is lit, the same seen from both sides, what shines, the desk, and the pictures on the walls.
    room_pipelines: [wgpu::RenderPipeline; 5],
    /// `Baked::desk`.
    desk_shade: wgpu::Texture,
    /// What there is, as in `Room::things`.
    objects: Vec<&'static Object>,
    phone: Slab,
    /// The phone's screen.
    hole: wgpu::Buffer,
    /// Those of `objects` that are neither in the model nor the phone.
    props: Vec<(usize, Prop)>,
    /// What the screen last showed, once the scene is lit by it.
    patches: scene::Patches,
    lit: bool,
    light: Vec<Vec3>,
    /// The hole for the picture, and the panel in front of it.
    glass: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
    textured_pipeline: wgpu::RenderPipeline,
    texture_layout: wgpu::BindGroupLayout,
    /// Those of each file in use.
    textures: Vec<(&'static [u8], wgpu::BindGroup)>,
    hands: [Option<Hand>; 2],
    /// How far away they are, then how they look: only the nearest of a hand shows.
    hand_pipelines: [wgpu::RenderPipeline; 2],
    glass_pipeline: wgpu::RenderPipeline,
    hole_pipeline: wgpu::RenderPipeline,
    panel_pipeline: wgpu::RenderPipeline,
    dirt_light: Vec3,
    /// How strong the room's own light is, 1 being the usual.
    level: f32,
    mixed: bool,
    eyes: [Eye; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
}

fn buffer(device: &wgpu::Device, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("scene"),
        contents,
        usage,
    })
}

fn floats(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_ne_bytes).collect()
}

fn vectors(values: &[Vec3]) -> &[u8] {
    bytemuck::cast_slice(values)
}

/// Those of a file.
fn textures_of<'a>(
    textures: &'a [(&'static [u8], wgpu::BindGroup)],
    file: &[u8],
) -> Option<&'a wgpu::BindGroup> {
    let mut textures = textures.iter();
    Some(&textures.find(|(own, _)| std::ptr::eq(*own, file))?.1)
}

/// With smaller copies, or the specks flicker as the head moves.
fn dirt_texture(xr: &Device) -> Result<wgpu::TextureView> {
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
fn texture(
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

/// What an eye is drawn on before it is resolved.
fn attachment(xr: &Device, format: wgpu::TextureFormat) -> wgpu::TextureView {
    let texture = xr.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("eye"),
        size: wgpu::Extent3d {
            width: xr.eye_size.0,
            height: xr.eye_size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: SAMPLES,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

impl Renderer {
    pub(super) fn new(
        xr: &Device,
        mixed: bool,
        objects: Vec<&'static Object>,
    ) -> Result<Self> {
        let device = &xr.device;
        let quad = |z: f32, margin: f32| {
            let half = scene::SCREEN_SIZE * 0.5 + margin;
            [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, y)| {
                let at = Vec2::new(x, y) * half;
                let p = scene::SCREEN_CENTER + at.extend(z);
                [p.x, p.y, p.z, at.x, at.y]
            })
        };
        let glass = [
            quad(0.0, 0.0),
            quad(scene::GLASS_DEPTH, scene::GLASS_MARGIN),
        ];
        let dirt = dirt_texture(xr)?;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dirt"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..Default::default()
        });
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("room"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..Default::default()
        });

        let desk_shade = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("desk"),
            size: DESK_SHADE,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let desk_view = desk_shade.create_view(&Default::default());

        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("textures"),
            entries: &[texture_entry(0), texture_entry(1)],
        });
        let sampler_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1),
                sampler_entry(2),
                sampler_entry(3),
                texture_entry(4),
            ],
        });
        let eye = || -> Result<Eye> {
            let uniforms = [(); 3].map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("eye"),
                    size: UNIFORMS,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            });
            let bind_groups = uniforms.each_ref().map(|uniforms| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("eye"),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: uniforms.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&dirt),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(&repeat),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(&desk_view),
                        },
                    ],
                })
            });
            Ok(Eye {
                target: Target::new(xr, xr.eye_size)?,
                uniforms,
                bind_groups,
            })
        };

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let textured_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("textured"),
            bind_group_layouts: &[Some(&layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let pipeline =
            |vertex, fragment, buffers: &[Option<wgpu::VertexBufferLayout>], primitive, blend| {
                let layout = if [
                    "textured_fragment",
                    "room_fragment",
                    "desk_fragment",
                    "poster_fragment",
                    "unlit_fragment",
                ]
                .contains(&fragment)
                {
                    &textured_layout
                } else {
                    &pipeline_layout
                };
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(fragment),
                    layout: Some(layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(vertex),
                        buffers,
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(fragment),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: FORMAT,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive,
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(if fragment == "hand_fragment" {
                            wgpu::CompareFunction::GreaterEqual
                        } else {
                            wgpu::CompareFunction::Greater
                        }),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: SAMPLES,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
            };
        const POSITION: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];
        const COLOR: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![1 => Float32x3];
        const LIGHT: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![2 => Float32x3];
        const SURFACE: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![3 => Float32x3, 4 => Float32x2, 5 => Float32x4];
        const SCREEN: [wgpu::VertexAttribute; 2] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2];
        const HAND: [wgpu::VertexAttribute; 2] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        const ROOM: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm16x2];
        const ROOM_LIGHT: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![3 => Unorm16x4, 4 => Unorm16x4, 5 => Unorm16x4, 6 => Unorm16x2];
        let each = |array_stride, attributes| {
            Some(wgpu::VertexBufferLayout {
                array_stride,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes,
            })
        };

        let strip = wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        };

        let culled = wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        };

        let room_pipeline = |fragment, primitive| {
            let buffers = [
                each(room::VERTEX_SIZE as u64, &ROOM[..]),
                each(size_of::<scene::RoomLight>() as u64, &ROOM_LIGHT[..]),
            ];
            pipeline("room_vertex", fragment, &buffers, primitive, None)
        };

        let hand_pipeline = |blend| {
            let buffers = [each(24, &HAND[..])];
            let blend = Some(blend);
            pipeline("hand_vertex", "hand_fragment", &buffers, Default::default(), blend)
        };
        let nothing = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };

        let props = objects.iter().enumerate();
        let props = props.filter(|(_, o)| o.blocks.is_empty() && o.role != Role::Ui);
        let props = props.map(|(i, object)| (i, Prop::new(device, object))).collect();
        let phone = objects.iter().find(|o| o.role == Role::Ui).unwrap();
        let mut renderer = Self {
            model: Model::new(device, mixed, &objects),
            room: None,
            room_pipelines: [
                room_pipeline("room_fragment", culled),
                room_pipeline("room_fragment", Default::default()),
                room_pipeline("unlit_fragment", culled),
                room_pipeline("desk_fragment", culled),
                room_pipeline("poster_fragment", culled),
            ],
            desk_shade,
            phone: Slab::new(device, scene::Loose::new(phone)),
            objects,
            hole: changing(device, 4 * 20),
            props,
            patches: Default::default(),
            lit: false,
            light: Vec::new(),
            glass: buffer(
                device,
                &floats(glass.into_iter().flatten().flatten()),
                wgpu::BufferUsages::VERTEX,
            ),
            pipeline: pipeline(
                "vertex",
                "fragment",
                &[each(12, &POSITION), each(12, &COLOR), each(12, &LIGHT)],
                culled,
                None,
            ),
            textured_pipeline: pipeline(
                "textured_vertex",
                "textured_fragment",
                &[
                    each(12, &POSITION),
                    each(12, &COLOR),
                    each(12, &LIGHT),
                    each(36, &SURFACE),
                ],
                culled,
                None,
            ),
            texture_layout,
            textures: Vec::new(),
            hands: [None, None],
            hand_pipelines: [
                hand_pipeline(wgpu::BlendState {
                    color: nothing,
                    alpha: nothing,
                }),
                hand_pipeline(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ],
            glass_pipeline: pipeline(
                "glass_vertex",
                "glass_fragment",
                &[each(20, &SCREEN)],
                strip,
                None,
            ),
            hole_pipeline: pipeline(
                "glass_vertex",
                "hole_fragment",
                &[each(20, &SCREEN)],
                strip,
                None,
            ),
            panel_pipeline: pipeline(
                "panel_vertex",
                "panel_fragment",
                &[each(20, &SCREEN)],
                strip,
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
            dirt_light: Vec3::ZERO,
            level: 1.0,
            mixed,
            eyes: [eye()?, eye()?],
            color: attachment(xr, FORMAT),
            depth: attachment(xr, DEPTH),
        };
        renderer.load_textures(xr)?;
        renderer.load_room(xr)?;
        Ok(renderer)
    }

    pub(super) fn keys(&self) -> &[scene::Key] {
        &self.model.scene.keys
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) fn set_hand(&mut self, xr: &Device, hand: usize, mesh: hands::Mesh) {
        let mut indices = mesh.indices.clone();
        // Buffers are written in fours.
        indices.resize(indices.len().next_multiple_of(2), 0);
        let indices = bytemuck::cast_slice(&indices);
        self.hands[hand] = Some(Hand {
            vertices: changing(&xr.device, mesh.vertices.len() as u64 * 24),
            indices: buffer(&xr.device, indices, wgpu::BufferUsages::INDEX),
            mesh,
            seen: false,
        });
    }

    /// Show the hands with their joints there, with the scene at `place`.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) fn move_hands(
        &mut self,
        queue: &wgpu::Queue,
        place: &Pose,
        joints: [Option<hands::Joints>; 2],
    ) {
        for (hand, joints) in self.hands.iter_mut().zip(joints) {
            let Some(hand) = hand else { continue };
            hand.seen = joints.is_some();
            if let Some(joints) = joints {
                let bent = hand.mesh.bend(&joints.map(|joint| joint.within(place)));
                queue.write_buffer(&hand.vertices, 0, bytemuck::cast_slice(&bent));
            }
        }
    }

    /// Have the left and the right button of the mouse down, or not.
    pub(super) fn press_mouse(&mut self, pressed: [bool; 2]) {
        for (i, mouse) in &mut self.props {
            let mouse = &mut mouse.slab;
            if self.objects[*i].role == Role::Mouse && mouse.model.pressed != pressed {
                mouse.model.pressed = pressed;
                mouse.at = None;
            }
        }
    }

    /// The light is for where things are.
    #[cfg(test)]
    pub(super) fn is_lit(&self) -> bool {
        self.model.baked.placed.is_near(&self.model.placed)
    }

    #[cfg(test)]
    pub(super) fn depth(&self, key: usize) -> f32 {
        self.model.depths[key]
    }

    /// The key along a ray, with the keyboard where it starts.
    pub(super) fn hit_key(&self, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        self.model.scene.hit_key(from, dir)
    }

    /// Move the keys on by `seconds` towards how far down each is to be.
    pub(super) fn move_keys(
        &mut self,
        queue: &wgpu::Queue,
        seconds: f32,
        goal: impl Fn(usize, &scene::Key) -> f32,
    ) {
        let Model {
            scene,
            depths,
            positions,
            ..
        } = &mut self.model;
        for (i, (key, depth)) in scene.keys.iter().zip(depths).enumerate() {
            let goal = goal(i, key);
            if *depth == goal {
                continue;
            }
            *depth += (goal - *depth) * (1.0 - (-seconds * KEY_SPEED).exp());
            if (goal - *depth).abs() < 1e-5 {
                *depth = goal;
            }
            let down = key.pose.rotation * Vec3::NEG_Y * *depth * key.pose.scale;
            let moved = scene.positions[key.vertices.clone()].iter();
            let moved: Vec<_> = moved.map(|p| *p + down).collect();
            queue.write_buffer(positions, key.vertices.start as u64 * 12, vectors(&moved));
        }
    }

    /// Draw the monitor and the keyboard alone, or the whole room. It is unlit until
    /// `set_light`.
    pub(super) fn set_scene(
        &mut self,
        xr: &Device,
        mixed: bool,
        objects: Vec<&'static Object>,
    ) -> Result<()> {
        self.model = Model::new(&xr.device, mixed, &objects);
        self.objects = objects;
        self.load_textures(xr)?;
        self.load_room(xr)?;
        self.mixed = mixed;
        self.lit = false;
        self.phone.at = None;
        for (_, prop) in &mut self.props {
            prop.slab.at = None;
        }
        Ok(())
    }

    /// Keeps those that are still in use, as they take a while to load.
    fn load_textures(&mut self, xr: &Device) -> Result<()> {
        let surfaces = self.model.scene.surfaces.iter().map(|surface| surface.model);
        let props = self.props.iter().map(|(_, prop)| prop.model);
        let models: Vec<_> = surfaces.chain(props).collect();
        let used = |file: &[u8]| models.iter().any(|model| std::ptr::eq(*model, file));
        self.textures.retain(|(file, _)| used(file));
        for model in models {
            if textures_of(&self.textures, model).is_none() {
                self.textures.push((model, self.textures(xr, model)?));
            }
        }
        Ok(())
    }

    /// Have what `scene::Scene::room` needs, and its light.
    fn load_room(&mut self, xr: &Device) -> Result<()> {
        self.room = match (self.room.take(), &self.model.scene.room) {
            (None, Some(room)) => Some(Interior::new(xr, &self.texture_layout, room)?),
            (loaded, room) => loaded.filter(|_| room.is_some()),
        };
        self.light_room(&xr.queue);
        Ok(())
    }

    fn light_room(&self, queue: &wgpu::Queue) {
        if let Some(room) = &self.room {
            let light = bytemuck::cast_slice(&self.model.baked.room);
            queue.write_buffer(&room.light, 0, light);
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(DESK_SHADE.width),
                rows_per_image: None,
            };
            let desk = &self.model.baked.desk;
            queue.write_texture(self.desk_shade.as_image_copy(), desk, layout, DESK_SHADE);
        }
    }

    fn textures(&self, xr: &Device, model: &[u8]) -> Result<wgpu::BindGroup> {
        let started = Instant::now();
        let textures = glb::textures(model)?;
        let view = |size, format, data: &[u8]| texture(xr, (size, size), format, data);
        let views = [
            view(
                textures.color_size,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                &textures.color,
            ),
            view(
                textures.normal_size,
                wgpu::TextureFormat::Rgba8Unorm,
                &textures.normal,
            ),
        ];
        let entry = |binding| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(&views[binding as usize]),
        };
        let group = xr.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("textures"),
            layout: &self.texture_layout,
            entries: &[entry(0), entry(1)],
        });
        info!("loaded textures in {:?}", started.elapsed());
        Ok(group)
    }

    /// Light the room by what the screen shows, and its own light, at `level`
    /// times the usual. In the drawn one that is 0 with the lamp off, else 1.
    pub(super) fn set_light(&mut self, queue: &wgpu::Queue, patches: &scene::Patches, level: f32) {
        if self.lit && level == self.level && *patches == self.patches {
            return;
        }
        self.lit = true;
        self.level = level;
        self.patches = *patches;
        self.light_scene(queue);
        self.dirt_light = scene::dirt_light(patches, self.mixed, self.level);
        let props = self.props.iter().map(|(_, prop)| &prop.slab);
        for slab in props.chain([&self.phone]) {
            slab.set_light(queue, patches, self.level, &mut self.light);
        }
    }

    fn light_scene(&mut self, queue: &wgpu::Queue) {
        let Model { baked, scene, .. } = &self.model;
        let first = scene.surfaces[0].first;
        baked.light(first, &self.patches, self.level, &mut self.light);
        queue.write_buffer(&self.model.light, first as u64 * 12, vectors(&self.light));
    }

    /// Draw what `views` see of the scene at `place` and of its things at `poses`, with or without
    /// a picture on the screen, or with the screen `off`.
    pub(super) fn draw(
        &mut self,
        xr: &Device,
        views: &[View],
        place: &Pose,
        poses: &[Pose],
        picture: bool,
        off: bool,
    ) -> Result<()> {
        let queue = &xr.queue;
        let of = |role| {
            let i = self.objects.iter().position(|object| object.role == role);
            i.map_or(*place, |i| poses[i])
        };
        let [phone, keyboard, monitor] = [Role::Ui, Role::Keys, Role::Screen].map(of);
        let phone = phone.within(place);
        let placed = Placed {
            monitor: monitor.within(place),
            keyboard: keyboard.within(place),
        };
        if self.model.place(placed) {
            self.light_room(queue);
            self.light_scene(queue);
        }
        if self.phone.place(queue, phone, placed.monitor, self.mixed) {
            queue.write_buffer(&self.hole, 0, &hole(&phone));
            self.phone
                .set_light(queue, &self.patches, self.level, &mut self.light);
        }
        for (i, prop) in &mut self.props {
            let pose = poses[*i].within(place);
            if prop.place(queue, pose, placed.monitor, self.mixed) {
                prop.slab
                    .set_light(queue, &self.patches, self.level, &mut self.light);
            }
        }
        let matrix = |pose: &Pose| {
            Mat4::from_scale_rotation_translation(
                Vec3::splat(pose.scale),
                pose.rotation,
                pose.position,
            )
        };
        let places = [place, &keyboard, &monitor].map(matrix);
        let lamp = (self.level > 0.0) as usize;
        let background = if self.mixed {
            wgpu::Color::TRANSPARENT
        } else {
            wgpu::Color::BLACK
        };
        let patches = self.patches.map(|p| (p * scene::SCREEN_GAIN).extend(0.0));
        let table = room::SHAPES.table();
        let desk = [table.min.with_y(table.max.y), table.max - table.min].map(|v| v.extend(0.0));
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let matrix = scene::view_projection(view.position, view.rotation, view.tan, NEAR);
            let size = scene::SCREEN_SIZE;
            let screen = [size.x, size.y, picture as u32 as f32, off as u32 as f32];
            let dirt_light = self.dirt_light.extend(self.level).to_array();
            for (buffer, place) in eye.uniforms.iter().zip(places) {
                let at = place.inverse().transform_point3(view.position);
                let eye_at = at.extend(self.mixed as u32 as f32).to_array();
                let matrix = (matrix * place).to_cols_array();
                let uniforms = floats(
                    matrix
                        .into_iter()
                        .chain(screen)
                        .chain(eye_at)
                        .chain(dirt_light)
                        .chain(patches.iter().chain(&desk).flat_map(|p| p.to_array())),
                );
                xr.queue.write_buffer(buffer, 0, &uniforms);
            }

            let mut encoder = xr.device.create_command_encoder(&Default::default());
            eye.target.draw(|target| {
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("scene"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &self.color,
                            depth_slice: None,
                            resolve_target: Some(target),
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(background),
                                store: wgpu::StoreOp::Discard,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &self.depth,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(0.0),
                                store: wgpu::StoreOp::Discard,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pass.set_bind_group(0, &eye.bind_groups[0], &[]);
                    let model = &self.model;
                    pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint32);
                    let surfaces = &model.scene.surfaces;
                    let count = model.scene.indices.len() as u32;
                    pass.set_pipeline(&self.textured_pipeline);
                    for (surface, vertices) in surfaces.iter().zip(&model.surfaces) {
                        // The last is the keyboard.
                        let own = if surface.indices.end == count { 1 } else { 2 };
                        pass.set_bind_group(0, &eye.bind_groups[own], &[]);
                        let first = surface.first as u64 * 12;
                        pass.set_bind_group(1, textures_of(&self.textures, surface.model), &[]);
                        pass.set_vertex_buffer(0, model.positions.slice(first..));
                        pass.set_vertex_buffer(1, model.colors.slice(first..));
                        pass.set_vertex_buffer(2, model.light.slice(first..));
                        pass.set_vertex_buffer(3, vertices.slice(..));
                        let base = -(surface.first as i32);
                        pass.draw_indexed(surface.indices.clone(), base, 0..1);
                    }
                    pass.set_bind_group(0, &eye.bind_groups[0], &[]);
                    for (i, prop) in &self.props {
                        if self.objects[*i].mixed || !self.mixed {
                            pass.set_bind_group(1, textures_of(&self.textures, prop.model), &[]);
                            prop.draw(&mut pass);
                        }
                    }
                    pass.set_pipeline(&self.pipeline);
                    self.phone.draw(&mut pass);
                    if let (Some(room), Some(shape)) = (&self.room, &model.scene.room) {
                        pass.set_vertex_buffer(0, room.vertices.slice(..));
                        pass.set_vertex_buffer(1, room.light.slice(..));
                        pass.set_index_buffer(room.indices.slice(..), wgpu::IndexFormat::Uint16);
                        for (surface, textures) in shape.surfaces().iter().zip(&room.textures) {
                            let kind = match surface {
                                // Off, it is a thing like others.
                                surface if surface.texture == "bulb" && lamp == 0 => 0,
                                room::Surface { lit: false, .. } => 2,
                                surface if surface.texture == "Desk" => 3,
                                room::Surface { both_sides, .. } => *both_sides as usize,
                            };
                            pass.set_pipeline(&self.room_pipelines[kind]);
                            pass.set_bind_group(1, &textures[lamp], &[]);
                            for indices in room.rest(surface.indices.map(|i| i as u32)) {
                                pass.draw_indexed(indices, 0, 0..1);
                            }
                        }
                        pass.set_pipeline(&self.room_pipelines[4]);
                        for (sheet, textures) in &room.posters {
                            pass.set_bind_group(1, &textures[lamp], &[]);
                            pass.draw_indexed(sheet.clone(), 0, 0..1);
                        }
                    }
                    pass.set_pipeline(&self.hole_pipeline);
                    pass.set_vertex_buffer(0, self.hole.slice(..));
                    pass.draw(0..4, 0..1);
                    pass.set_bind_group(0, &eye.bind_groups[2], &[]);
                    pass.set_pipeline(&self.glass_pipeline);
                    pass.set_vertex_buffer(0, self.glass.slice(..));
                    pass.draw(0..4, 0..1);
                    pass.set_pipeline(&self.panel_pipeline);
                    pass.draw(4..8, 0..1);
                    pass.set_bind_group(0, &eye.bind_groups[0], &[]);
                    for pipeline in &self.hand_pipelines {
                        pass.set_pipeline(pipeline);
                        for hand in self.hands.iter().flatten().filter(|hand| hand.seen) {
                            pass.set_vertex_buffer(0, hand.vertices.slice(..));
                            pass.set_index_buffer(
                                hand.indices.slice(..),
                                wgpu::IndexFormat::Uint16,
                            );
                            pass.draw_indexed(0..hand.mesh.indices.len() as u32, 0, 0..1);
                        }
                    }
                }
                xr.queue.submit([encoder.finish()]);
            })?;
        }
        Ok(())
    }

    /// What each eye was last drawn on.
    pub(super) fn targets(&self) -> impl Iterator<Item = &Target> {
        self.eyes.iter().map(|eye| &eye.target)
    }

    /// Follow `eye_size`.
    #[cfg(not(target_os = "android"))]
    pub(super) fn resize(&mut self, xr: &Device) -> Result<()> {
        for eye in &mut self.eyes {
            eye.target = Target::new(xr, xr.eye_size)?;
        }
        self.color = attachment(xr, FORMAT);
        self.depth = attachment(xr, DEPTH);
        Ok(())
    }
}
