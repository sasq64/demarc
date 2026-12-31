//! The VR app in a window, for trying it without a headset: the head flies
//! around, and points with what is in the middle of the view.

use std::collections::HashSet;

use glam::Mat4;
use wgpu::util::DeviceExt;
use winit::event::{DeviceEvent, MouseScrollDelta};
use winit::event_loop::EventLoop;
use winit::keyboard::ModifiersState;
use winit::window::CursorGrabMode;

use super::*;

const SIZE: (u32, u32) = (1280, 800);
/// Half of the view's height, as a tangent.
const TAN_UP: f32 = 0.7;
/// In metres a second, and how many times that with Shift.
const FLY_SPEED: f32 = 0.6;
const FAST: f32 = 4.0;
/// Radians for each unit the mouse moves.
const LOOK_SPEED: f32 = 0.0015;
const MAX_PITCH: f32 = 1.55;
/// How far the stick is pushed, for how long, by a notch of the wheel.
const NOTCH: f32 = 0.08;
const CROSS_PIXELS: f32 = 22.0;
/// The real room.
const REAL: wgpu::Color = wgpu::Color {
    r: 0.1,
    g: 0.11,
    b: 0.12,
    a: 1.0,
};
/// Keeps the picture sharp from the side.
const ANISOTROPY: u16 = 4;

const FLY_KEYS: [KeyCode; 8] = [
    KeyCode::KeyW,
    KeyCode::KeyS,
    KeyCode::KeyA,
    KeyCode::KeyD,
    KeyCode::KeyQ,
    KeyCode::KeyE,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
];

/// The left and the right button of the mouse in the room, while it is held.
/// Where the hand is, as the head has it.
const PALM: Vec3 = Vec3::new(0.12, -0.12, -0.25);
const CLICK_KEYS: [KeyCode; 2] = [KeyCode::KeyZ, KeyCode::KeyX];

pub(super) struct Device {
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    /// Pixels of the window.
    pub(super) size: (u32, u32),
}

impl Device {
    /// The window's is as the default is on the headset.
    pub(super) fn eye_size(&self, percent: i32) -> (u32, u32) {
        let usual = crate::settings::Settings::default().resolution as u32;
        let side = |pixels: u32| (pixels * percent as u32 / usual).max(1);
        (side(self.size.0), side(self.size.1))
    }

    pub(super) fn has_passthrough(&self) -> bool {
        true
    }
}

/// What a layer shows.
pub(super) struct Target {
    image: wgpu::TextureView,
    /// Each mip level.
    views: Vec<wgpu::TextureView>,
    pub(super) size: (u32, u32),
}

impl Target {
    pub(super) fn new(device: &Device, size: (u32, u32)) -> Result<Self> {
        Self::with_levels(device, size, 1)
    }

    pub(super) fn with_levels(device: &Device, size: (u32, u32), levels: u32) -> Result<Self> {
        let texture = device.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = |level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        Ok(Self {
            image: texture.create_view(&Default::default()),
            views: (0..levels).map(view).collect(),
            size,
        })
    }

    /// The sampler of `Layers` does.
    pub(super) fn set_trilinear(&self, _device: &Device) -> Result<()> {
        Ok(())
    }

    pub(super) fn draw(&mut self, draw: impl FnOnce(&wgpu::TextureView)) -> Result<()> {
        self.draw_levels(|views| draw(&views[0]))
    }

    pub(super) fn draw_levels(&mut self, draw: impl FnOnce(&[wgpu::TextureView])) -> Result<()> {
        draw(&self.views);
        Ok(())
    }
}

/// Does what the headset's compositor does.
struct Layers {
    pipeline: wgpu::RenderPipeline,
    cross: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

impl Layers {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("layer"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("layers"),
            source: wgpu::ShaderSource::Wgsl(include_str!("layers.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("layers"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                // A layer is seen from the front only.
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    front_face: wgpu::FrontFace::Cw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            pipeline: pipeline("fragment"),
            cross: pipeline("fragment_cross"),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("layers"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: ANISOTROPY,
                ..Default::default()
            }),
            layout,
        }
    }

