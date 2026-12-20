//! The app in VR: a room with a hole for the screen, over a layer with the
//! emulator's picture, which the compositor samples at the display's rate. The
//! UI is a layer on top. See `docs/QUEST.md`.

use glam::{Quat, Vec2, Vec3};
use openxr as xr;
use winit::platform::android::activity::{AndroidApp, InputStatus, MainEvent, PollEvent};

use super::panel::{Panel, beam, inside};
use super::*;
use device::{Device, FORMAT, Target};
use input::Input;
use render::Renderer;

mod device;
mod input;
mod render;

const EMULATOR_PIXELS: (u32, u32) = (1280, 960);

const UI_PIXELS: (u32, u32) = (1536, 960);
const UI_SCALE: f64 = 1.5;
/// Beside the monitor, above the table.
const UI_CENTER: Vec3 = Vec3::new(0.82, -0.05, -0.85);
const UI_SIZE: Vec2 = Vec2::new(0.8, 0.5);

const DOT_PIXELS: (u32, u32) = (64, 64);
const DOT_SIZE: f32 = 0.02;
const BEAM_WIDTH: f32 = 0.006;
/// How long the beam is when it points at nothing.
const BEAM_LENGTH: f32 = 1.0;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Emulator,
    Ui,
}

struct Hand {
    path: xr::Path,
    aim: xr::Space,
    /// The trigger was down last time.
    down: bool,
}

struct Controls {
    set: xr::ActionSet,
    select: xr::Action<bool>,
    back: xr::Action<bool>,
    hands: [Hand; 2],
    /// Which of `hands` points: the one whose trigger was last pulled.
    active: usize,
    /// The panel the trigger was pulled on, until it is let go.
    held: Option<Screen>,
    /// Where that finger is, in the UI's pixels.
    pos: (f64, f64),
}

/// Where the active controller points.
struct Pointer {
    from: Vec3,
    to: Vec3,
    on: Option<(Screen, Vec2)>,
}

impl Controls {
    fn new(xr: &Device) -> Result<Self> {
        let instance = &xr.instance;
        let left = instance.string_to_path("/user/hand/left")?;
        let right = instance.string_to_path("/user/hand/right")?;
        let set = instance.create_action_set("main", "Main", 0)?;
        let aim = set.create_action::<xr::Posef>("aim", "Point", &[left, right])?;
        let select = set.create_action::<bool>("select", "Select", &[left, right])?;
        let back = set.create_action::<bool>("back", "Back", &[])?;
        let path = |path| instance.string_to_path(path);
        instance.suggest_interaction_profile_bindings(
            path("/interaction_profiles/oculus/touch_controller")?,
            &[
                xr::Binding::new(&aim, path("/user/hand/left/input/aim/pose")?),
                xr::Binding::new(&aim, path("/user/hand/right/input/aim/pose")?),
                xr::Binding::new(&select, path("/user/hand/left/input/trigger/value")?),
                xr::Binding::new(&select, path("/user/hand/right/input/trigger/value")?),
                xr::Binding::new(&back, path("/user/hand/left/input/y/click")?),
                xr::Binding::new(&back, path("/user/hand/right/input/b/click")?),
            ],
        )?;
        xr.session.attach_action_sets(&[&set])?;
        let hand = |path| -> Result<Hand> {
            Ok(Hand {
                path,
                aim: aim.create_space(&xr.session, path, xr::Posef::IDENTITY)?,
                down: false,
            })
        };
        Ok(Self {
            hands: [hand(right)?, hand(left)?],
            set,
            select,
            back,
            active: 0,
            held: None,
            pos: (0.0, 0.0),
        })
    }
}

struct Room {
    /// What the panels are placed in.
    space: xr::Space,
    head: xr::Space,
    emulator: Panel,
    ui: Panel,
    emulator_target: Target,
    ui_target: Target,
    dot_target: Target,
    /// The part of `emulator_target` with the picture on it.
    picture: Option<(f32, f32, f32, f32)>,
    renderer: Renderer,
}

