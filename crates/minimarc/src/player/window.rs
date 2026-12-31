//! The app in a winit window.

use super::*;

pub(super) struct AppWindow {
    pub(super) window: Arc<Window>,
    instance: wgpu::Instance,
    /// None while the app is in the background on Android.
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    egui_state: egui_winit::State,
}

/// The size of what is drawn on. An iOS window's inner size is its safe area,
/// but the view covers the screen.
fn surface_size(window: &Window) -> PhysicalSize<u32> {
    if cfg!(target_os = "ios") {
        window.outer_size()
    } else {
        window.inner_size()
    }
}

impl AppWindow {
    fn new(window: Arc<Window>, ctx: &egui::Context) -> Result<(Self, Gfx)> {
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

        let egui_state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(device.limits().max_texture_dimension_2d as usize),
        );
        let size = (config.width, config.height);
        let gfx = Gfx::new(device, queue, format, size, window.scale_factor());
        let window = Self {
            window,
            instance,
            surface: Some(surface),
            config,
            egui_state,
        };
        Ok((window, gfx))
    }

    fn resize(&mut self, size: PhysicalSize<u32>, gfx: &mut Gfx) {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        gfx.size = (self.config.width, self.config.height);
        if let Some(surface) = &self.surface {
            surface.configure(&gfx.device, &self.config);
        }
    }

    /// A new surface for the resumed activity. The device and the egui
    /// renderer stay, since the egui context won't send its textures again.
    fn resume(&mut self, gfx: &mut Gfx) -> Result<()> {
        self.surface = Some(self.instance.create_surface(self.window.clone())?);
        self.resize(surface_size(&self.window), gfx);
        Ok(())
    }

    pub(super) fn egui_event(&mut self, event: &WindowEvent) {
        let _ = self.egui_state.on_window_event(&self.window, event);
    }

    fn egui_input(&mut self) -> egui::RawInput {
        let mut input = self.egui_state.take_egui_input(&self.window);
        // Android's focus event comes before there is an egui state to take it.
        input.focused = self.window.has_focus();
        input
    }

    /// Physical pixels on each side covered by the camera cutout, rounded
    /// corners or (in portrait) the soft keyboard: `MiniActivity` pads the
    /// content view by them. On iOS: the notch and the home indicator.
    fn safe_area(&self) -> egui::epaint::MarginF32 {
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
    fn render(&mut self, gfx: &mut Gfx, ui: UiFrame) -> bool {
        use wgpu::CurrentSurfaceTexture as Acquired;
        gfx.render(ui, |gfx, ui| {
            let Some(surface) = &self.surface else {
                return false;
            };
            let frame = match surface.get_current_texture() {
                Acquired::Success(frame) | Acquired::Suboptimal(frame) => frame,
                Acquired::Timeout | Acquired::Occluded => return false,
                _ => {
                    surface.configure(&gfx.device, &self.config);
                    return false;
                }
            };
            gfx.draw(ui, &frame.texture.create_view(&Default::default()));
            gfx.queue.present(frame);
            true
        })
    }
}

impl App {
    fn draw_window(&mut self) {
        let (Some(gfx), Some(window)) = (self.gfx.as_mut(), self.window.as_mut()) else {
            return;
        };
        gfx.scale = window.window.scale_factor();
        gfx.safe_area = window.safe_area();
        gfx.set_ui_scale(&self.ui.ctx);
        let input = window.egui_input();
        let Some((frame, output, requests)) = self.run_ui(input) else {
            return;
        };
        let (Some(gfx), Some(window)) = (self.gfx.as_mut(), self.window.as_mut()) else {
            return;
        };
        window
            .egui_state
            .handle_platform_output(&window.window, output);
        let stars = frame.stars > 0.0;
        let drawn = Instant::now();
        // Paced by the display; `step` starts it again if not shown.
        self.redraw |= window.render(gfx, frame) && stars;
        if let Some(perf) = self.perf.as_mut() {
            perf.render.add(drawn.elapsed());
        }
        for request in requests {
            self.ui_request(request);
        }
    }

    fn request_redraw(&mut self) {
        if let Some(window) = self.window.as_ref()
            && std::mem::take(&mut self.redraw)
        {
            window.window.request_redraw();
        }
    }
}

fn quit(event_loop: &ActiveEventLoop) {
    #[cfg(target_os = "android")]
    crate::web::quit();
    // winit ignores an exit on iOS.
    if cfg!(target_os = "ios") {
        std::process::exit(0);
    }
    event_loop.exit();
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.visible = true;
        if let (Some(gfx), Some(window)) = (self.gfx.as_mut(), self.window.as_mut()) {
            match window.resume(gfx) {
                Ok(()) if self.audio.failed() => {
                    self.audio.deactivate();
                    self.audio.activate();
                }
                Ok(()) => {}
                Err(e) => {
                    tracing::error!("Could not recreate the surface: {e:#}");
                    event_loop.exit();
                }
            }
            return;
        }
        let mut attrs = Window::default_attributes().with_title("demarc");
        // On iOS this would size the view, which should cover the screen.
        if !cfg!(target_os = "ios") {
            attrs = attrs.with_inner_size(PhysicalSize::new(WINDOW_SIZE.0, WINDOW_SIZE.1));
        }
        match event_loop
            .create_window(attrs)
            .map_err(anyhow::Error::from)
            .and_then(|window| AppWindow::new(Arc::new(window), &self.ui.ctx))
        {
            Ok((window, gfx)) => {
                self.window = Some(window);
                self.gfx = Some(gfx);
                self.audio.activate();
                #[cfg(target_os = "ios")]
                startup::keep_screen_on();
            }
            Err(e) => {
                eprintln!("Could not open a window: {e:#}");
                event_loop.exit();
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.cancel_touch();
        self.visible = false;
        if let Some(window) = self.window.as_mut() {
            window.surface = None;
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let WindowEvent::Touch(t) = &event
            && *self
                .touchpads
                .entry(t.device_id)
                .or_insert_with(|| is_touchpad(t.device_id))
        {
            return;
        }
        if self.mouse_event(&event) || self.ui_event(&event) {
            if std::mem::take(&mut self.quit) {
                quit(event_loop);
            }
            self.redraw();
            self.request_redraw();
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(gfx), Some(window)) = (self.gfx.as_mut(), self.window.as_mut()) {
                    window.resize(size, gfx);
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        logical_key,
                        state,
                        repeat: false,
                        ..
                    },
                ..
            } => self.key(
                code,
                typed_char(&logical_key),
                state == ElementState::Pressed,
            ),
            // The iOS soft keyboard only says which character it typed.
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Unidentified(_),
                        logical_key,
                        state,
                        repeat: false,
                        ..
                    },
                ..
            } if let Some(c) = typed_char(&logical_key) => {
                let code = match c {
                    '\n' => KeyCode::Enter,
                    ' ' => KeyCode::Space,
                    _ => KeyCode::F35,
                };
                self.key(code, Some(c), state == ElementState::Pressed);
            }
            WindowEvent::Touch(touch) => self.touch(touch),
            WindowEvent::Focused(false) => {
                self.meta = 0;
                self.cancel_touch();
            }
            WindowEvent::RedrawRequested => self.draw_window(),
            _ => {}
        }
        self.request_redraw();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let next = self.tick();
        self.request_redraw();
        event_loop.set_control_flow(ControlFlow::WaitUntil(next));
    }
}