    /// Draw the first `size` pixels of `target`, as `matrix` places a square.
    fn draw(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass,
        matrix: Mat4,
        target: &Target,
        size: (u32, u32),
    ) {
        let part = [
            size.0 as f32 / target.size.0 as f32,
            size.1 as f32 / target.size.1 as f32,
            0.0,
            0.0,
        ];
        let values = matrix.to_cols_array().into_iter().chain(part);
        let uniforms = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("layer"),
            contents: &values.flat_map(f32::to_ne_bytes).collect::<Vec<_>>(),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("layer"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&target.image),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..4, 0..1);
    }
}

fn panel_matrix(panel: &Panel) -> Mat4 {
    Mat4::from_scale_rotation_translation(panel.size.extend(1.0), panel.rotation, panel.center)
}

/// What the keyboard and the mouse do to the head and its hand.
#[derive(Default)]
struct Flight {
    position: Vec3,
    yaw: f32,
    pitch: f32,
    held: HashSet<KeyCode>,
    select: bool,
    grip: bool,
    stick: Vec2,
    /// Whole notches of the wheel, and what is not one yet.
    notches: f32,
    wheel: f32,
    back: bool,
    summon: bool,
}

impl Flight {
    fn look(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * LOOK_SPEED;
        self.pitch = (self.pitch - dy * LOOK_SPEED).clamp(-MAX_PITCH, MAX_PITCH);
    }

    fn head(&self) -> Pose {
        Pose {
            position: self.position,
            rotation: Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch),
            scale: 1.0,
        }
    }

    fn fast(&self) -> bool {
        self.held.contains(&KeyCode::ShiftLeft) || self.held.contains(&KeyCode::ShiftRight)
    }

    fn turn_wheel(&mut self, by: f32) {
        self.wheel += by;
        let whole = self.wheel.trunc();
        self.wheel -= whole;
        if self.fast() {
            self.stick.x += whole * NOTCH;
        } else {
            self.stick.y += whole * NOTCH;
            self.notches += whole;
        }
    }

    /// Move on by `seconds`, and take what was done since the last time.
    fn actions(&mut self, seconds: f32) -> Actions {
        let axis = |more, less| {
            self.held.contains(&more) as i32 as f32 - self.held.contains(&less) as i32 as f32
        };
        let along = Vec3::new(
            axis(KeyCode::KeyD, KeyCode::KeyA),
            0.0,
            axis(KeyCode::KeyS, KeyCode::KeyW),
        );
        let up = Vec3::Y * axis(KeyCode::KeyE, KeyCode::KeyQ);
        let dir = (self.head().rotation * along + up).normalize_or_zero();
        let speed = FLY_SPEED * if self.fast() { FAST } else { 1.0 };
        self.position += dir * speed * seconds;
        let head = self.head();
        let hand = Hand {
            aim: Some(head),
            palm: Some(head.at(PALM)),
            joints: None,
            select: self.select,
            grip: self.grip,
            tracked: true,
            clicks: CLICK_KEYS.map(|key| self.held.contains(&key)),
            stick: std::mem::take(&mut self.stick) / seconds.max(1e-3),
            notches: std::mem::take(&mut self.notches),
            tip: None,
            ..Hand::default()
        };
        Actions {
            hands: [hand, Hand::default()],
            head: Some(head),
            back: std::mem::take(&mut self.back),
            summon: std::mem::take(&mut self.summon),
            seconds,
        }
    }

    fn let_go(&mut self) {
        self.held.clear();
        self.select = false;
        self.grip = false;
    }
}

/// All but the window.
struct World<'a> {
    app: &'a mut VrApp,
    device: Device,
    room: Room,
    crt: Crt,
    layers: Layers,
    controls: Controls,
    input: Input,
    flight: Flight,
    /// Where the flight's space is, as `Controls::seat` has it.
    seat: Pose,
    pace: Pace,
    sound: sound::Sound,
    modifiers: egui::Modifiers,
    /// The picture shows in the next frame, see `Settings::black_frames`.
    lit: bool,
    began: Instant,
    last: Instant,
}

