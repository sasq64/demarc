//! Draws the room around the screen, once for each eye.

use wgpu::util::DeviceExt;

use glam::Mat4;

use super::scene::{self, Scene};
use super::*;
use crate::player::glb;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
pub(super) const NEAR: f32 = 0.05;
/// How much smaller the phone's hole is than the UI, or what is behind shows
/// between them.
const HOLE_INSET: f32 = 0.001;
/// The C64's keys are seen at a slant.
const ANISOTROPY: u16 = 4;
/// The larger, the faster a key of the C64 gets where it goes.
const KEY_SPEED: f32 = 45.0;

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
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

/// The scene, and what of it is on the GPU.
struct Model {
    scene: Scene,
    light: wgpu::Buffer,
    positions: wgpu::Buffer,
    /// How far down each of the C64's keys is.
    depths: Vec<f32>,
    colors: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// What each of `Scene::surfaces` has.
    surfaces: Vec<wgpu::Buffer>,
}

impl Model {
    fn new(device: &wgpu::Device, mixed: bool, monitor: Monitor) -> Self {
        let started = Instant::now();
        let scene = Scene::new(mixed, monitor);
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
                &vectors(&scene.positions),
                vertex | wgpu::BufferUsages::COPY_DST,
            ),
            depths: vec![0.0; scene.keys.len()],
            colors: buffer(device, &vectors(&scene.colors), vertex),
            indices: buffer(device, &indices, wgpu::BufferUsages::INDEX),
            surfaces: scene
                .surfaces
                .iter()
                .map(|surface| {
                    let values = surface.vertices.iter().flatten().copied();
                    buffer(device, &floats(values), vertex)
                })
                .collect(),
            scene,
        }
    }
}

/// The phone, in the scene's own coordinates.
struct Slab {
    phone: scene::Phone,
    /// Where it was last drawn.
    at: Option<Pose>,
    positions: wgpu::Buffer,
    colors: wgpu::Buffer,
    light: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Its screen.
    hole: wgpu::Buffer,
}

impl Slab {
    fn new(device: &wgpu::Device) -> Self {
        let phone = scene::Phone::new();
        let vertex = wgpu::BufferUsages::VERTEX;
        let colors = vectors(&phone.colors());
        let indices: Vec<u8> = phone.indices.iter().flat_map(|i| i.to_ne_bytes()).collect();
        let changing = |size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("phone"),
                size,
                usage: vertex | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            at: None,
            positions: changing(colors.len() as u64),
            light: changing(colors.len() as u64),
            hole: changing(4 * 20),
            colors: buffer(device, &colors, vertex),
            indices: buffer(device, &indices, wgpu::BufferUsages::INDEX),
            phone,
        }
    }

    /// Whether it was not at `pose` yet.
    fn place(&mut self, queue: &wgpu::Queue, pose: Pose, mixed: bool) -> bool {
        if self.at == Some(pose) {
            return false;
        }
        self.at = Some(pose);
        self.phone.place(&pose, mixed);
        queue.write_buffer(&self.positions, 0, &vectors(&self.phone.positions));
        let hole = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].map(|(x, y)| {
            let at = Vec2::new(x, y) * (scene::PHONE_SCREEN - HOLE_INSET);
            let p = pose.at(at.extend(0.0));
            [p.x, p.y, p.z, at.x, at.y]
        });
        queue.write_buffer(&self.hole, 0, &floats(hole.into_iter().flatten()));
        true
    }
}