impl Room {
    fn new(xr: &Device) -> Result<Self> {
        // `adb shell setprop debug.minimarc.headlock 1` keeps the panels in
        // front of a headset that lies on the desk.
        let headlock = std::process::Command::new("getprop")
            .arg("debug.minimarc.headlock")
            .output()
            .is_ok_and(|out| out.stdout.starts_with(b"1"));
        let space = |kind| xr.session.create_reference_space(kind, xr::Posef::IDENTITY);
        let mut dot_target = Target::new(xr, DOT_PIXELS)?;
        draw_dot(xr, &mut dot_target)?;
        Ok(Self {
            space: space(if headlock {
                xr::ReferenceSpaceType::VIEW
            } else {
                xr::ReferenceSpaceType::LOCAL
            })?,
            head: space(xr::ReferenceSpaceType::VIEW)?,
            emulator: Panel {
                center: scene::SCREEN_CENTER,
                rotation: Quat::IDENTITY,
                size: scene::SCREEN_SIZE,
            },
            ui: Panel::facing_eyes(UI_CENTER, UI_SIZE),
            emulator_target: Target::new(xr, EMULATOR_PIXELS)?,
            ui_target: Target::new(xr, UI_PIXELS)?,
            dot_target,
            picture: None,
            renderer: Renderer::new(xr)?,
        })
    }

    fn locate(&self, space: &xr::Space, time: xr::Time) -> Result<Option<(Vec3, Quat)>> {
        let location = space.locate(&self.space, time)?;
        let valid =
            xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID;
        let (p, q) = (location.pose.position, location.pose.orientation);
        Ok(location.location_flags.contains(valid).then(|| {
            (
                Vec3::new(p.x, p.y, p.z),
                Quat::from_xyzw(q.x, q.y, q.z, q.w),
            )
        }))
    }

    fn panel(&self, screen: Screen) -> &Panel {
        match screen {
            Screen::Emulator => &self.emulator,
            Screen::Ui => &self.ui,
        }
    }

    fn layer<'a>(
        &'a self,
        panel: &Panel,
        target: &'a Target,
        rect: (f32, f32, f32, f32),
    ) -> xr::CompositionLayerQuad<'a, xr::Vulkan> {
        let (p, q) = (panel.center, panel.rotation);
        xr::CompositionLayerQuad::new()
            .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
            .space(&self.space)
            .eye_visibility(xr::EyeVisibility::BOTH)
            .sub_image(sub_image(target, rect))
            .pose(xr::Posef {
                orientation: xr::Quaternionf {
                    x: q.x,
                    y: q.y,
                    z: q.z,
                    w: q.w,
                },
                position: xr::Vector3f {
                    x: p.x,
                    y: p.y,
                    z: p.z,
                },
            })
            .size(xr::Extent2Df {
                width: panel.size.x,
                height: panel.size.y,
            })
    }
}

fn sub_image(
    target: &Target,
    (x, y, w, h): (f32, f32, f32, f32),
) -> xr::SwapchainSubImage<'_, xr::Vulkan> {
    xr::SwapchainSubImage::new()
        .swapchain(&target.swapchain)
        .image_rect(xr::Rect2Di {
            offset: xr::Offset2Di {
                x: x as i32,
                y: y as i32,
            },
            extent: xr::Extent2Di {
                width: w as i32,
                height: h as i32,
            },
        })
}

fn full(target: &Target) -> (f32, f32, f32, f32) {
    (0.0, 0.0, target.size.0 as f32, target.size.1 as f32)
}

fn draw_dot(xr: &Device, target: &mut Target) -> Result<()> {
    let shader = xr
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dot"),
            source: wgpu::ShaderSource::Wgsl(include_str!("xr/dot.wgsl").into()),
        });
    let pipeline = xr
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dot"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                targets: &[Some(FORMAT.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
    target.draw(|view| {
        let mut encoder = xr.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin_pass(&mut encoder, view, wgpu::Color::TRANSPARENT);
            pass.set_pipeline(&pipeline);
            pass.draw(0..3, 0..1);
        }
        xr.queue.submit([encoder.finish()]);
    })
}

impl App {
    /// Draw the UI and the emulator, each on its own target.
    fn draw_room(&mut self, room: &mut Room, input: &mut Input) -> Result<()> {
        let Some(gfx) = self.gfx.as_ref() else {
            return Ok(());
        };
        gfx.set_ui_scale(&self.ui.ctx);
        let raw = input.take(&self.ui.ctx, gfx);
        let Some((frame, _, picked)) = self.run_ui(raw) else {
            return Ok(());
        };
        let Some(gfx) = self.gfx.as_mut() else {
            return Ok(());
        };
        let drawn = Instant::now();
        gfx.render(frame, |gfx, ui| -> Result<()> {
            room.ui_target.draw(|view| {
                let mut encoder = gfx.device.create_command_encoder(&Default::default());
                let extra = gfx.update_ui(ui, &mut encoder);
                {
                    let mut pass = begin_pass(&mut encoder, view, wgpu::Color::TRANSPARENT);
                    gfx.draw_ui(&mut pass, ui);
                }
                gfx.queue
                    .submit(extra.into_iter().chain([encoder.finish()]));
            })?;
            room.picture = None;
            let mut patches = scene::Patches::default();
            if gfx.has_frame {
                let (rect, crop) = gfx.frame_rect(room.emulator_target.size, 0.0, 0.0);
                room.emulator_target.draw(|view| {
                    let mut encoder = gfx.device.create_command_encoder(&Default::default());
                    {
                        let mut pass = begin_pass(&mut encoder, view, wgpu::Color::BLACK);
                        gfx.draw_frame(&mut pass, rect, crop);
                    }
                    gfx.queue.submit([encoder.finish()]);
                })?;
                let size = room.emulator_target.size;
                let part = Vec2::new(rect.2 / size.0 as f32, rect.3 / size.1 as f32);
                room.emulator.size = scene::SCREEN_SIZE * part;
                room.picture = Some(rect);
                if let Some(colors) = &gfx.colors {
                    patches = colors.patches(size, rect, crop);
                }
            }
            room.renderer.set_light(&gfx.queue, &patches);
            Ok(())
        })?;
        if let Some(perf) = self.perf.as_mut() {
            perf.render.add(drawn.elapsed());
        }
        self.ui_requests(picked);
        Ok(())
    }