impl<'a> World<'a> {
    /// To draw on views that have `format`.
    fn new(app: &'a mut VrApp, device: Device, format: wgpu::TextureFormat) -> Result<Self> {
        let room = Room::new(&device)?;
        let gfx = Gfx::new(
            device.device.clone(),
            device.queue.clone(),
            FORMAT,
            UI_PIXELS,
            UI_SCALE,
        );
        let crt = Crt::new(&device, &gfx);
        app.player.gfx = Some(gfx);
        app.player.visible = true;
        let seat = room.seat();
        let flight = Flight { position: Pose::IDENTITY.within(&seat).position, ..Default::default() };
        Ok(Self {
            app,
            layers: Layers::new(&device.device, format),
            device,
            room,
            crt,
            controls: Controls::default(),
            input: Input::new(),
            flight,
            seat,
            pace: Pace::default(),
            sound: Default::default(),
            modifiers: Default::default(),
            lit: true,
            began: Instant::now(),
            last: Instant::now(),
        })
    }

    fn resize(&mut self, size: (u32, u32)) -> Result<()> {
        self.device.size = size;
        self.room.renderer.resize(&self.device)
    }

    fn key(&mut self, event: &KeyEvent) {
        let down = event.state == ElementState::Pressed;
        let code = match event.physical_key {
            PhysicalKey::Code(code) => Some(code),
            PhysicalKey::Unidentified(_) => None,
        };
        if let Some(code) = code {
            if !down && self.flight.held.remove(&code) {
                return;
            }
            if code == KeyCode::Tab {
                if down && !event.repeat {
                    self.app.player.ui.soft_keyboard ^= true;
                    self.app.player.redraw();
                    self.flight.held.clear();
                }
                return;
            }
            let typing = self.app.player.ui.soft_keyboard || self.modifiers.ctrl || self.modifiers.alt;
            if !typing && down {
                match code {
                    code if FLY_KEYS.contains(&code)
                        || (self.controls.has_mouse(&self.room)
                            || self.controls.is_carrying()
                            || self.controls.plays)
                            && CLICK_KEYS.contains(&code) =>
                    {
                        self.flight.held.insert(code);
                        return;
                    }
                    KeyCode::KeyB => {
                        self.flight.back |= !event.repeat;
                        return;
                    }
                    KeyCode::KeyF => {
                        self.flight.summon |= !event.repeat;
                        return;
                    }
                    _ => {}
                }
            }
        }
        let text = event.text.as_ref().and_then(|text| text.chars().next());
        let text = text.filter(|c| !c.is_control());
        self.input.press(
            self.app,
            code,
            &event.logical_key,
            text,
            self.modifiers,
            down,
            event.repeat,
        );
    }

