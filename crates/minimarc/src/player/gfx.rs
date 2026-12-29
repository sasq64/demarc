use super::*;

pub(super) const CRT_WGSL: &str = include_str!("../crt.wgsl");

pub(super) const FRAGMENT: &str = "fragment_normal";
pub(super) const FRAGMENT_PLAIN: &str = "fragment_plain";

/// Gap, in points, between the key bar and the soft keyboard.
pub(super) const KEYBOARD_MARGIN: f32 = 16.0;

/// The C64's screen inside the core's frame; zooming pushes the border out.
pub(super) const C64_SCREEN: (f32, f32) = (320.0, 200.0);

/// Border lines above the screen in VICE's 272 line PAL frame (37 below).
pub(super) const PAL_TOP_BORDER: f32 = 35.0;

/// Texels of screen edge also zoomed away, so the shader's blur does not
/// bring the border colour back in.
pub(super) const ZOOM_INSET: f32 = 0.5;

/// How far apart two fingers have to spread or close, as a ratio, to zoom.
pub(super) const PINCH: f64 = 1.4;
/// How much a zoomed Amiga frame is enlarged in portrait.
pub(super) const AMIGA_PORTRAIT_ZOOM: f32 = 1.25;
/// Mouse units per physical pixel a finger moves on an Amiga.
pub(super) const MOUSE_SPEED: f64 = 1.0;

/// Where the picture lands in a window of `win` pixels, at display aspect
/// `aspect`: as large as fits, centred, aspect preserved.
pub(super) fn fit_rect(win: (f32, f32), aspect: f32) -> (f32, f32, f32, f32) {
    let (win_w, win_h) = win;
    let aspect = if aspect > 0.0 { aspect } else { win_w / win_h };
    let (mut w, mut h) = (win_w, win_w / aspect);
    if h > win_h {
        h = win_h;
        w = win_h * aspect;
    }
    (
        ((win_w - w) * 0.5).floor(),
        ((win_h - h) * 0.5).floor(),
        w.floor().max(1.0),
        h.floor().max(1.0),
    )
}

/// `rect` on a page `dx` pixels right of the window `win`, cut back to what is
/// inside both, and the uv offset and scale of the
/// part of the picture left.
pub(super) fn clip_rect(
    win: (f32, f32),
    rect: (f32, f32, f32, f32),
    dx: f32,
) -> ((f32, f32, f32, f32), [f32; 4]) {
    let (x, y, w, h) = rect;
    let x = x + dx;
    let (x0, y0) = (x.max(dx).max(0.0), y.max(0.0));
    let (x1, y1) = ((x + w).min(win.0 + dx.min(0.0)), (y + h).min(win.1));
    let (cw, ch) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let crop = [(x0 - x) / w, (y0 - y) / h, cw / w, ch / h];
    ((x0, y0, cw, ch), crop)
}

/// `rect` in the middle of `win`, `stretch` times as wide and high. The window's height gets an even
/// number of the picture's `lines`, for `Crt::size` to give each whole pixels.
#[cfg(feature = "quest")]
pub(super) fn stretched(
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

/// Draws the emulator and the UI into any texture view.
pub(super) struct Gfx {
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    /// What the UI is drawn on, in pixels.
    pub(super) size: (u32, u32),
    /// Pixels per logical pixel.
    pub(super) scale: f64,
    /// Pixels on each side the UI keeps clear of.
    pub(super) safe_area: egui::epaint::MarginF32,
    pub(super) pipeline: wgpu::RenderPipeline,
    /// Without the CRT filter.
    pub(super) plain_pipeline: wgpu::RenderPipeline,
    pub(super) bind_layout: wgpu::BindGroupLayout,
    pub(super) sampler: wgpu::Sampler,
    pub(super) texture: wgpu::Texture,
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) crop: wgpu::Buffer,
    /// The border pushed off the screen's short sides.
    pub(super) zoomed: bool,
    /// Zoom enlarges the frame rather than cropping a C64's border.
    pub(super) plain_zoom: bool,
    /// Showing a picture, which zooms to cover the window.
    pub(super) picture: bool,
    /// Display aspect the frame is presented at.
    pub(super) aspect: f32,
    /// How many times as wide and high as it fits.
    #[cfg(feature = "quest")]
    pub(super) stretch: (f32, f32),
    /// Whether `texture` holds a frame of the core that is running.
    pub(super) has_frame: bool,
    #[cfg(feature = "quest")]
    pub(super) colors: Option<scene::Colors>,
    pub(super) egui_renderer: egui_wgpu::Renderer,
    pub(super) stars: Stars,
}

