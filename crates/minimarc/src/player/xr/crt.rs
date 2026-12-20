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

pub(super) struct Crt {
    slots: wgpu::RenderPipeline,
    stripes: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    small: wgpu::RenderPipeline,
    small_plain: wgpu::RenderPipeline,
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
        let pipeline = |entry| {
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
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            slots: pipeline("fragment_slots"),
            stripes: pipeline("fragment_stripes"),
            lines: pipeline("fragment_lines"),
            small: pipeline("fragment_small"),
            small_plain: pipeline("fragment_small_plain"),
        }
    }

    /// How much of the finest level to use for `gfx`'s frame.
    pub(super) fn size(gfx: &Gfx) -> (u32, u32) {
        let (rect, crop) = gfx.frame_rect(PIXELS, 0.0, 0.0);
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
        let crt = crate::settings::get().crt;
        let lines = gfx.texture.height() as f32 * crop[3] / rect.3;
        let crop: Vec<u8> = crop.iter().flat_map(|v| v.to_ne_bytes()).collect();
        gfx.queue.write_buffer(&gfx.crop, 0, &crop);
        target.draw_levels(|views| {
            let mut encoder = gfx.device.create_command_encoder(&Default::default());
            for level in finest..LEVELS {
                let scale = 1.0 / (1 << level) as f32;
                let small = lines / scale > SMALL;
                let pipeline = match level {
                    _ if !crt && small => &self.small_plain,
                    _ if !crt => &gfx.plain_pipeline,
                    0 => &self.slots,
                    1 => &self.stripes,
                    _ if small => &self.small,
                    _ => &self.lines,
                };
                let view = &views[level as usize];
                let mut pass = begin_pass(&mut encoder, view, wgpu::Color::BLACK);
                let (x, y, w, h) = rect;
                pass.set_viewport(x * scale, y * scale, w * scale, h * scale, 0.0, 1.0);
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &gfx.bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
            gfx.queue.submit([encoder.finish()]);
        })
    }
}