    /// Draw what the display shows for `period` on `view`.
    fn frame(&mut self, view: &wgpu::TextureView, period: Duration) -> Result<()> {
        let now = Instant::now();
        let seconds = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        let actions = self.flight.actions(seconds);
        let head = actions.head.unwrap_or(Pose::IDENTITY);
        let Self {
            app, device, room, ..
        } = self;
        if room.place.is_none() {
            room.forget_places();
            if room.mixed {
                room.first_place(head);
            } else {
                room.place = Some(Pose::IDENTITY);
                room.tidy();
            }
        }
        let aspect = device.size.0 as f32 / device.size.1 as f32;
        self.controls.view = Some(Vec2::new(TAN_UP * aspect, TAN_UP));
        let pointers = app.controls(room, &mut self.controls, &mut self.input, &actions);
        self.flight.yaw += std::mem::take(&mut self.controls.turn);
        if let Some(seat) = self.controls.seat.take() {
            let by = self.seat.within(&seat);
            self.flight.position = by.at(self.flight.position);
            self.flight.yaw += by.rotation.to_euler(glam::EulerRot::YXZ).0;
            self.seat = seat;
        }
        self.sound.update(&app.player.audio, room.heard(Some(head)), room.shapes.is_hall());
        let place = room.place.unwrap_or(Pose::IDENTITY);
        app.player.redraw |= room.pick_level(&head);

        let tan = [-TAN_UP * aspect, TAN_UP * aspect, TAN_UP, -TAN_UP];
        let eye = render::View {
            position: head.position,
            rotation: head.rotation,
            tan,
        };
        room.draw(device, &[eye], &place, self.controls.joints, self.lit)?;

        let matrix = scene::view_projection(head.position, head.rotation, tan, render::NEAR);
        let clear = if room.mixed { REAL } else { wgpu::Color::BLACK };
        let gpu = &device.device;
        let mut encoder = gpu.create_command_encoder(&Default::default());
        {
            let mut pass = begin_pass(&mut encoder, view, clear);
            let layers = &self.layers;
            pass.set_pipeline(&layers.pipeline);
            for (screen, panel) in room.screens(&place) {
                let (target, size) = match screen {
                    Screen::Emulator => (&room.emulator_target, room.picture_size),
                    Screen::Ui => (&room.ui_target, room.ui_size()),
                    Screen::Window => match &room.floating {
                        Some(window) => (&window.target, window.target.size),
                        None => continue,
                    },
                };
                layers.draw(gpu, &mut pass, matrix * panel_matrix(&panel), target, size);
            }
            let full = Mat4::from_scale(Vec3::new(2.0, 2.0, 1.0));
            if let Some(target) = room.renderer.targets().next() {
                layers.draw(gpu, &mut pass, full, target, target.size);
            }
            let icons = || pointers.iter().filter_map(|pointer| Some((pointer.to, pointer.icon?)));
            for (to, icon) in icons() {
                let (panel, target) = (Icon::panel(to, head.position), room.icons.target(icon));
                layers.draw(gpu, &mut pass, matrix * panel_matrix(&panel), target, target.size);
            }
            if icons().next().is_none() {
                pass.set_pipeline(&layers.cross);
                let (w, h) = device.size;
                let size = Vec3::new(CROSS_PIXELS / w as f32, CROSS_PIXELS / h as f32, 0.5) * 2.0;
                let target = &room.ui_target;
                layers.draw(gpu, &mut pass, Mat4::from_scale(size), target, target.size);
            }
        }
        device.queue.submit([encoder.finish()]);

        let time = self.began.elapsed().as_nanos() as i64;
        self.lit = app.advance(&mut self.pace, time, period.as_nanos() as i64);
        let mixed = room.mixed;
        app.refresh_room(device, room, &mut self.controls, &self.crt, &mut self.input)?;
        if room.mixed != mixed {
            room.place = None;
        }
        Ok(())
    }
}

struct Open<'a> {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    world: World<'a>,
    /// The mouse looks around.
    captured: bool,
}

impl<'a> Open<'a> {
    fn new(event_loop: &ActiveEventLoop, app: &'a mut VrApp) -> Result<Self> {
        let attrs = Window::default_attributes()
            .with_title("demarc VR")
            .with_inner_size(PhysicalSize::new(SIZE.0, SIZE.1));
        let window = Arc::new(event_loop.create_window(attrs)?);
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env()
                .with_display_handle(Box::new(window.clone())),
        );
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let (device, queue) = open_device(&adapter)?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .context("the GPU cannot draw on the window")?;
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(format) = formats.iter().find(|f| f.is_srgb()) {
            config.format = *format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        let device = Device {
            device,
            queue,
            size: (config.width, config.height),
        };
        let world = World::new(app, device, config.format)?;
        world.app.player.audio.activate();
        window.request_redraw();
        Ok(Self {
            window,
            surface,
            config,
            world,
            captured: false,
        })
    }

    fn capture(&mut self, capture: bool) {
        let grabbed = capture
            && self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
                .map_err(|e| tracing::warn!("mouse: {e}"))
                .is_ok();
        if !grabbed {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            self.world.flight.let_go();
        }
        self.window.set_cursor_visible(!grabbed);
        self.captured = grabbed;
    }

