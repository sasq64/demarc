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

pub(super) struct Gfx {
    pub(super) window: Arc<Window>,
    pub(super) instance: wgpu::Instance,
    /// None while the app is in the background on Android.
    pub(super) surface: Option<wgpu::Surface<'static>>,
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) config: wgpu::SurfaceConfiguration,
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
    /// Whether `texture` holds a frame of the core that is running.
    pub(super) has_frame: bool,
    pub(super) egui_state: egui_winit::State,
    pub(super) egui_renderer: egui_wgpu::Renderer,
    pub(super) stars: Stars,
}

/// The size of what is drawn on. An iOS window's inner size is its safe area,
/// but the view covers the screen.
pub(super) fn surface_size(window: &Window) -> PhysicalSize<u32> {
    if cfg!(target_os = "ios") {
        window.outer_size()
    } else {
        window.inner_size()
    }
}

impl Gfx {
    pub(super) fn new(window: Arc<Window>, ctx: &egui::Context) -> Result<Self> {
        let size = surface_size(&window);
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env()
                .with_display_handle(Box::new(window.clone())),
        );
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::default(),
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("c64"),
                required_limits:
                    wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            }))?;

        let caps = surface.get_capabilities(&adapter);
        // The shader outputs linear light and lets the target encode it.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: Default::default(),
        };
        surface.configure(&device, &config);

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

        let egui_state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(device.limits().max_texture_dimension_2d as usize),
        );
        let egui_renderer = egui_wgpu::Renderer::new(&device, format, Default::default());
        let stars = Stars::new(&device, format);

        Ok(Self {
            window,
            instance,
            surface: Some(surface),
            device,
            queue,
            config,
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
            has_frame: false,
            egui_state,
            egui_renderer,
            stars,
        })
    }

    pub(super) fn resize(&mut self, size: PhysicalSize<u32>) {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
    }

    /// A new surface for the resumed activity. The device and the egui
    /// renderer stay, since the egui context won't send its textures again.
    pub(super) fn resume(&mut self) -> Result<()> {
        self.surface = Some(self.instance.create_surface(self.window.clone())?);
        self.resize(surface_size(&self.window));
        Ok(())
    }

    pub(super) fn upload(&mut self, width: u32, height: u32, pixels: &[u32]) {
        self.has_frame = true;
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

    /// Run one egui frame over `ui`, and return what it wants drawn along with
    /// the entry the user picked.
    pub(super) fn run_ui(&mut self, ui: &mut Ui) -> (UiFrame, Option<EmuFile>) {
        let scale = self.window.scale_factor() as f32;
        let height = (self.config.height as f32 / scale).min(UI_MAX_HEIGHT);
        retro_ui::set_scale(&ui.ctx, height, scale, UI_ZOOM);
        let mut input = self.egui_state.take_egui_input(&self.window);
        // Android's focus event comes before there is an egui state to take it.
        input.focused = self.window.has_focus();
        input.safe_area_insets = Some(egui::SafeAreaInsets(
            self.safe_area() / ui.ctx.pixels_per_point(),
        ));
        let ppp = ui.ctx.pixels_per_point();
        let bar = ui.key_bar_height() * ppp;
        let (frame_rect, _) = self.frame_rect(bar, 0.0);
        let portrait = self.config.height > self.config.width;
        ui.bar_top = (portrait && self.has_frame).then(|| (frame_rect.1 + frame_rect.3) / ppp);
        let ctx = ui.ctx.clone();
        let mut picked = None;
        let mut output = ctx.run_ui(input, |egui_ui| {
            // egui may run this twice.
            let pick = ui.draw(egui_ui.ctx());
            picked = pick.or(picked.take());
        });
        let next = NEXT_DIST / 25.4 * screen_dpi(scale) - PAN_SLOP as f32 * scale;
        ui.set_next_width((next / self.config.width as f32).min(1.0));
        let dx = (ui.emulator_pos() * self.config.width as f32).round();
        let (frame_rect, frame_crop) = self.frame_rect(bar, dx);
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
        self.egui_state
            .handle_platform_output(&self.window, output.platform_output);
        let repaint = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.repaint_delay.is_zero());
        let frame = UiFrame {
            repaint: repaint || ui.scrolling(),
            stars: if ui.has_list() {
                1.0 - ui.scroll_pos()
            } else {
                0.0
            },
            show_frame: self.has_frame && frame_rect.0 < self.config.width as f32,
            frame_rect,
            frame_crop,
            jobs: ctx.tessellate(output.shapes, output.pixels_per_point),
            textures: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        };
        (frame, picked)
    }

    /// Where the frame goes, in pixels: in portrait, high enough that the key
    /// bar, `bar` pixels tall, fits under it above the soft keyboard. With
    /// the uv crop of what the window edges cut off when zoomed, or moved `dx`
    /// sideways.
    pub(super) fn frame_rect(&self, bar: f32, dx: f32) -> ((f32, f32, f32, f32), [f32; 4]) {
        let win = (self.config.width as f32, self.config.height as f32);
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
        if portrait {
            let margin = KEYBOARD_MARGIN * self.window.scale_factor() as f32;
            let bottom = win.1 - self.safe_area().bottom - margin - bar;
            y = y.min((bottom - h).floor()).max(0.0);
        }
        clip_rect(win, (x, y, w, h), dx)
    }

    /// Physical pixels on each side covered by the camera cutout, rounded
    /// corners or (in portrait) the soft keyboard: `MiniActivity` pads the
    /// content view by them. On iOS: the notch and the home indicator.
    pub(super) fn safe_area(&self) -> egui::epaint::MarginF32 {
        #[cfg(target_os = "android")]
        {
            use winit::platform::android::WindowExtAndroid;
            let r = self.window.content_rect();
            let px = |v: i32| v.max(0) as f32;
            return egui::epaint::MarginF32 {
                left: px(r.left),
                top: px(r.top),
                right: px(self.config.width as i32 - r.right),
                bottom: px(self.config.height as i32 - r.bottom),
            };
        }
        #[cfg(target_os = "ios")]
        if let (Ok(inner), Ok(outer)) = (self.window.inner_position(), self.window.outer_position())
        {
            let (inner_size, outer_size) = (self.window.inner_size(), self.window.outer_size());
            let left = (inner.x - outer.x) as f32;
            let top = (inner.y - outer.y) as f32;
            return egui::epaint::MarginF32 {
                left,
                top,
                right: outer_size.width as f32 - inner_size.width as f32 - left,
                bottom: outer_size.height as f32 - inner_size.height as f32 - top,
            };
        }
        #[allow(unreachable_code)]
        Default::default()
    }

    /// Whether the frame was presented.
    pub(super) fn render(&mut self, mut ui: UiFrame) -> bool {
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
        let presented = self.draw(&ui);
        for id in &free {
            self.egui_renderer.free_texture(id);
        }
        presented
    }

    pub(super) fn draw(&mut self, ui: &UiFrame) -> bool {
        use wgpu::CurrentSurfaceTexture as Acquired;
        let Some(surface) = &self.surface else {
            return false;
        };
        let frame = match surface.get_current_texture() {
            Acquired::Success(frame) | Acquired::Suboptimal(frame) => frame,
            Acquired::Timeout | Acquired::Occluded => return false,
            _ => {
                surface.configure(&self.device, &self.config);
                return false;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let crop: Vec<u8> = ui.frame_crop.iter().flat_map(|v| v.to_ne_bytes()).collect();
        self.queue.write_buffer(&self.crop, 0, &crop);
        if ui.stars > 0.0 {
            self.stars
                .update(&self.queue, self.config.width, self.config.height);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: ui.pixels_per_point,
        };
        let extra = self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &ui.jobs,
            &screen,
        );
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("screen"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            let weight = |w: f32| {
                let w = w as f64;
                wgpu::Color {
                    r: w,
                    g: w,
                    b: w,
                    a: w,
                }
            };
            if ui.stars > 0.0 {
                pass.set_blend_constant(weight(ui.stars));
                self.stars.draw(&mut pass);
            }
            if ui.show_frame {
                let (x, y, w, h) = ui.frame_rect;
                pass.set_viewport(x, y, w, h, 0.0, 1.0);
                pass.set_pipeline(if crate::settings::get().crt {
                    &self.pipeline
                } else {
                    &self.plain_pipeline
                });
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
            // Sets its own viewport.
            self.egui_renderer.render(&mut pass, &ui.jobs, &screen);
        }
        self.queue
            .submit(extra.into_iter().chain([encoder.finish()]));
        self.queue.present(frame);
        true
    }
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