impl Gfx {
    pub(super) fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        scale: f64,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("crt"),
            source: wgpu::ShaderSource::Wgsl(CRT_WGSL.into()),
        });

        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lottes"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lottes"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let make_pipeline = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = make_pipeline(FRAGMENT);
        let plain_pipeline = make_pipeline(FRAGMENT_PLAIN);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frame"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let texture = create_frame_texture(&device, 1, 1);
        let crop = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("crop"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = create_bind_group(&device, &bind_layout, &texture, &sampler, &crop);

        let egui_renderer = egui_wgpu::Renderer::new(&device, format, Default::default());
        let stars = Stars::new(&device, format);

        Self {
            device,
            queue,
            size,
            scale,
            safe_area: Default::default(),
            pipeline,
            plain_pipeline,
            bind_layout,
            sampler,
            texture,
            bind_group,
            crop,
            zoomed: false,
            picture: false,
            plain_zoom: false,
            aspect: 0.0,
            #[cfg(feature = "quest")]
            stretch: (1.0, 1.0),
            has_frame: false,
            #[cfg(feature = "quest")]
            colors: None,
            egui_renderer,
            stars,
        }
    }

    pub(super) fn upload(&mut self, width: u32, height: u32, pixels: &[u32]) {
        self.has_frame = true;
        #[cfg(feature = "quest")]
        {
            self.colors = Some(scene::Colors::new(width as usize, height as usize, pixels));
        }
        if self.texture.width() != width || self.texture.height() != height {
            self.texture = create_frame_texture(&self.device, width, height);
            self.bind_group = create_bind_group(
                &self.device,
                &self.bind_layout,
                &self.texture,
                &self.sampler,
                &self.crop,
            );
        }
        self.queue.write_texture(
            self.texture.as_image_copy(),
            frame_bytes(&pixels[..(width * height) as usize]),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Scale the UI to the size drawn at; `run_ui`'s input goes by it.
    pub(super) fn set_ui_scale(&self, ctx: &egui::Context) {
        let scale = self.scale as f32;
        let height = (self.size.1 as f32 / scale).min(UI_MAX_HEIGHT);
        retro_ui::set_scale(ctx, height, scale, UI_ZOOM);
    }

    /// Run one egui frame over `ui`, and return what it wants drawn along with
    /// the entry the user picked.
    pub(super) fn run_ui(
        &mut self,
        ui: &mut Ui,
        mut input: egui::RawInput,
    ) -> (UiFrame, egui::PlatformOutput, Option<EmuFile>) {
        let scale = self.scale as f32;
        let mut insets = self.safe_area / ui.ctx.pixels_per_point();
        if ui.one_page {
            // The key bar is always there, below the picker.
            insets.bottom += ui.key_bar_height();
        }
        input.safe_area_insets = Some(egui::SafeAreaInsets(insets));
        let ppp = ui.ctx.pixels_per_point();
        let bar = ui.key_bar_height() * ppp;
        let (frame_rect, _) = self.frame_rect(self.size, bar, 0.0);
        let portrait = self.size.1 > self.size.0;
        ui.bar_top = (portrait && self.has_frame && !ui.one_page).then(|| (frame_rect.1 + frame_rect.3) / ppp);
        let ctx = ui.ctx.clone();
        let mut picked = None;
        let mut output = ctx.run_ui(input, |egui_ui| {
            // egui may run this twice.
            let pick = ui.draw(egui_ui.ctx());
            picked = pick.or(picked.take());
        });
        let next = NEXT_DIST / 25.4 * screen_dpi(scale) - PAN_SLOP as f32 * slop() * scale;
        ui.set_next_width((next / self.size.0 as f32).min(1.0));
        let dx = (ui.emulator_pos() * self.size.0 as f32).round();
        let (frame_rect, frame_crop) = self.frame_rect(self.size, bar, dx);
        // The soft keyboard covers the picker's buttons.
        if MOBILE {
            let ime = &mut output.platform_output.ime;
            if !ui.soft_keyboard {
                *ime = None;
            } else if ime.is_none() {
                // Asked for by a swipe, with no text field to focus.
                *ime = Some(egui::output::IMEOutput {
                    purpose: Default::default(),
                    rect: egui::Rect::NOTHING,
                    cursor_rect: egui::Rect::NOTHING,
                    should_interrupt_composition: false,
                });
            }
        }
        let repaint = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.repaint_delay.is_zero());
        let frame = UiFrame {
            repaint: repaint || ui.scrolling(),
            stars: if ui.has_list() && ui.setup.is_none() {
                1.0 - ui.scroll_pos()
            } else {
                0.0
            },
            show_frame: self.has_frame && frame_rect.0 < self.size.0 as f32,
            frame_rect,
            frame_crop,
            jobs: ctx.tessellate(output.shapes, output.pixels_per_point),
            textures: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        };
        (frame, output.platform_output, picked)
    }

    /// Where the frame goes on `size` pixels: in portrait, high enough that the key
    /// bar, `bar` pixels tall, fits under it above the soft keyboard. With
    /// the uv crop of what the window edges cut off when zoomed, or moved `dx`
    /// sideways.
    pub(super) fn frame_rect(
        &self,
        size: (u32, u32),
        bar: f32,
        dx: f32,
    ) -> ((f32, f32, f32, f32), [f32; 4]) {
        let win = (size.0 as f32, size.1 as f32);
        let portrait = win.1 > win.0;
        let (mut x, mut y, mut w, mut h) = fit_rect(win, self.aspect);
        let tex = (self.texture.width() as f32, self.texture.height() as f32);
        if self.zoomed && self.has_frame && self.picture {
            let scale = (win.0 / w).max(win.1 / h);
            (w, h) = (w * scale, h * scale);
            (x, y) = ((win.0 - w) * 0.5, (win.1 - h) * 0.5);
        } else if self.zoomed && self.has_frame && self.plain_zoom {
            let scale = if portrait {
                AMIGA_PORTRAIT_ZOOM
            } else {
                (win.0 / w).max(win.1 / h)
            };
            (w, h) = (w * scale, h * scale);
            (x, y) = ((win.0 - w) * 0.5, (win.1 - h) * 0.5);
        } else if self.zoomed && self.has_frame && tex.0 > C64_SCREEN.0 && tex.1 > C64_SCREEN.1 {
            let aspect = w / h;
            if portrait {
                let left = (tex.0 - C64_SCREEN.0) * 0.5 + ZOOM_INSET;
                let scale = win.0 / (C64_SCREEN.0 - 2.0 * ZOOM_INSET);
                (w, x) = (tex.0 * scale, -left * scale);
                h = w / aspect;
                y = (win.1 - h) * 0.5;
            } else {
                let top = if tex.1 == 272.0 {
                    PAL_TOP_BORDER
                } else {
                    (tex.1 - C64_SCREEN.1) * 0.5
                } + ZOOM_INSET;
                let scale = win.1 / (C64_SCREEN.1 - 2.0 * ZOOM_INSET);
                (h, y) = (tex.1 * scale, -top * scale);
                w = h * aspect;
                x = (win.0 - w) * 0.5;
            }
        }
        #[cfg(feature = "quest")]
        {
            (x, y, w, h) = stretched(win, (x, y, w, h), tex.1, self.stretch);
        }
        if portrait {
            let margin = KEYBOARD_MARGIN * self.scale as f32;
            let bottom = win.1 - self.safe_area.bottom - margin - bar;
            y = y.min((bottom - h).floor()).max(0.0);
        }
        clip_rect(win, (x, y, w, h), dx)
    }

    /// Have `draw` draw `ui`, with egui's textures up to date.
    pub(super) fn render<R>(
        &mut self,
        mut ui: UiFrame,
        draw: impl FnOnce(&mut Self, &UiFrame) -> R,
    ) -> R {
        // Before anything that can bail out: egui panics over a delta that is
        // dropped unapplied, and a skipped frame's textures are still current.
        for (id, deltas) in &ui.textures.set {
            for delta in deltas {
                self.egui_renderer
                    .update_texture(&self.device, &self.queue, *id, delta);
            }
        }
        let free = std::mem::take(&mut ui.textures.free);
        ui.textures.clear();
        let result = draw(self, &ui);
        for id in &free {
            self.egui_renderer.free_texture(id);
        }
        result
    }

    /// Draw the stars, the emulator and the UI on `view`.
    pub(super) fn draw(&mut self, ui: &UiFrame, view: &wgpu::TextureView) {
        if ui.stars > 0.0 {
            self.stars.update(&self.queue, self.size.0, self.size.1);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let extra = self.update_ui(ui, &mut encoder);
        {
            let mut pass = begin_pass(&mut encoder, view, wgpu::Color::BLACK);
            if ui.stars > 0.0 {
                let w = ui.stars as f64;
                pass.set_blend_constant(wgpu::Color {
                    r: w,
                    g: w,
                    b: w,
                    a: w,
                });
                self.stars.draw(&mut pass);
            }
            if ui.show_frame {
                self.draw_frame(&mut pass, ui.frame_rect, ui.frame_crop);
            }
            self.draw_ui(&mut pass, ui);
        }
        self.queue
            .submit(extra.into_iter().chain([encoder.finish()]));
    }

    /// Hand the buffers `draw_ui` needs to the GPU.
    pub(super) fn update_ui(
        &mut self,
        ui: &UiFrame,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Vec<wgpu::CommandBuffer> {
        let screen = self.screen(ui);
        self.egui_renderer
            .update_buffers(&self.device, &self.queue, encoder, &ui.jobs, &screen)
    }

    /// The emulator's picture at `rect`, cut to `crop`.
    pub(super) fn draw_frame(
        &self,
        pass: &mut wgpu::RenderPass,
        rect: (f32, f32, f32, f32),
        crop: [f32; 4],
    ) {
        let crop: Vec<u8> = crop.iter().flat_map(|v| v.to_ne_bytes()).collect();
        self.queue.write_buffer(&self.crop, 0, &crop);
        let (x, y, w, h) = rect;
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        pass.set_pipeline(if crate::settings::get().crt {
            &self.pipeline
        } else {
            &self.plain_pipeline
        });
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// egui sets its own viewport.
    pub(super) fn draw_ui(&self, pass: &mut wgpu::RenderPass<'static>, ui: &UiFrame) {
        self.egui_renderer.render(pass, &ui.jobs, &self.screen(ui));
    }

    fn screen(&self, ui: &UiFrame) -> egui_wgpu::ScreenDescriptor {
        egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.size.0, self.size.1],
            pixels_per_point: ui.pixels_per_point,
        }
    }
}

pub(super) fn begin_pass(
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    clear: wgpu::Color,
) -> wgpu::RenderPass<'static> {
    encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("screen"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
        .forget_lifetime()
}

/// What one egui frame left to draw.
pub(super) struct UiFrame {
    /// egui wants the next frame at once, e.g. a list still scrolling.
    pub(super) repaint: bool,
    /// How bright the stars are.
    pub(super) stars: f32,
    /// Whether the emulator frame is in view.
    pub(super) show_frame: bool,
    /// Where the emulator frame goes, in pixels.
    pub(super) frame_rect: (f32, f32, f32, f32),
    /// uv offset and scale of the part of the frame shown.
    pub(super) frame_crop: [f32; 4],
    pub(super) jobs: Vec<egui::ClippedPrimitive>,
    pub(super) textures: egui::TexturesDelta,
    pub(super) pixels_per_point: f32,
}

pub(super) fn create_frame_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("frame"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // libretro pixels are gamma-encoded: sampling decodes them to linear.
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

pub(super) fn create_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
    sampler: &wgpu::Sampler,
    crop: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let view = texture.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lottes"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: crop.as_entire_binding(),
            },
        ],
    })
}
