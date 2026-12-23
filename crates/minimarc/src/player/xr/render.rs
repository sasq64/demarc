//! Draws the room around the screen, once for each eye.

use std::thread::JoinHandle;

use wgpu::util::DeviceExt;

use glam::Mat4;

use super::scene::{self, Baked, Scene};
use super::*;
use crate::player::glb;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
pub(super) const NEAR: f32 = 0.02;
/// How much smaller the phone's hole is than the UI, or what is behind shows
/// between them.
const HOLE_INSET: f32 = 0.001;
/// The keyboard's keys are seen at a slant.
const ANISOTROPY: u16 = 4;
/// The larger, the faster a key gets where it goes.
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
    /// For the room, and for the keyboard.
    uniforms: [wgpu::Buffer; 2],
    bind_groups: [wgpu::BindGroup; 2],
}

/// The scene, and what of it is on the GPU.
struct Model {
    scene: Arc<Scene>,
    baked: Baked,
    /// Its light with the keyboard somewhere else.
    baking: Option<JoinHandle<Baked>>,
    /// Where the keyboard was last drawn, from where it starts.
    keyboard: Pose,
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
    fn new(device: &wgpu::Device, mixed: bool, monitor: Monitor, keyboard: Keyboard) -> Self {
        let started = Instant::now();
        let scene = Scene::new(mixed, monitor, keyboard);
        let baked = scene.bake(Pose::IDENTITY, scene::cores());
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
            keyboard: Pose::IDENTITY,
        }
    }

    /// Have the keyboard at `keyboard`, and once it lies still the light for
    /// that. Whether there is new light.
    fn place_keyboard(&mut self, keyboard: Pose) -> bool {
        let baked = self.baking.take_if(|baking| baking.is_finished());
        let lit = baked.is_some();
        if let Some(baked) = baked {
            self.baked = baked.join().expect("baking failed");
        }
        let still = self.keyboard == keyboard;
        self.keyboard = keyboard;
        if still && self.baking.is_none() && !self.baked.keyboard.is_near(&keyboard) {
            let scene = self.scene.clone();
            // The rest are for the emulator and the display.
            let threads = (scene::cores() / 2).max(1);
            self.baking = Some(std::thread::spawn(move || scene.bake(keyboard, threads)));
        }
        lit
    }
}

/// The phone or the mouse, in the scene's own coordinates.
struct Slab {
    model: scene::Loose,
    /// Where it was last drawn.
    at: Option<Pose>,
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