    fn resize(&mut self, size: PhysicalSize<u32>) -> Result<()> {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        self.surface
            .configure(&self.world.device.device, &self.config);
        self.world.resize((self.config.width, self.config.height))
    }

    fn draw(&mut self) -> Result<()> {
        use wgpu::CurrentSurfaceTexture as Acquired;
        let frame = match self.surface.get_current_texture() {
            Acquired::Success(frame) | Acquired::Suboptimal(frame) => frame,
            Acquired::Timeout | Acquired::Occluded => return Ok(()),
            _ => {
                self.surface
                    .configure(&self.world.device.device, &self.config);
                return Ok(());
            }
        };
        let rate = self
            .window
            .current_monitor()
            .and_then(|monitor| monitor.refresh_rate_millihertz())
            .unwrap_or(60_000);
        let period = Duration::from_secs_f64(1000.0 / rate as f64);
        let view = frame.texture.create_view(&Default::default());
        self.world.frame(&view, period)?;
        self.window.pre_present_notify();
        self.world.device.queue.present(frame);
        Ok(())
    }

    fn event(&mut self, event: WindowEvent) -> Result<()> {
        match event {
            WindowEvent::Resized(size) => self.resize(size)?,
            WindowEvent::RedrawRequested => {
                self.draw()?;
                self.window.request_redraw();
            }
            WindowEvent::Focused(false) => self.capture(false),
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.world.modifiers = egui::Modifiers {
                    alt: state.contains(ModifiersState::ALT),
                    ctrl: state.contains(ModifiersState::CONTROL),
                    shift: state.contains(ModifiersState::SHIFT),
                    mac_cmd: false,
                    command: state.contains(ModifiersState::CONTROL),
                };
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if self.captured && event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                    self.capture(false);
                } else {
                    self.world.key(&event);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                if !self.captured {
                    if down {
                        self.capture(true);
                    }
                    return Ok(());
                }
                let flight = &mut self.world.flight;
                match button {
                    MouseButton::Left => flight.select = down,
                    MouseButton::Right => flight.grip = down,
                    MouseButton::Middle => flight.summon |= down,
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } if self.captured => {
                let notches = match delta {
                    MouseScrollDelta::LineDelta(x, y) => x + y,
                    MouseScrollDelta::PixelDelta(by) => (by.x + by.y) as f32 / 40.0,
                };
                self.world.flight.turn_wheel(notches);
            }
            _ => {}
        }
        Ok(())
    }
}

fn open_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue)> {
    Ok(pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("vr"),
            required_features: adapter.features()
                & (wgpu::Features::TEXTURE_COMPRESSION_ASTC
                    | wgpu::Features::SHADER_F16
                    | wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        },
    ))?)
}

struct Desktop<'a> {
    /// Until there is a window.
    app: Option<&'a mut VrApp>,
    open: Option<Open<'a>>,
    result: Result<()>,
}

impl ApplicationHandler for Desktop<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(app) = self.app.take() else {
            return;
        };
        match Open::new(event_loop, app) {
            Ok(open) => self.open = Some(open),
            Err(e) => {
                self.result = Err(e);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else {
            return;
        };
        let close = event == WindowEvent::CloseRequested;
        if self.result.is_ok() {
            self.result = open.event(event);
        }
        if close || self.result.is_err() || open.world.app.touch.quit {
            event_loop.exit();
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (x, y) } = event
            && let Some(open) = &mut self.open
            && open.captured
        {
            open.world.flight.look(x as f32, y as f32);
        }
    }
}

/// Run `app` in a window until it is closed.
pub fn run(app: &mut VrApp) -> Result<()> {
    crate::places::create(&crate::paths::local_dir());
    let mut desktop = Desktop {
        app: Some(app),
        open: None,
        result: Ok(()),
    };
    EventLoop::new()?.run_app(&mut desktop)?;
    desktop.result
}

#[cfg(test)]
#[path = "../../../tests/desktop_tests.rs"]
mod tests;