    /// Back, as the keyboard's Escape.
    fn xr_back(&mut self) {
        let escape = PhysicalKey::Code(KeyCode::Escape);
        self.ui_key(escape, &Key::Named(NamedKey::Escape), true, false);
        self.redraw();
    }

    fn xr_touch(&mut self, input: &mut Input, phase: TouchPhase, pos: (f64, f64)) {
        let touch = Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: pos.into(),
            force: None,
            id: 0,
        };
        match self.ui_touch(&touch) {
            Some(touch) => input.touch(&self.ui.ctx, &touch),
            None => self.touch(touch),
        }
        self.redraw();
    }

    /// Where on the UI a point on `screen` is, in pixels. The emulator's
    /// touches stay off the key bar, which is not drawn there.
    fn xr_pos(&self, screen: Screen, uv: Vec2) -> (f64, f64) {
        let height = match screen {
            Screen::Ui => UI_PIXELS.1 as f32,
            Screen::Emulator => {
                UI_PIXELS.1 as f32 - self.ui.key_bar_height() * self.ui.ctx.pixels_per_point()
            }
        };
        ((uv.x * UI_PIXELS.0 as f32) as f64, (uv.y * height) as f64)
    }

    /// Turn what the controllers do into touches.
    fn controls(
        &mut self,
        xr: &Device,
        room: &Room,
        controls: &mut Controls,
        input: &mut Input,
        time: xr::Time,
    ) -> Result<Option<Pointer>> {
        xr.session.sync_actions(&[(&controls.set).into()])?;
        let back = controls.back.state(&xr.session, xr::Path::NULL)?;
        if back.changed_since_last_sync && back.current_state {
            self.xr_back();
        }
        let mut pulled = false;
        for (i, hand) in controls.hands.iter_mut().enumerate() {
            let down = controls.select.state(&xr.session, hand.path)?.current_state;
            if down && !hand.down && controls.held.is_none() && !pulled {
                controls.active = i;
                pulled = true;
            }
            hand.down = down;
        }
        let hand = &controls.hands[controls.active];
        let Some((from, rotation)) = room.locate(&hand.aim, time)? else {
            if controls.held.take().is_some() {
                self.xr_touch(input, TouchPhase::Cancelled, controls.pos);
            }
            return Ok(None);
        };
        let dir = rotation * Vec3::NEG_Z;
        let hit = |screen| {
            let (distance, uv) = room.panel(screen).hit(from, dir)?;
            Some((screen, distance, uv))
        };
        let on = match controls.held {
            Some(screen) => hit(screen),
            None => [
                hit(Screen::Ui),
                hit(Screen::Emulator).filter(|_| room.picture.is_some()),
            ]
            .into_iter()
            .flatten()
            .filter(|(_, _, uv)| inside(*uv))
            .min_by(|a, b| a.1.total_cmp(&b.1)),
        };
        let pos = on.map_or(controls.pos, |(screen, _, uv)| self.xr_pos(screen, uv));
        if controls.held.is_some() {
            if !hand.down {
                controls.held = None;
                self.xr_touch(input, TouchPhase::Ended, pos);
            } else if pos != controls.pos {
                self.xr_touch(input, TouchPhase::Moved, pos);
            }
        } else if let Some((screen, _, _)) = on
            && pulled
        {
            if screen == Screen::Emulator && self.ui.takes_input() {
                self.xr_back();
            } else {
                controls.held = Some(screen);
                self.xr_touch(input, TouchPhase::Started, pos);
            }
        }
        controls.pos = pos;
        Ok(Some(Pointer {
            from,
            to: from + dir * on.map_or(BEAM_LENGTH, |(_, distance, _)| distance),
            on: on.map(|(screen, _, uv)| (screen, uv)),
        }))
    }
}

