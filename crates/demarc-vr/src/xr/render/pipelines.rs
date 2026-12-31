//! The pipelines, and how good the picture is.

use super::*;

pub(super) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The keyboard's keys are seen at a slant.
pub(super) const ANISOTROPY: u16 = 4;
/// For what a thing is made of, `plain` being what has no textures.
pub(super) struct ObjectPipelines {
    pub(super) plastic: wgpu::RenderPipeline,
    pub(super) metal: wgpu::RenderPipeline,
    pub(super) paper: wgpu::RenderPipeline,
    /// Paper without highlights.
    pub(super) page: wgpu::RenderPipeline,
    pub(super) plain: wgpu::RenderPipeline,
}

/// What of the settings has to be made anew.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Quality {
    pub(super) shader: Shader,
    pub(super) samples: u32,
    pub(super) resolution: i32,
}

impl Quality {
    pub(super) fn wanted(xr: &Device) -> Self {
        let settings = crate::settings::get();
        let any = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        let has_two = xr.device.features().contains(any);
        Self {
            shader: settings.shader,
            samples: if settings.msaa == 2 && !has_two { 4 } else { settings.msaa as u32 },
            resolution: settings.resolution,
        }
    }
}

pub(super) struct Pipelines {
    /// For what is lit, the same seen from both sides, what shines, the desk, and the pictures on the walls.
    pub(super) room: [wgpu::RenderPipeline; 6],
    pub(super) note: wgpu::RenderPipeline,
    pub(super) object: ObjectPipelines,
    pub(super) ghost: ObjectPipelines,
    pub(super) void: ObjectPipelines,
    pub(super) stand: wgpu::RenderPipeline,
    /// How far away they are, then how they look: only the nearest of a hand shows.
    pub(super) hand: [wgpu::RenderPipeline; 2],
    pub(super) glass: wgpu::RenderPipeline,
    /// For the lid of a disk box.
    pub(super) smoke: wgpu::RenderPipeline,
    pub(super) hole: wgpu::RenderPipeline,
    pub(super) panel: wgpu::RenderPipeline,
}

/// Whether things are drawn with `cheap_fragment`. `property` or the environment go before the settings.
fn is_cheap(xr: &Device, shader: Shader) -> bool {
    #[cfg(target_os = "android")]
    let asked = device::property("cheap");
    #[cfg(not(target_os = "android"))]
    let asked = std::env::var("MINIMARC_CHEAP").ok().and_then(|on| on.parse::<f32>().ok());
    match (asked, shader) {
        (Some(on), _) => on != 0.0,
        // The Quest 2's.
        (_, Shader::Auto) => xr.device.adapter_info().name.contains("Adreno (TM) 650"),
        (_, shader) => shader == Shader::Cheap,
    }
}

