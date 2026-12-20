//! Draws the room around the screen, once for each eye.

use wgpu::util::DeviceExt;

use glam::Mat4;

use super::scene::{self, Scene};
use super::*;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const NEAR: f32 = 0.05;

struct Eye {
    target: Target,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

pub(super) struct Renderer {
    scene: Scene,
    light: Vec<Vec3>,
    light_buffer: wgpu::Buffer,
    positions: wgpu::Buffer,
    colors: wgpu::Buffer,
    indices: wgpu::Buffer,
    glass: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
    glass_pipeline: wgpu::RenderPipeline,
    eyes: [Eye; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    background: wgpu::Color,
}

fn floats(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_ne_bytes).collect()
}

fn vectors(values: &[Vec3]) -> Vec<u8> {
    floats(values.iter().flat_map(|v| v.to_array()))
}

impl Renderer {
    pub(super) fn new(xr: &Device, mixed: bool) -> Result<Self> {
        let device = &xr.device;
        let started = Instant::now();
        let scene = Scene::new(mixed);
        info!(
            "baked {} vertices in {:?}",
            scene.positions.len(),
            started.elapsed()
        );

        let buffer = |contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("scene"),
                contents,
                usage,
            })
        };
        let vertex = wgpu::BufferUsages::VERTEX;
        let indices: Vec<u8> = scene.indices.iter().flat_map(|i| i.to_ne_bytes()).collect();
        let half = scene::SCREEN_SIZE * 0.5;
        let glass = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, y)| {
            let at = Vec2::new(x, y) * half;
            let p = scene::SCREEN_CENTER + at.extend(0.0);
            [p.x, p.y, p.z, at.x, at.y]
        });

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let eye = || -> Result<Eye> {
            let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("eye"),
                size: 80,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("eye"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                }],
            });
            Ok(Eye {
                target: Target::new(xr, xr.eye_size)?,
                uniforms,
                bind_group,
            })
        };
        let attachment = |format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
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
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default())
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
        let pipeline =
            |vertex, fragment, buffers: &[Option<wgpu::VertexBufferLayout>], primitive| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(fragment),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(vertex),
                        buffers,
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(fragment),
                        targets: &[Some(FORMAT.into())],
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
        const SCREEN: [wgpu::VertexAttribute; 2] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2];
        let each = |array_stride, attributes| {
            Some(wgpu::VertexBufferLayout {
                array_stride,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes,
            })
        };

        Ok(Self {
            light: Vec::new(),
            light_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("light"),
                size: scene.positions.len() as u64 * 12,
                usage: vertex | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            positions: buffer(&vectors(&scene.positions), vertex),
            colors: buffer(&vectors(&scene.colors), vertex),
            indices: buffer(&indices, wgpu::BufferUsages::INDEX),
            glass: buffer(&floats(glass.into_iter().flatten()), vertex),
            pipeline: pipeline(
                "vertex",
                "fragment",
                &[each(12, &POSITION), each(12, &COLOR), each(12, &LIGHT)],
                wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
            ),
            glass_pipeline: pipeline(
                "glass_vertex",
                "glass_fragment",
                &[each(20, &SCREEN)],
                wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
            ),
            eyes: [eye()?, eye()?],
            color: attachment(FORMAT),
            depth: attachment(DEPTH),
            background: if mixed {
                wgpu::Color::TRANSPARENT
            } else {
                wgpu::Color::BLACK
            },
            scene,
        })
    }

    /// Light the room by what the screen shows.
    pub(super) fn set_light(&mut self, queue: &wgpu::Queue, patches: &scene::Patches) {
        self.scene.light(patches, &mut self.light);
        queue.write_buffer(&self.light_buffer, 0, &vectors(&self.light));
    }

    /// Draw what `views` see of the scene at `place`, with or without a
    /// picture on the screen.
    pub(super) fn draw(
        &mut self,
        xr: &Device,
        views: &[xr::View],
        place: &Pose,
        picture: bool,
    ) -> Result<()> {
        let place = Mat4::from_rotation_translation(place.rotation, place.position);
        for (eye, view) in self.eyes.iter_mut().zip(views) {
            let (p, q, fov) = (view.pose.position, view.pose.orientation, view.fov);
            let matrix = scene::view_projection(
                Vec3::new(p.x, p.y, p.z),
                Quat::from_xyzw(q.x, q.y, q.z, q.w),
                [
                    fov.angle_left,
                    fov.angle_right,
                    fov.angle_up,
                    fov.angle_down,
                ]
                .map(f32::tan),
                NEAR,
            ) * place;
            let size = scene::SCREEN_SIZE;
            let screen = [size.x, size.y, picture as u32 as f32, 0.0];
            let uniforms = floats(matrix.to_cols_array().into_iter().chain(screen));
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
                                load: wgpu::LoadOp::Clear(self.background),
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
                    pass.set_vertex_buffer(0, self.positions.slice(..));
                    pass.set_vertex_buffer(1, self.colors.slice(..));
                    pass.set_vertex_buffer(2, self.light_buffer.slice(..));
                    pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.scene.indices.len() as u32, 0, 0..1);
                    pass.set_pipeline(&self.glass_pipeline);
                    pass.set_vertex_buffer(0, self.glass.slice(..));
                    pass.draw(0..4, 0..1);
                }
                xr.queue.submit([encoder.finish()]);
            })?;
        }
        Ok(())
    }

    /// The layer's halves, for the `views` last drawn.
    pub(super) fn projections(
        &self,
        views: &[xr::View],
    ) -> Vec<xr::CompositionLayerProjectionView<'_, xr::Vulkan>> {
        let eyes = self.eyes.iter().zip(views);
        eyes.map(|(eye, view)| {
            xr::CompositionLayerProjectionView::new()
                .pose(view.pose)
                .fov(view.fov)
                .sub_image(sub_image(&eye.target, full(&eye.target)))
        })
        .collect()
    }
}
