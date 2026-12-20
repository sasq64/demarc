//! The app in VR: a monitor, in the real room or a drawn one, with a hole for
//! the screen, over a layer with the emulator's picture, which the compositor
//! samples at the display's rate. The UI is a layer on top. See
//! `docs/QUEST.md`.

use glam::{Quat, Vec2, Vec3};
use openxr as xr;
use winit::platform::android::activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use xr::sys::Handle;

use super::panel::{Grab, Panel, Pose, beam, inside};
use super::*;
use device::{Device, FORMAT, Target};
use input::Input;
use render::Renderer;

mod device;
mod input;
mod render;

const EMULATOR_PIXELS: (u32, u32) = (960, 720);
/// The picture goes on behind the monitor's frame, or the room shows between.
const OVERSCAN: f32 = 1.02;

const UI_PIXELS: (u32, u32) = (1536, 960);
const UI_SCALE: f64 = 1.5;
/// Beside the monitor, above the table.
const UI_CENTER: Vec3 = Vec3::new(0.62, -0.12, -0.8);
const UI_SIZE: Vec2 = Vec2::new(0.8, 0.5);

const DOT_PIXELS: (u32, u32) = (64, 64);
const DOT_SIZE: f32 = 0.02;
const BEAM_WIDTH: f32 = 0.006;
/// How long the beam is when it points at nothing.
const BEAM_LENGTH: f32 = 1.0;

/// What the stick does to a held monitor in a second: radians, and how many
/// times further away as a power of e.
const TURN_SPEED: f32 = 1.5;
const PUSH_SPEED: f32 = 1.2;
const DEAD_ZONE: f32 = 0.2;

/// How far a finger goes before it drags, in the UI's pixels: a pinch moves
/// the ray.
const SLOP: f64 = 30.0;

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
    /// So was the grip.
    gripping: bool,
}

struct Controls {
    set: xr::ActionSet,
    select: xr::Action<bool>,
    back: xr::Action<bool>,
    grip: xr::Action<bool>,
    stick: xr::Action<xr::Vector2f>,
    /// Put the monitor in front of the eyes again.
    summon: xr::Action<bool>,
    hands: [Hand; 2],
    /// Which of `hands` points: the one whose trigger or grip was last
    /// pulled.
    active: usize,
    /// The panel the trigger was pulled on, until it is let go.
    held: Option<Screen>,
    /// The monitor, in the active hand.
    grab: Option<Grab>,
    /// Where that finger is, in the UI's pixels.
    pos: (f64, f64),
    /// It has moved from where it came down.
    dragging: bool,
}

/// Where the active hand points.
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
        let grip = set.create_action::<bool>("grip", "Pick up", &[left, right])?;
        let stick = set.create_action::<xr::Vector2f>("stick", "Turn and push", &[left, right])?;
        let summon = set.create_action::<bool>("summon", "Bring here", &[])?;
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
                xr::Binding::new(&grip, path("/user/hand/left/input/squeeze/value")?),
                xr::Binding::new(&grip, path("/user/hand/right/input/squeeze/value")?),
                xr::Binding::new(&stick, path("/user/hand/left/input/thumbstick")?),
                xr::Binding::new(&stick, path("/user/hand/right/input/thumbstick")?),
                xr::Binding::new(&summon, path("/user/hand/left/input/thumbstick/click")?),
                xr::Binding::new(&summon, path("/user/hand/right/input/thumbstick/click")?),
            ],
        )?;
        let hands = instance.exts().ext_hand_interaction.is_some();
        info!("hand tracking: {hands}");
        if hands {
            instance.suggest_interaction_profile_bindings(
                path("/interaction_profiles/ext/hand_interaction_ext")?,
                &[
                    xr::Binding::new(&aim, path("/user/hand/left/input/aim/pose")?),
                    xr::Binding::new(&aim, path("/user/hand/right/input/aim/pose")?),
                    xr::Binding::new(&select, path("/user/hand/left/input/pinch_ext/value")?),
                    xr::Binding::new(&select, path("/user/hand/right/input/pinch_ext/value")?),
                    xr::Binding::new(&grip, path("/user/hand/left/input/grasp_ext/value")?),
                    xr::Binding::new(&grip, path("/user/hand/right/input/grasp_ext/value")?),
                ],
            )?;
        }
        xr.session.attach_action_sets(&[&set])?;
        let hand = |path| -> Result<Hand> {
            Ok(Hand {
                path,
                aim: aim.create_space(&xr.session, path, xr::Posef::IDENTITY)?,
                down: false,
                gripping: false,
            })
        };
        Ok(Self {
            hands: [hand(right)?, hand(left)?],
            set,
            select,
            back,
            grip,
            stick,
            summon,
            active: 0,
            held: None,
            grab: None,
            pos: (0.0, 0.0),
            dragging: false,
        })
    }
}

