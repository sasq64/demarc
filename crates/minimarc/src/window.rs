//! The app in a winit window.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use mini_player::player::*;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceId, ElementState, KeyEvent, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

struct AppWindow {
    window: Arc<Window>,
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

    fn egui_event(&mut self, event: &WindowEvent) {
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

/// The app in a window, or on a phone.
pub struct App {
    player: Player,
    touch: TouchInput,
    window: Option<AppWindow>,
    cursor: (f64, f64),
    /// The mouse button went down on the emulator.
    mouse_touch: bool,
    /// Whether each touch device seen is a touchpad, see [`is_touchpad`].
    touchpads: HashMap<DeviceId, bool>,
}

impl App {
    /// An app browsing the databases at `dbs`, see [`Player::new`].
    pub fn new(dbs: Vec<PathBuf>, db_dir: Option<PathBuf>) -> Self {
        Self {
            player: Player::new(dbs, db_dir, Delays::PHONE),
            touch: TouchInput::default(),
            window: None,
            cursor: (0.0, 0.0),
            mouse_touch: false,
            touchpads: HashMap::new(),
        }
    }

    fn sync(&mut self) {
        self.touch.sync(&mut self.player, [false; 2]);
    }

    /// Step the core if it is time to, and return when it next is.
    fn tick(&mut self) -> Instant {
        if self.player.is_due() {
            self.step();
        }
        self.player.next_frame
    }

    fn step(&mut self) {
        if self.player.visible {
            self.touch.check_long_press(&mut self.player);
        }
        self.player.step();
        self.sync();
        self.reveal();
    }

    /// Scroll to a picked release once it has something to show.
    fn reveal(&mut self) {
        if self.player.take_reveal() {
            self.player.ui.close_menu();
            self.touch.cancel(&mut self.player);
            self.sync();
            self.player.ui.close();
        }
    }

    /// Whether a key was for the app itself.
    fn ui_key(&mut self, physical: PhysicalKey, logical: &Key, down: bool, repeat: bool) -> bool {
        let ui = &self.player.ui;
        let is_covered = ui.has_menu() || ui.setup.is_some() || ui.has_settings();
        let turns_page = !is_covered && (!ui.is_open() || self.player.has_page());
        if is_back(physical, logical) && down && !repeat && turns_page {
            self.touch.cancel(&mut self.player);
        }
        self.player.ui_key(physical, logical, down, repeat)
    }

    fn key(&mut self, code: KeyCode, text: Option<char>, down: bool) {
        // The touchpad is over the keyboard, so typing drags fingers across it
        // and the lift of such a finger may never arrive. Drop the gesture and
        // everything it was waiting for rather than leave a cursor key down.
        self.touch.cancel(&mut self.player);
        self.player.key(code, text, down);
    }

    /// The left mouse button is a finger on the emulator. Whether `event` was
    /// that finger's.
    fn mouse_event(&mut self, event: &WindowEvent) -> bool {
        let (device_id, phase) = match event {
            WindowEvent::CursorMoved {
                device_id,
                position,
            } => {
                self.cursor = (position.x, position.y);
                (*device_id, TouchPhase::Moved)
            }
            WindowEvent::MouseInput {
                device_id,
                state,
                button: MouseButton::Left,
            } => match state {
                ElementState::Pressed => {
                    self.mouse_touch = !self.player.ui.takes_input();
                    (*device_id, TouchPhase::Started)
                }
                ElementState::Released => (*device_id, TouchPhase::Ended),
            },
            _ => return false,
        };
        if !self.mouse_touch {
            return false;
        }
        self.mouse_touch = phase != TouchPhase::Ended;
        self.touch.touch(&mut self.player, Touch {
            device_id,
            phase,
            location: self.cursor.into(),
            force: None,
            id: MOUSE_FINGER,
        });
        // A move still goes on to egui, which has to know where the mouse is.
        phase != TouchPhase::Moved
    }

    /// Whether `event` was for the picker rather than the emulator.
    fn ui_event(&mut self, event: &WindowEvent) -> bool {
        if let WindowEvent::KeyboardInput {
            event:
                KeyEvent {
                    physical_key,
                    logical_key,
                    state,
                    repeat,
                    ..
                },
            ..
        } = event
        {
            let down = *state == ElementState::Pressed;
            if self.ui_key(*physical_key, logical_key, down, *repeat) {
                return true;
            }
        }
        if let WindowEvent::Touch(t) = event {
            let Some(t) = self.touch.ui_touch(&mut self.player, t) else {
                return false;
            };
            if let Some(window) = self.window.as_mut() {
                window.egui_event(&WindowEvent::Touch(t));
            }
            return true;
        }
        // egui follows the mouse, and sees every release, whichever page it is on.
        let follow = matches!(
            event,
            WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseInput {
                    state: ElementState::Released,
                    ..
                }
        );
        if !self.player.ui.takes_input() && !follow {
            return false;
        }
        let input = matches!(
            event,
            WindowEvent::KeyboardInput { .. }
                | WindowEvent::CursorMoved { .. }
                | WindowEvent::CursorLeft { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::ModifiersChanged(_)
                | WindowEvent::Ime(_)
        );
        let mut event = event.clone();
        if let WindowEvent::KeyboardInput {
            device_id,
            event: key,
            ..
        } = &mut event
            && *device_id == DeviceId::dummy()
            && self.player.input.meta != 0
            && let Some(code) = letter_keycode(&key.logical_key)
            && let Some(c) = builtin_char(code, full_meta(self.player.input.meta))
        {
            key.logical_key = Key::Character(c.to_string().into());
            key.text = key.text.take().map(|_| c.to_string().into());
        }
        if let Some(window) = self.window.as_mut() {
            window.egui_event(&event);
        }
        input
    }

    fn draw_window(&mut self) {
        let (Some(gfx), Some(window)) = (self.player.gfx.as_mut(), self.window.as_mut()) else {
            return;
        };
        gfx.scale = window.window.scale_factor();
        gfx.safe_area = window.safe_area();
        gfx.set_ui_scale(&self.player.ui.ctx);
        let input = window.egui_input();
        let Some((frame, output, requests)) = self.player.run_ui(input, &mut ()) else {
            return;
        };
        let (Some(gfx), Some(window)) = (self.player.gfx.as_mut(), self.window.as_mut()) else {
            return;
        };
        window
            .egui_state
            .handle_platform_output(&window.window, output);
        let stars = frame.stars > 0.0;
        let drawn = Instant::now();
        // Paced by the display; `step` starts it again if not shown.
        self.player.redraw |= window.render(gfx, frame) && stars;
        if let Some(perf) = self.player.perf.as_mut() {
            perf.render.add(drawn.elapsed());
        }
        for request in requests {
            self.player.ui_request(request);
        }
    }

    fn request_redraw(&mut self) {
        if let Some(window) = self.window.as_ref()
            && std::mem::take(&mut self.player.redraw)
        {
            window.window.request_redraw();
        }
    }
}

fn quit(event_loop: &ActiveEventLoop) {
    #[cfg(target_os = "android")]
    mini_player::web::quit();
    // winit ignores an exit on iOS.
    if cfg!(target_os = "ios") {
        std::process::exit(0);
    }
    event_loop.exit();
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.player.visible = true;
        if let (Some(gfx), Some(window)) = (self.player.gfx.as_mut(), self.window.as_mut()) {
            match window.resume(gfx) {
                Ok(()) if self.player.audio.failed() => {
                    self.player.audio.deactivate();
                    self.player.audio.activate();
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
            .and_then(|window| AppWindow::new(Arc::new(window), &self.player.ui.ctx))
        {
            Ok((window, gfx)) => {
                self.window = Some(window);
                self.player.gfx = Some(gfx);
                self.player.audio.activate();
                #[cfg(target_os = "ios")]
                keep_screen_on();
            }
            Err(e) => {
                eprintln!("Could not open a window: {e:#}");
                event_loop.exit();
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.touch.cancel(&mut self.player);
        self.sync();
        self.player.visible = false;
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
            self.sync();
            if std::mem::take(&mut self.touch.quit) {
                quit(event_loop);
            }
            self.player.redraw();
            self.request_redraw();
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(gfx), Some(window)) = (self.player.gfx.as_mut(), self.window.as_mut()) {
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
            WindowEvent::Touch(touch) => self.touch.touch(&mut self.player, touch),
            WindowEvent::Focused(false) => {
                self.player.input.meta = 0;
                self.touch.cancel(&mut self.player);
            }
            WindowEvent::RedrawRequested => self.draw_window(),
            _ => {}
        }
        self.sync();
        // The system may have hidden it meanwhile.
        if std::mem::take(&mut self.touch.ask_ime)
            && MOBILE
            && let Some(window) = self.window.as_ref()
        {
            window.window.set_ime_allowed(true);
        }
        self.request_redraw();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let next = self.tick();
        self.request_redraw();
        event_loop.set_control_flow(ControlFlow::WaitUntil(next));
    }
}

#[cfg(test)]
#[path = "tests/window_tests.rs"]
mod tests;
