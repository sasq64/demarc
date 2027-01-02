//! Draws the emulator's picture at every size the compositor may need it.

use super::*;

/// The most the finest level of the picture may have, and how many there are.
pub(super) const PIXELS: (u32, u32) = (3072, 2304);
pub(super) const LEVELS: u32 = 5;

/// Pixels of the finest level per frame line: the scanlines last until the
/// third, which then has two, and they would beat with any other number.
const LINE: f32 = 8.0;

/// Frame lines per pixel from which a level is only a smaller picture.
const SMALL: f32 = 0.75;

/// What `Settings::black_frames` multiplies the light with.
const GAIN: f64 = 2.0;

pub(super) struct Crt {
    normal: Pipelines,
    bright: Pipelines,
    /// The picture without phosphors, as large as the second level. The two
    /// finest are drawn from it: the beam is too slow for all their pixels.
    beam: wgpu::TextureView,
    beam_group: wgpu::BindGroup,
}

struct Pipelines {
    slots: wgpu::RenderPipeline,
    stripes: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    small: wgpu::RenderPipeline,
    small_plain: wgpu::RenderPipeline,
}

/// `rect` in the middle of `win`, `stretch` times as wide and high. The window's height gets an even
/// number of the picture's `lines`, for `Crt::size` to give each whole pixels.
fn stretched(
    win: (f32, f32),
    rect: (f32, f32, f32, f32),
    lines: f32,
    stretch: (f32, f32),
) -> (f32, f32, f32, f32) {
    if stretch == (1.0, 1.0) {
        return rect;
    }
    let seen = lines * win.1 / (rect.3 * stretch.1);
    let seen = ((seen / 2.0).round() * 2.0).max(2.0);
    let (w, h) = ((rect.2 * stretch.0).round(), lines * win.1 / seen);
    (((win.0 - w) * 0.5).floor(), (win.1 - h) * 0.5, w, h)
}

/// Where `gfx`'s frame goes on `size` pixels, `stretch` times as wide and high as it fits, and the crop of it.
pub(super) fn place(gfx: &Gfx, size: (u32, u32), stretch: (f32, f32)) -> ((f32, f32, f32, f32), [f32; 4]) {
    let win = (size.0 as f32, size.1 as f32);
    let rect = stretched(win, gfx.picture_rect(size), gfx.texture.height() as f32, stretch);
    clip_rect(win, rect, 0.0)
}

impl Crt {
    pub(super) fn new(xr: &Device, gfx: &Gfx) -> Self {
        let device = &xr.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("monitor"),
            source: wgpu::ShaderSource::Wgsl(
                format!("{CRT_WGSL}{}", include_str!("crt.wgsl")).into(),
            ),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("monitor"),
            bind_group_layouts: &[Some(&gfx.bind_layout)],
            immediate_size: 0,
        });
        let pipeline = |entry, gain| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(FORMAT.into())],
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &[("GAIN", gain)],
                        ..Default::default()
                    },
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = |gain| Pipelines {
            slots: pipeline("fragment_slots", gain),
            stripes: pipeline("fragment_stripes", gain),
            lines: pipeline("fragment_lines", gain),
            small: pipeline("fragment_small", gain),
            small_plain: pipeline("fragment_small_plain", gain),
        };
        let beam = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("beam"),
            size: wgpu::Extent3d {
                width: PIXELS.0 / 2,
                height: PIXELS.1 / 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let beam_group =
            create_bind_group(device, &gfx.bind_layout, &beam, &gfx.sampler, &gfx.crop);
        Self {
            beam: beam.create_view(&Default::default()),
            beam_group,
            normal: pipelines(1.0),
            bright: pipelines(GAIN),
        }
    }

    /// How much of the finest level to use for `gfx`'s frame.
    pub(super) fn size(gfx: &Gfx, stretch: (f32, f32)) -> (u32, u32) {
        let (rect, crop) = place(gfx, PIXELS, stretch);
        let line = rect.3 / (gfx.texture.height() as f32 * crop[3]);
        if line < LINE {
            return PIXELS;
        }
        // Whole pixels on every level.
        let fit = |pixels: u32| {
            let step = 1 << (LEVELS - 1);
            ((pixels as f32 * LINE / line / step as f32).round() as u32 * step).min(pixels)
        };
        (fit(PIXELS.0), fit(PIXELS.1))
    }

    /// Draw the frame at `rect` of the finest level, on the levels from
    /// `finest` on.
    pub(super) fn draw(
        &self,
        gfx: &Gfx,
        target: &mut Target,
        finest: u32,
        rect: (f32, f32, f32, f32),
        crop: [f32; 4],
    ) -> Result<()> {
        let settings = crate::settings::get();
        let crt = settings.crt;
        let pipelines = if settings.black_frames {
            &self.bright
        } else {
            &self.normal
        };
        let lines = gfx.texture.height() as f32 * crop[3] / rect.3;
        let crop: Vec<u8> = crop.iter().flat_map(|v| v.to_ne_bytes()).collect();
        gfx.queue.write_buffer(&gfx.crop, 0, &crop);
        target.draw_levels(|views| {
            let mut encoder = gfx.device.create_command_encoder(&Default::default());
            let draw = |encoder: &mut _, view, level: u32, pipeline, group| {
                let scale = 1.0 / (1 << level) as f32;
                let mut pass = begin_pass(encoder, view, wgpu::Color::BLACK);
                let (x, y, w, h) = rect;
                pass.set_viewport(x * scale, y * scale, w * scale, h * scale, 0.0, 1.0);
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
            };
            if crt && finest <= 1 {
                draw(
                    &mut encoder,
                    &self.beam,
                    1,
                    &pipelines.lines,
                    &gfx.bind_group,
                );
            }
            for level in finest..LEVELS {
                let scale = 1.0 / (1 << level) as f32;
                let small = lines / scale > SMALL;
                let pipeline = match level {
                    _ if !crt && small => &pipelines.small_plain,
                    _ if !crt => &gfx.plain_pipeline,
                    0 => &pipelines.slots,
                    1 => &pipelines.stripes,
                    _ if small => &pipelines.small,
                    _ => &pipelines.lines,
                };
                let group = if crt && level <= 1 {
                    &self.beam_group
                } else {
                    &gfx.bind_group
                };
                draw(&mut encoder, &views[level as usize], level, pipeline, group);
            }
            gfx.queue.submit([encoder.finish()]);
        })
    }
}

#[cfg(test)]
#[path = "../tests/crt_tests.rs"]
mod tests;