    /// Whether it was not at `pose` yet.
    fn place(&mut self, queue: &wgpu::Queue, pose: Pose, mixed: bool) -> bool {
        if self.at == Some(pose) {
            return false;
        }
        self.at = Some(pose);
        self.model.place(&pose, mixed);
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
    phone: Slab,
    /// The phone's screen.
    hole: wgpu::Buffer,
    mouse: Slab,
    /// As `Model::surfaces`, for the mouse.
    mouse_surface: wgpu::Buffer,
    mouse_textures: Option<wgpu::BindGroup>,
    /// What the screen last showed, once the scene is lit by it.
    patches: scene::Patches,
    lit: bool,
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

fn vectors(values: &[Vec3]) -> &[u8] {
    bytemuck::cast_slice(values)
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
        monitor: Monitor,
        keyboard: Keyboard,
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
            let uniforms = [(); 2].map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("eye"),
                    size: 112,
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

        let mouse = scene::Loose::mouse();
        let mouse_surface = mouse.surface(Quat::IDENTITY);
        let mut renderer = Self {
            model: Model::new(device, mixed, monitor, keyboard),
            phone: Slab::new(device, scene::Loose::phone()),
            hole: changing(device, 4 * 20),
            mouse: Slab::new(device, mouse),
            mouse_surface: changing(device, mouse_surface.len() as u64 * 36),
            mouse_textures: None,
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
        renderer.mouse_textures = Some(renderer.textures(xr, scene::MOUSE)?);
        Ok(renderer)
    }

    pub(super) fn keys(&self) -> &[scene::Key] {
        &self.model.scene.keys
    }

    /// Have the left and the right button of the mouse down, or not.
    pub(super) fn press_mouse(&mut self, pressed: [bool; 2]) {
        if self.mouse.model.pressed != pressed {
            self.mouse.model.pressed = pressed;
            self.mouse.at = None;
        }
    }

    /// The light is for where the keyboard is.
    #[cfg(test)]
    pub(super) fn is_lit(&self) -> bool {
        self.model.baked.keyboard.is_near(&self.model.keyboard)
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
        monitor: Monitor,
        keyboard: Keyboard,
    ) -> Result<()> {
        self.model = Model::new(&xr.device, mixed, monitor, keyboard);
        self.load_textures(xr)?;
        self.mixed = mixed;
        self.lit = false;
        self.phone.at = None;
        self.mouse.at = None;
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
        let level = if self.mixed { level } else { 1.0 };
        if self.lit && level == self.level && *patches == self.patches {
            return;
        }
        self.lit = true;
        self.level = level;
        self.patches = *patches;
        self.light_scene(queue);
        self.dirt_light = scene::dirt_light(patches, self.mixed, self.level);
        for slab in [&self.phone, &self.mouse] {
            slab.set_light(queue, patches, self.level, &mut self.light);
        }
    }

    fn light_scene(&mut self, queue: &wgpu::Queue) {
        let baked = &self.model.baked;
        baked.light(&self.patches, self.level, &mut self.light);
        queue.write_buffer(&self.model.light, 0, vectors(&self.light));
    }

    /// Draw what `views` see of the scene at `place`, the phone, the
    /// mouse and the keyboard, with or without a picture on the screen, or with the screen `off`.
    pub(super) fn draw(
        &mut self,
        xr: &Device,
        views: &[View],
        place: &Pose,
        [phone, mouse, keyboard]: [Pose; 3],
        picture: bool,
        off: bool,
    ) -> Result<()> {
        let queue = &xr.queue;
        let (phone, mouse) = (phone.within(place), mouse.within(place));
        if self.model.place_keyboard(keyboard.within(place)) {
            self.light_scene(queue);
        }
        if self.phone.place(queue, phone, self.mixed) {
            queue.write_buffer(&self.hole, 0, &hole(&phone));
            self.phone
                .set_light(queue, &self.patches, self.level, &mut self.light);
        }
        let turned = self.mouse.at.map(|at| at.rotation) != Some(mouse.rotation);
        if self.mouse.place(queue, mouse, self.mixed) {
            if turned {
                let surface = self.mouse.model.surface(mouse.rotation);
                let surface = floats(surface.into_iter().flatten());
                queue.write_buffer(&self.mouse_surface, 0, &surface);
            }
            self.mouse
                .set_light(queue, &self.patches, self.level, &mut self.light);
        }
        let matrix = |pose: &Pose| {
            Mat4::from_scale_rotation_translation(
                Vec3::splat(pose.scale),
                pose.rotation,
                pose.position,
            )
        };
        let (place, keyboard) = (matrix(place), matrix(&keyboard));
        let inverse = place.inverse();
        let background = if self.mixed {
            wgpu::Color::TRANSPARENT
        } else {
            wgpu::Color::BLACK
        };
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let matrix = scene::view_projection(view.position, view.rotation, view.tan, NEAR);
            let size = scene::SCREEN_SIZE;
            let screen = [size.x, size.y, picture as u32 as f32, off as u32 as f32];
            let at = inverse.transform_point3(view.position);
            let eye_at = at.extend(self.mixed as u32 as f32).to_array();
            let dirt_light = self.dirt_light.extend(self.level).to_array();
            for (buffer, place) in eye.uniforms.iter().zip([place, keyboard]) {
                let matrix = (matrix * place).to_cols_array();
                let uniforms = floats(
                    matrix
                        .into_iter()
                        .chain(screen)
                        .chain(eye_at)
                        .chain(dirt_light),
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
                        // The last is the keyboard.
                        if surface.indices.end == count {
                            pass.set_bind_group(0, &eye.bind_groups[1], &[]);
                        }
                        let first = surface.first as u64 * 12;
                        pass.set_bind_group(1, textures, &[]);
                        pass.set_vertex_buffer(0, model.positions.slice(first..));
                        pass.set_vertex_buffer(1, model.colors.slice(first..));
                        pass.set_vertex_buffer(2, model.light.slice(first..));
                        pass.set_vertex_buffer(3, vertices.slice(..));
                        let base = -(surface.first as i32);
                        pass.draw_indexed(surface.indices.clone(), base, 0..1);
                    }
                    pass.set_bind_group(0, &eye.bind_groups[0], &[]);
                    pass.set_bind_group(1, &self.mouse_textures, &[]);
                    pass.set_vertex_buffer(3, self.mouse_surface.slice(..));
                    self.mouse.draw(&mut pass);
                    pass.set_pipeline(&self.pipeline);
                    self.phone.draw(&mut pass);
                    pass.set_pipeline(&self.hole_pipeline);
                    pass.set_vertex_buffer(0, self.hole.slice(..));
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