/// Run `app` in the headset until it is closed.
pub(super) fn run(android: &AndroidApp, app: &mut App) -> Result<()> {
    let mut xr = device::open(android)?;
    let mut room = Room::new(&xr)?;
    let mut controls = Controls::new(&xr)?;
    let mut input = Input::new();
    app.gfx = Some(Gfx::new(
        xr.device.clone(),
        xr.queue.clone(),
        FORMAT,
        UI_PIXELS,
        UI_SCALE,
    ));
    app.audio.activate();

    let mut events = xr::EventDataBuffer::new();
    // Between the session's begin and end, when there are frames to wait for.
    let mut running = false;
    let mut closed = false;
    loop {
        let mut timeout = if running {
            Duration::ZERO
        } else {
            app.next_frame.saturating_duration_since(Instant::now())
        };
        let mut more = true;
        let mut keys = false;
        while more {
            android.poll_events(Some(timeout), |event| match event {
                PollEvent::Timeout => more = false,
                PollEvent::Main(MainEvent::InputAvailable) => keys = true,
                PollEvent::Main(MainEvent::Destroy) => closed = true,
                _ => {}
            });
            timeout = Duration::ZERO;
        }
        if keys && let Ok(mut iter) = android.input_events_iter() {
            while iter.next(|event| input.event(android, app, event)) {}
        }
        while let Some(event) = xr.instance.poll_event(&mut events)? {
            let xr::Event::SessionStateChanged(event) = event else {
                continue;
            };
            info!("XR session: {:?}", event.state());
            match event.state() {
                xr::SessionState::READY => {
                    xr.session
                        .begin(xr::ViewConfigurationType::PRIMARY_STEREO)?;
                    running = true;
                }
                xr::SessionState::STOPPING => {
                    xr.session.end()?;
                    running = false;
                    controls.held = None;
                    app.cancel_touch();
                }
                xr::SessionState::EXITING | xr::SessionState::LOSS_PENDING => closed = true,
                _ => {}
            }
        }
        if closed {
            return Ok(());
        }
        app.visible = running;
        app.tick();
        if app.quit {
            crate::web::quit();
            return Ok(());
        }
        if !running {
            continue;
        }

        let state = xr.waiter.wait()?;
        let time = state.predicted_display_time;
        xr.stream.begin()?;
        if !state.should_render {
            xr.stream.end(time, xr::EnvironmentBlendMode::OPAQUE, &[])?;
            continue;
        }
        let pointer = app.controls(&xr, &room, &mut controls, &mut input, time)?;
        if std::mem::take(&mut app.redraw) {
            app.draw_room(&mut room, &mut input)?;
        }

        let (flags, views) = xr.session.locate_views(
            xr::ViewConfigurationType::PRIMARY_STEREO,
            time,
            &room.space,
        )?;
        let seen = flags.contains(xr::ViewStateFlags::ORIENTATION_VALID);
        if seen {
            room.renderer.draw(&xr, &views, room.picture.is_some())?;
        }
        let projections = room.renderer.projections(&views);
        let projection = xr::CompositionLayerProjection::new()
            .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
            .space(&room.space)
            .views(&projections);

        let mut layers = Vec::new();
        if let Some(rect) = room.picture {
            layers.push(room.layer(&room.emulator, &room.emulator_target, rect));
        }
        layers.push(room.layer(&room.ui, &room.ui_target, full(&room.ui_target)));
        if let Some(Pointer { from, to, on }) = pointer {
            let dot = full(&room.dot_target);
            let eye = room.locate(&room.head, time)?.map_or(Vec3::ZERO, |h| h.0);
            if let Some(beam) = beam(from, to, BEAM_WIDTH, eye) {
                layers.push(room.layer(&beam, &room.dot_target, dot));
            }
            if let Some((screen, uv)) = on {
                let panel = room.panel(screen);
                let panel = Panel {
                    center: panel.at(uv),
                    size: Vec2::splat(DOT_SIZE),
                    ..*panel
                };
                layers.push(room.layer(&panel, &room.dot_target, dot));
            }
        }
        let mut layers: Vec<&xr::CompositionLayerBase<_>> = layers.iter().map(|l| &**l).collect();
        if seen {
            // Over the picture, under the rest.
            layers.insert(room.picture.is_some() as usize, &projection);
        }
        xr.stream
            .end(time, xr::EnvironmentBlendMode::OPAQUE, &layers)?;
    }
}