pub(super) struct Renderer {
    model: Model,
    slab: Slab,
    /// What the screen last showed.
    patches: scene::Patches,
    light: Vec<Vec3>,
    /// The hole for the picture, and the panel in front of it.
    glass: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
    textured_pipeline: wgpu::RenderPipeline,
    texture_layout: wgpu::BindGroupLayout,
    /// Those of each of the model's surfaces.
    textures: Vec<(&'static [u8], wgpu::BindGroup)>,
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

fn vectors(values: &[Vec3]) -> Vec<u8> {
    floats(values.iter().flat_map(|v| v.to_array()))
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
    pub(super) fn new(xr: &Device, mixed: bool, monitor: Monitor) -> Result<Self> {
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let eye = || -> Result<Eye> {
            let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("eye"),
                size: 112,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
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
                ],
            });
            Ok(Eye {
                target: Target::new(xr, xr.eye_size)?,
                uniforms,
                bind_group,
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
                let layout = if fragment == "textured_fragment" {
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
                        depth_compare: Some(wgpu::CompareFunction::Greater),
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

        let mut renderer = Self {
            model: Model::new(device, mixed, monitor),
            slab: Slab::new(device),
            patches: Default::default(),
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
        Ok(renderer)
    }

    pub(super) fn keys(&self) -> &[scene::Key] {
        &self.model.scene.keys
    }

    #[cfg(test)]
    pub(super) fn depth(&self, key: usize) -> f32 {
        self.model.depths[key]
    }

    pub(super) fn hit_key(&self, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        self.model.scene.hit_key(from, dir)
    }

    /// Move the C64's keys on by `seconds` towards how far down each is to be.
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
            queue.write_buffer(positions, key.vertices.start as u64 * 12, &vectors(&moved));
        }
    }

    /// Draw the monitor and the C64 alone, or the whole room. It is unlit until
    /// `set_light`.
    pub(super) fn set_scene(&mut self, xr: &Device, mixed: bool, monitor: Monitor) -> Result<()> {
        self.model = Model::new(&xr.device, mixed, monitor);
        self.load_textures(xr)?;
        self.mixed = mixed;
        self.slab.at = None;
        Ok(())
    }

    /// Keeps those that are still in use, as they take a while to load.
    fn load_textures(&mut self, xr: &Device) -> Result<()> {
        let mut old = std::mem::take(&mut self.textures);
        for surface in &self.model.scene.surfaces {
            let model = surface.model;
            let textures = match old.iter().position(|t| std::ptr::eq(t.0, model)) {
                Some(i) => old.swap_remove(i),
                None => (model, self.textures(xr, model)?),
            };
            self.textures.push(textures);
        }
        Ok(())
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
    /// times the usual in a real one.
    pub(super) fn set_light(&mut self, queue: &wgpu::Queue, patches: &scene::Patches, level: f32) {
        self.level = if self.mixed { level } else { 1.0 };
        self.model.scene.light(patches, self.level, &mut self.light);
        self.dirt_light = scene::dirt_light(patches, self.mixed, self.level);
        queue.write_buffer(&self.model.light, 0, &vectors(&self.light));
        self.patches = *patches;
        self.light_phone(queue);
    }

    fn light_phone(&mut self, queue: &wgpu::Queue) {
        let slab = &self.slab;
        slab.phone.light(&self.patches, self.level, &mut self.light);
        queue.write_buffer(&slab.light, 0, &vectors(&self.light));
    }

    /// Draw what `views` see of the scene at `place` and the phone at
    /// `phone`, with or without a picture on the screen, or with the screen `off`.
    pub(super) fn draw(
        &mut self,
        xr: &Device,
        views: &[View],
        place: &Pose,
        phone: &Pose,
        picture: bool,
        off: bool,
    ) -> Result<()> {
        if self.slab.place(&xr.queue, phone.within(place), self.mixed) {
            self.light_phone(&xr.queue);
        }
        let place = Mat4::from_scale_rotation_translation(
            Vec3::splat(place.scale),
            place.rotation,
            place.position,
        );
        let inverse = place.inverse();
        let background = if self.mixed {
            wgpu::Color::TRANSPARENT
        } else {
            wgpu::Color::BLACK
        };
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let matrix =
                scene::view_projection(view.position, view.rotation, view.tan, NEAR) * place;
            let size = scene::SCREEN_SIZE;
            let screen = [size.x, size.y, picture as u32 as f32, off as u32 as f32];
            let at = inverse.transform_point3(view.position);
            let eye_at = at.extend(self.mixed as u32 as f32).to_array();
            let dirt_light = self.dirt_light.extend(self.level).to_array();
            let matrix = matrix.to_cols_array();
            let uniforms = floats(
                matrix
                    .into_iter()
                    .chain(screen)
                    .chain(eye_at)
                    .chain(dirt_light),
            );
            xr.queue.write_buffer(&eye.uniforms, 0, &uniforms);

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
                    pass.set_bind_group(0, &eye.bind_group, &[]);
                    pass.set_pipeline(&self.pipeline);
                    let model = &self.model;
                    pass.set_vertex_buffer(0, model.positions.slice(..));
                    pass.set_vertex_buffer(1, model.colors.slice(..));
                    pass.set_vertex_buffer(2, model.light.slice(..));
                    pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint32);
                    let surfaces = &model.scene.surfaces;
                    let count = model.scene.indices.len() as u32;
                    let plain = surfaces.first().map_or(count, |s| s.indices.start);
                    pass.draw_indexed(0..plain, 0, 0..1);
                    pass.set_pipeline(&self.textured_pipeline);
                    let textures = self.textures.iter().zip(&model.surfaces);
                    for (surface, ((_, textures), vertices)) in surfaces.iter().zip(textures) {
                        let first = surface.first as u64 * 12;
                        pass.set_bind_group(1, textures, &[]);
                        pass.set_vertex_buffer(0, model.positions.slice(first..));
                        pass.set_vertex_buffer(1, model.colors.slice(first..));
                        pass.set_vertex_buffer(2, model.light.slice(first..));
                        pass.set_vertex_buffer(3, vertices.slice(..));
                        let base = -(surface.first as i32);
                        pass.draw_indexed(surface.indices.clone(), base, 0..1);
                    }
                    let slab = &self.slab;
                    pass.set_pipeline(&self.pipeline);
                    pass.set_vertex_buffer(0, slab.positions.slice(..));
                    pass.set_vertex_buffer(1, slab.colors.slice(..));
                    pass.set_vertex_buffer(2, slab.light.slice(..));
                    pass.set_index_buffer(slab.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..slab.phone.indices.len() as u32, 0, 0..1);
                    pass.set_pipeline(&self.hole_pipeline);
                    pass.set_vertex_buffer(0, slab.hole.slice(..));
                    pass.draw(0..4, 0..1);
                    pass.set_pipeline(&self.glass_pipeline);
                    pass.set_vertex_buffer(0, self.glass.slice(..));
                    pass.draw(0..4, 0..1);
                    pass.set_pipeline(&self.panel_pipeline);
                    pass.draw(4..8, 0..1);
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