struct Room {
    /// What everything is located in.
    space: xr::Space,
    head: xr::Space,
    /// The real room shows around the monitor, which can be moved.
    mixed: bool,
    /// Where the scene and the panels are, once the head has been found.
    place: Option<Pose>,
    /// The part of the screen with the picture on it.
    emulator: Panel,
    ui: Panel,
    emulator_target: Target,
    ui_target: Target,
    dot_target: Target,
    /// `emulator_target` has a picture.
    picture: bool,
    renderer: Renderer,
}

impl Room {
    fn new(xr: &Device) -> Result<Self> {
        // `adb shell setprop debug.minimarc.headlock 1` keeps the panels in
        // front of a headset that lies on the desk, and `room` draws the room
        // instead of showing the real one.
        let property = |name: &str| {
            std::process::Command::new("getprop")
                .arg(format!("debug.minimarc.{name}"))
                .output()
                .is_ok_and(|out| out.stdout.starts_with(b"1"))
        };
        let headlock = property("headlock");
        let mixed = xr.passthrough.is_some() && !property("room");
        // Unlike LOCAL, STAGE stays where it is in the real room when the
        // view is reset.
        let stage = mixed
            && xr
                .session
                .enumerate_reference_spaces()?
                .contains(&xr::ReferenceSpaceType::STAGE);
        info!("mixed reality: {mixed}, stage: {stage}");
        let space = |kind| xr.session.create_reference_space(kind, xr::Posef::IDENTITY);
        let mut dot_target = Target::new(xr, DOT_PIXELS)?;
        draw_dot(xr, &mut dot_target)?;
        Ok(Self {
            space: space(if headlock {
                xr::ReferenceSpaceType::VIEW
            } else if stage {
                xr::ReferenceSpaceType::STAGE
            } else {
                xr::ReferenceSpaceType::LOCAL
            })?,
            head: space(xr::ReferenceSpaceType::VIEW)?,
            mixed,
            place: (headlock || !mixed).then_some(Pose::IDENTITY),
            emulator: Panel {
                center: scene::SCREEN_CENTER,
                rotation: Quat::IDENTITY,
                size: scene::SCREEN_SIZE,
            },
            ui: Panel::facing_eyes(UI_CENTER, UI_SIZE),
            emulator_target: Target::new(xr, EMULATOR_PIXELS)?,
            ui_target: Target::new(xr, UI_PIXELS)?,
            dot_target,
            picture: false,
            renderer: Renderer::new(xr, mixed)?,
        })
    }

    fn locate(&self, space: &xr::Space, time: xr::Time) -> Result<Option<Pose>> {
        let location = space.locate(&self.space, time)?;
        let valid =
            xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID;
        let (p, q) = (location.pose.position, location.pose.orientation);
        Ok(location.location_flags.contains(valid).then(|| Pose {
            position: Vec3::new(p.x, p.y, p.z),
            rotation: Quat::from_xyzw(q.x, q.y, q.z, q.w),
        }))
    }