/// What an eye is drawn on before it is resolved.
pub(super) fn attachment(xr: &Device, format: wgpu::TextureFormat, (width, height): (u32, u32), samples: u32) -> wgpu::TextureView {
    let texture = xr.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("eye"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

pub(super) fn color_attachment(xr: &Device, size: (u32, u32), samples: u32) -> Option<wgpu::TextureView> {
    (samples > 1).then(|| attachment(xr, FORMAT, size, samples))
}

impl Pipelines {
    /// The layouts are of the scene, of a thing's textures and of the room's.
    pub(super) fn new(xr: &Device, quality: &Quality, [layout, texture_layout, room_layout]: [&wgpu::BindGroupLayout; 3]) -> Self {
        let device = &xr.device;
        let mut source = include_str!("../scene.wgsl").to_string();
        if device.features().contains(wgpu::Features::SHADER_F16) {
            source = format!("enable f16;\n{}", source.replace("alias half = f32;", "alias half = f16;"));
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let with = |textures| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("textured"),
                bind_group_layouts: &[Some(layout), Some(textures)],
                immediate_size: 0,
            })
        };
        let (object_layout, interior_layout) = (with(texture_layout), with(room_layout));
        let pipeline =
            |vertex, fragment, buffers: &[Option<wgpu::VertexBufferLayout>], primitive, blend| {
                let layout = match fragment {
                    "object_fragment" | "metal_fragment" | "paper_fragment" | "page_fragment" | "cheap_fragment"
                    | "note_fragment" => {
                        &object_layout
                    }
                    "room_fragment" | "desk_fragment" | "poster_fragment" | "unlit_fragment" | "bulb_fragment" => {
                        &interior_layout
                    }
                    _ => &pipeline_layout,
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
                        depth_write_enabled: Some(fragment != "smoke_fragment"),
                        depth_compare: Some(if fragment == "hand_fragment" {
                            wgpu::CompareFunction::GreaterEqual
                        } else {
                            wgpu::CompareFunction::Greater
                        }),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: quality.samples,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
            };
        const POSITION: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];
        const SURFACE: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
            1 => Snorm16x4, 2 => Snorm16x4, 3 => Float32x2, 4 => Unorm16x4
        ];
        const LIGHT: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
            5 => Unorm16x4, 6 => Unorm16x4, 7 => Unorm16x4, 8 => Unorm16x4, 9 => Unorm8x4
        ];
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

        let object_pipeline_of = |vertex, fragment, blend, primitive| {
            let buffers = [
                each(12, &POSITION[..]),
                each(pack::SURFACE_SIZE as u64, &SURFACE[..]),
                each(size_of::<scene::Light>() as u64, &LIGHT[..]),
            ];
            pipeline(vertex, fragment, &buffers, primitive, blend)
        };
        let object_pipeline = |vertex, fragment, blend| object_pipeline_of(vertex, fragment, blend, culled);

        let object_pipelines = |vertex, blend| ObjectPipelines {
            plastic: object_pipeline(vertex, "object_fragment", blend),
            metal: object_pipeline(vertex, "metal_fragment", blend),
            paper: object_pipeline(vertex, "paper_fragment", blend),
            page: object_pipeline(vertex, "page_fragment", blend),
            plain: object_pipeline(vertex, "plain_fragment", blend),
        };

        let cheap = is_cheap(xr, quality.shader);
        let thing_pipelines = |blend| {
            if !cheap {
                return object_pipelines("object_vertex", blend);
            }
            let textured = object_pipeline("cheap_vertex", "cheap_fragment", blend);
            ObjectPipelines {
                plastic: textured.clone(),
                metal: textured.clone(),
                paper: textured.clone(),
                page: textured,
                plain: object_pipeline("object_vertex", "plain_fragment", blend),
            }
        };

        let hand_pipeline = |blend| {
            let buffers = [each(24, &HAND[..])];
            let blend = Some(blend);
            pipeline(
                "hand_vertex",
                "hand_fragment",
                &buffers,
                Default::default(),
                blend,
            )
        };
        let nothing = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };

        let ghost = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor: wgpu::BlendFactor::OneMinusConstant,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };

        Self {
            room: [
                room_pipeline("room_fragment", culled),
                room_pipeline("room_fragment", Default::default()),
                room_pipeline("unlit_fragment", culled),
                room_pipeline("desk_fragment", culled),
                room_pipeline("poster_fragment", culled),
                room_pipeline("bulb_fragment", culled),
            ],
            note: pipeline(
                "glass_vertex",
                "note_fragment",
                &[each(20, &SCREEN)],
                strip,
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
            object: thing_pipelines(None),
            ghost: thing_pipelines(Some(ghost)),
            void: object_pipelines("void_vertex", None),
            stand: pipeline("stand_vertex", "plain_fragment", &[each(24, &HAND)], culled, None),
            hand: [
                hand_pipeline(wgpu::BlendState {
                    color: nothing,
                    alpha: nothing,
                }),
                hand_pipeline(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ],
            glass: pipeline(
                "glass_vertex",
                "glass_fragment",
                &[each(20, &SCREEN)],
                strip,
                None,
            ),
            smoke: object_pipeline_of(
                "object_vertex",
                "smoke_fragment",
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                Default::default(),
            ),
            hole: pipeline(
                "glass_vertex",
                "hole_fragment",
                &[each(20, &SCREEN)],
                strip,
                None,
            ),
            panel: pipeline(
                "panel_vertex",
                "panel_fragment",
                &[each(20, &SCREEN)],
                strip,
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
        }
    }
}