    fn panel(&self, place: &Pose, screen: Screen) -> Panel {
        place.panel(match screen {
            Screen::Emulator => &self.emulator,
            Screen::Ui => &self.ui,
        })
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
            room.picture = false;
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
                room.emulator.size = scene::SCREEN_SIZE * OVERSCAN * part;
                room.picture = true;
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

    /// Turn what the controllers or hands do into touches.
    fn controls(
        &mut self,
        xr: &Device,
        room: &mut Room,
        controls: &mut Controls,
        input: &mut Input,
        state: &xr::FrameState,
    ) -> Result<Option<Pointer>> {
        xr.session.sync_actions(&[(&controls.set).into()])?;
        let back = controls.back.state(&xr.session, xr::Path::NULL)?;
        if back.changed_since_last_sync && back.current_state {
            self.xr_back();
        }
        let time = state.predicted_display_time;
        let summon = controls.summon.state(&xr.session, xr::Path::NULL)?;
        if room.mixed
            && controls.grab.is_none()
            && summon.changed_since_last_sync
            && summon.current_state
            && let Some(head) = room.locate(&room.head, time)?
        {
            room.place = Some(head.upright());
        }
        let Some(mut place) = room.place else {
            return Ok(None);
        };
        let mut pulled = false;
        let mut gripped = false;
        for (i, hand) in controls.hands.iter_mut().enumerate() {
            let down = controls.select.state(&xr.session, hand.path)?.current_state;
            let gripping = controls.grip.state(&xr.session, hand.path)?.current_state;
            if controls.held.is_none() && controls.grab.is_none() && !pulled && !gripped {
                pulled = down && !hand.down;
                gripped = room.mixed && gripping && !hand.gripping && !pulled;
                if pulled || gripped {
                    controls.active = i;
                }
            }
            hand.down = down;
            hand.gripping = gripping;
        }
        let hand = &controls.hands[controls.active];
        if !hand.gripping {
            controls.grab = None;
        }
        let Some(aim) = room.locate(&hand.aim, time)? else {
            if controls.held.take().is_some() {
                self.xr_touch(input, TouchPhase::Cancelled, controls.pos);
            }
            return Ok(None);
        };
        let from = aim.position;
        let dir = aim.rotation * Vec3::NEG_Z;
        let monitor = |place: &Pose| {
            let inverse = place.rotation.inverse();
            scene::hit_monitor(inverse * (from - place.position), inverse * dir)
        };
        if gripped && monitor(&place).is_some() {
            controls.grab = Some(Grab::new(&aim, &place, scene::SCREEN_CENTER));
        }
        if let Some(grab) = &mut controls.grab {
            let stick = controls.stick.state(&xr.session, hand.path)?.current_state;
            let seconds = state.predicted_display_period.as_nanos() as f32 / 1e9;
            let push = |v: f32| {
                if v.abs() < DEAD_ZONE {
                    0.0
                } else {
                    v * seconds
                }
            };
            grab.adjust(
                push(stick.x) * TURN_SPEED,
                (push(stick.y) * PUSH_SPEED).exp(),
            );
            place = grab.follow(&aim);
            room.place = Some(place);
            return Ok(Some(Pointer {
                from,
                to: place.at(scene::SCREEN_CENTER),
                on: None,
            }));
        }
        let hit = |screen| {
            let (distance, uv) = room.panel(&place, screen).hit(from, dir)?;
            Some((screen, distance, uv))
        };
        let on = match controls.held {
            Some(screen) => hit(screen),
            None => [
                hit(Screen::Ui),
                hit(Screen::Emulator).filter(|_| room.picture),
            ]
            .into_iter()
            .flatten()
            .filter(|(_, _, uv)| inside(*uv))
            .min_by(|a, b| a.1.total_cmp(&b.1)),
        };
        let mut pos = on.map_or(controls.pos, |(screen, _, uv)| self.xr_pos(screen, uv));
        if controls.held.is_some() && !controls.dragging {
            let (x, y) = (pos.0 - controls.pos.0, pos.1 - controls.pos.1);
            controls.dragging = x.hypot(y) > SLOP;
            if !controls.dragging {
                pos = controls.pos;
            }
        }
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
                controls.dragging = false;
                self.xr_touch(input, TouchPhase::Started, pos);
            }
        }
        controls.pos = pos;
        let distance = on
            .map(|(_, distance, _)| distance)
            .or_else(|| monitor(&place).filter(|_| room.mixed));
        Ok(Some(Pointer {
            from,
            to: from + dir * distance.unwrap_or(BEAM_LENGTH),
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
                    controls.grab = None;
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
        if room.place.is_none() {
            room.place = room.locate(&room.head, time)?.map(Pose::upright);
        }
        let pointer = app.controls(&xr, &mut room, &mut controls, &mut input, &state)?;
        if std::mem::take(&mut app.redraw) {
            app.draw_room(&mut room, &mut input)?;
        }

        let (flags, views) = xr.session.locate_views(
            xr::ViewConfigurationType::PRIMARY_STEREO,
            time,
            &room.space,
        )?;
        let seen = flags.contains(xr::ViewStateFlags::ORIENTATION_VALID);
        let place = room.place.filter(|_| seen);
        if let Some(place) = &place {
            let picture = room.picture;
            room.renderer.draw(&xr, &views, place, picture)?;
        }
        let projections = room.renderer.projections(&views);
        let projection = xr::CompositionLayerProjection::new()
            .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
            .space(&room.space)
            .views(&projections);

        let mut layers = Vec::new();
        let picture = room.picture && place.is_some();
        let shown = place.unwrap_or(Pose::IDENTITY);
        if picture {
            let panel = Panel {
                size: scene::SCREEN_SIZE * OVERSCAN,
                ..room.panel(&shown, Screen::Emulator)
            };
            let target = &room.emulator_target;
            layers.push(room.layer(&panel, target, full(target)));
        }
        if place.is_some() {
            let panel = room.panel(&shown, Screen::Ui);
            layers.push(room.layer(&panel, &room.ui_target, full(&room.ui_target)));
        }
        if let Some(Pointer { from, to, on }) = pointer {
            let dot = full(&room.dot_target);
            let eye = room
                .locate(&room.head, time)?
                .map_or(Vec3::ZERO, |h| h.position);
            if let Some(beam) = beam(from, to, BEAM_WIDTH, eye) {
                layers.push(room.layer(&beam, &room.dot_target, dot));
            }
            if let Some((screen, uv)) = on {
                let panel = room.panel(&shown, screen);
                let panel = Panel {
                    center: panel.at(uv),
                    size: Vec2::splat(DOT_SIZE),
                    ..panel
                };
                layers.push(room.layer(&panel, &room.dot_target, dot));
            }
        }
        let mut layers: Vec<&xr::CompositionLayerBase<_>> = layers.iter().map(|l| &**l).collect();
        if place.is_some() {
            // Over the picture, under the rest.
            layers.insert(picture as usize, &projection);
        }
        let real = xr.passthrough.as_ref().filter(|_| room.mixed).map(|p| {
            xr::sys::CompositionLayerPassthroughFB {
                ty: xr::sys::CompositionLayerPassthroughFB::TYPE,
                next: std::ptr::null(),
                flags: xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA,
                space: xr::sys::Space::NULL,
                layer_handle: *p.layer.inner(),
            }
        });
        if let Some(real) = &real {
            // SAFETY: a transparent wrapper over the header that every layer
            // starts with. The crate does not export its own for this one.
            let real = unsafe { &*(&raw const *real).cast::<xr::CompositionLayerBase<_>>() };
            layers.insert(0, real);
        }
        xr.stream
            .end(time, xr::EnvironmentBlendMode::OPAQUE, &layers)?;
    }
}
