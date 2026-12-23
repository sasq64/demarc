//! The OpenXR side: where the head and hands are, and the layers.

use winit::platform::android::activity::{AndroidApp, MainEvent, PollEvent};
use xr::sys::Handle;

use super::*;
use crate::player::pace::pick_rate;
use crate::player::panel::beam;
use openxr as xr;

/// The UI has more pixels than the display shows of it.
static FILTER: LayerSettings = LayerSettings(xr::sys::CompositionLayerSettingsFB {
    ty: xr::sys::CompositionLayerSettingsFB::TYPE,
    next: std::ptr::null(),
    layer_flags: xr::sys::CompositionLayerSettingsFlagsFB::NORMAL_SUPER_SAMPLING,
});

#[repr(transparent)]
struct LayerSettings(xr::sys::CompositionLayerSettingsFB);

// SAFETY: its only pointer is null.
unsafe impl Sync for LayerSettings {}

const DOT_PIXELS: (u32, u32) = (64, 64);
const DOT_SIZE: f32 = 0.02;
const BEAM_WIDTH: f32 = 0.006;

/// How often to look for the session's return.
const HIDDEN_POLL: Duration = Duration::from_millis(50);

struct HandPath {
    path: xr::Path,
    aim: xr::Space,
    /// It is a tracked hand, not a controller.
    bare: bool,
}

struct Bindings {
    set: xr::ActionSet,
    select: xr::Action<bool>,
    back: xr::Action<bool>,
    grip: xr::Action<bool>,
    /// The mouse's left and right button.
    clicks: [xr::Action<bool>; 2],
    stick: xr::Action<xr::Vector2f>,
    summon: xr::Action<bool>,
    hands: [HandPath; 2],
    /// The interaction profile of tracked hands.
    bare_profile: xr::Path,
}

impl Bindings {
    fn new(xr: &Device) -> Result<Self> {
        let instance = &xr.instance;
        let left = instance.string_to_path("/user/hand/left")?;
        let right = instance.string_to_path("/user/hand/right")?;
        let set = instance.create_action_set("main", "Main", 0)?;
        let aim = set.create_action::<xr::Posef>("aim", "Point", &[left, right])?;
        let select = set.create_action::<bool>("select", "Select", &[left, right])?;
        let back = set.create_action::<bool>("back", "Back", &[])?;
        let grip = set.create_action::<bool>("grip", "Pick up", &[left, right])?;
        let clicks = [
            set.create_action::<bool>("left_click", "Left mouse button", &[left, right])?,
            set.create_action::<bool>("right_click", "Right mouse button", &[left, right])?,
        ];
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
                xr::Binding::new(&clicks[0], path("/user/hand/left/input/x/click")?),
                xr::Binding::new(&clicks[0], path("/user/hand/right/input/a/click")?),
                xr::Binding::new(&clicks[1], path("/user/hand/left/input/y/click")?),
                xr::Binding::new(&clicks[1], path("/user/hand/right/input/b/click")?),
                xr::Binding::new(&grip, path("/user/hand/left/input/squeeze/value")?),
                xr::Binding::new(&grip, path("/user/hand/right/input/squeeze/value")?),
                xr::Binding::new(&stick, path("/user/hand/left/input/thumbstick")?),
                xr::Binding::new(&stick, path("/user/hand/right/input/thumbstick")?),
                xr::Binding::new(&summon, path("/user/hand/left/input/thumbstick/click")?),
                xr::Binding::new(&summon, path("/user/hand/right/input/thumbstick/click")?),
            ],
        )?;
        let bare_profile = path("/interaction_profiles/ext/hand_interaction_ext")?;
        let hands = instance.exts().ext_hand_interaction.is_some();
        info!("hand tracking: {hands}");
        if hands {
            instance.suggest_interaction_profile_bindings(
                bare_profile,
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
        let hand = |path| -> Result<HandPath> {
            Ok(HandPath {
                path,
                aim: aim.create_space(&xr.session, path, xr::Posef::IDENTITY)?,
                bare: false,
            })
        };
        Ok(Self {
            hands: [hand(right)?, hand(left)?],
            bare_profile,
            set,
            select,
            back,
            grip,
            clicks,
            stick,
            summon,
        })
    }

    fn read(&mut self, xr: &Device, spaces: &Spaces, state: &xr::FrameState) -> Result<Actions> {
        xr.session.sync_actions(&[(&self.set).into()])?;
        let time = state.predicted_display_time;
        let pressed = |action: &xr::Action<bool>| -> Result<bool> {
            let state = action.state(&xr.session, xr::Path::NULL)?;
            Ok(state.changed_since_last_sync && state.current_state)
        };
        let allow_bare = crate::settings::get().hand_tracking;
        let mut hands = [Hand::default(); 2];
        for (i, (hand, now)) in self.hands.iter_mut().zip(&mut hands).enumerate() {
            let bare = xr.session.current_interaction_profile(hand.path)? == self.bare_profile;
            if bare != hand.bare {
                info!("hand {i} tracked: {bare}");
                hand.bare = bare;
            }
            if bare && !allow_bare {
                continue;
            }
            let grip = self.grip.state(&xr.session, hand.path)?;
            let stick = self.stick.state(&xr.session, hand.path)?.current_state;
            let click = |i: usize| -> Result<bool> {
                Ok(self.clicks[i].state(&xr.session, hand.path)?.current_state)
            };
            *now = Hand {
                aim: spaces.locate(&hand.aim, time)?,
                select: self.select.state(&xr.session, hand.path)?.current_state,
                grip: grip.current_state,
                tracked: grip.is_active,
                clicks: [click(0)?, click(1)?],
                stick: Vec2::new(stick.x, stick.y),
            };
        }
        Ok(Actions {
            hands,
            head: spaces.locate(&spaces.head, time)?,
            back: pressed(&self.back)?,
            summon: pressed(&self.summon)?,
            seconds: state.predicted_display_period.as_nanos() as f32 / 1e9,
        })
    }
}

struct Spaces {
    /// What everything is located in.
    space: xr::Space,
    head: xr::Space,
    /// The panels are locked to the head, at this place.
    headlock: Option<Pose>,
}

impl Spaces {
    fn new(xr: &Device) -> Result<Self> {
        // `adb shell setprop debug.minimarc.headlock 1` keeps the panels in
        // front of a headset that lies on the desk.
        // With `headlock`, `near` is how many cm away the screen is.
        let property = |name: &str| {
            let out = std::process::Command::new("getprop")
                .arg(format!("debug.minimarc.{name}"))
                .output()
                .ok()?;
            String::from_utf8(out.stdout).ok()?.trim().parse().ok()
        };
        let near: Option<f32> = property("near");
        let headlock = (property("headlock") == Some(1.0)).then(|| Pose {
            position: near.map_or(Vec3::ZERO, |cm| {
                Vec3::NEG_Z * cm / 100.0 - scene::SCREEN_CENTER
            }),
            ..Pose::IDENTITY
        });
        let space = |kind| xr.session.create_reference_space(kind, xr::Posef::IDENTITY);
        Ok(Self {
            space: space(xr::ReferenceSpaceType::VIEW)?,
            head: space(xr::ReferenceSpaceType::VIEW)?,
            headlock,
        })
    }

    /// Choose the space and the place for the real room or the drawn one.
    fn settle(&mut self, xr: &Device, room: &mut Room) -> Result<()> {
        // Unlike LOCAL, STAGE stays where it is in the real room when the
        // view is reset.
        let stage = room.mixed
            && xr
                .session
                .enumerate_reference_spaces()?
                .contains(&xr::ReferenceSpaceType::STAGE);
        info!("mixed reality: {}, stage: {stage}", room.mixed);
        let kind = if self.headlock.is_some() {
            xr::ReferenceSpaceType::VIEW
        } else if stage {
            xr::ReferenceSpaceType::STAGE
        } else {
            xr::ReferenceSpaceType::LOCAL
        };
        self.space = xr
            .session
            .create_reference_space(kind, xr::Posef::IDENTITY)?;
        room.phone = None;
        room.mouse = None;
        room.keyboard = None;
        room.place = self
            .headlock
            .or_else(|| (!room.mixed).then_some(Pose::IDENTITY));
        room.place_file = (stage && self.headlock.is_none())
            .then(|| retro_core::system_dir().join("monitor.json"));
        Ok(())
    }

    fn locate(&self, space: &xr::Space, time: xr::Time) -> Result<Option<Pose>> {
        let location = space.locate(&self.space, time)?;
        let valid =
            xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID;
        let (p, q) = (location.pose.position, location.pose.orientation);
        Ok(location.location_flags.contains(valid).then(|| Pose {
            position: Vec3::new(p.x, p.y, p.z),
            rotation: Quat::from_xyzw(q.x, q.y, q.z, q.w),
            scale: 1.0,
        }))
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
            source: wgpu::ShaderSource::Wgsl(include_str!("dot.wgsl").into()),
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

fn eye_view(view: &xr::View) -> render::View {
    let (p, q, fov) = (view.pose.position, view.pose.orientation, view.fov);
    let angles = [
        fov.angle_left,
        fov.angle_right,
        fov.angle_up,
        fov.angle_down,
    ];
    render::View {
        position: Vec3::new(p.x, p.y, p.z),
        rotation: Quat::from_xyzw(q.x, q.y, q.z, q.w),
        tan: angles.map(f32::tan),
    }
}

/// The layer's halves, for the `views` last drawn.
fn projections<'a>(
    renderer: &'a Renderer,
    views: &[xr::View],
) -> Vec<xr::CompositionLayerProjectionView<'a, xr::Vulkan>> {
    let eyes = renderer.targets().zip(views);
    eyes.map(|(target, view)| {
        xr::CompositionLayerProjectionView::new()
            .pose(view.pose)
            .fov(view.fov)
            .sub_image(sub_image(target, full(target)))
    })
    .collect()
}

/// Run `app` in the headset until it is closed.
pub(in crate::player) fn run(android: &AndroidApp, app: &mut App) -> Result<()> {
    let mut xr = device::open(android)?;
    let mut room = Room::new(&xr)?;
    let mut spaces = Spaces::new(&xr)?;
    spaces.settle(&xr, &mut room)?;
    if !room.mixed {
        xr.run_passthrough(false);
    }
    let mut bindings = Bindings::new(&xr)?;
    let mut dot_target = Target::new(&xr, DOT_PIXELS)?;
    draw_dot(&xr, &mut dot_target)?;
    let mut controls = Controls::default();
    let mut input = Input::new();
    app.gfx = Some(Gfx::new(
        xr.device.clone(),
        xr.queue.clone(),
        FORMAT,
        UI_PIXELS,
        UI_SCALE,
    ));
    app.ui.one_page = true;
    let crt = match &app.gfx {
        Some(gfx) => Crt::new(&xr, gfx),
        None => return Ok(()),
    };
    let rates = match xr.instance.exts().fb_display_refresh_rate {
        Some(_) => xr.session.enumerate_display_refresh_rates()?,
        None => Vec::new(),
    };
    info!("refresh rates: {rates:?}");
    // What was last asked for; the runtime's own choice is 0.
    let mut rate = 0.0;
    let mut pace = Pace::default();
    // The picture shows in the next frame, see `Settings::black_frames`.
    let mut lit = true;
    // The system's keyboard was asked for.
    let mut keyboard = false;

    let mut events = xr::EventDataBuffer::new();
    // Between the session's begin and end, when there are frames to wait for.
    let mut running = false;
    let mut closed = false;
    loop {
        let mut timeout = if running { Duration::ZERO } else { HIDDEN_POLL };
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
            while iter.next(|event| keyboard::event(&mut input, android, app, event)) {}
        }
        keyboard::typed(&mut input, app);
        while let Some(event) = xr.instance.poll_event(&mut events)? {
            let event = match event {
                xr::Event::SessionStateChanged(event) => event,
                xr::Event::DisplayRefreshRateChangedFB(event) => {
                    info!("display: {} Hz", event.to_display_refresh_rate());
                    continue;
                }
                _ => continue,
            };
            info!("XR session: {:?}", event.state());
            match event.state() {
                xr::SessionState::READY => {
                    xr.session
                        .begin(xr::ViewConfigurationType::PRIMARY_STEREO)?;
                    running = true;
                    xr.hurry();
                    rate = 0.0;
                    // Those pressed while hidden were for something else.
                    media::take();
                    app.audio.activate();
                }
                // The keyboard, which had the focus, was closed.
                xr::SessionState::FOCUSED => {
                    app.ui.soft_keyboard = false;
                    keyboard = false;
                }
                xr::SessionState::STOPPING => {
                    xr.session.end()?;
                    running = false;
                    controls.held = None;
                    if controls.grab.take().is_some() {
                        room.save_places();
                    }
                    app.cancel_touch();
                    app.audio.deactivate();
                    if let Some(core) = &app.core {
                        core.keep_alive(true);
                    }
                }
                xr::SessionState::EXITING | xr::SessionState::LOSS_PENDING => closed = true,
                _ => {}
            }
        }
        if closed {
            return Ok(());
        }
        app.visible = running;
        if app.quit {
            crate::web::quit();
            return Ok(());
        }
        // Hidden, the demo stands still.
        if !running {
            continue;
        }

        let playing = app.core.is_some() || app.picture.is_some();
        let wanted = pick_rate(&rates, 1.0 / app.frame_time.as_secs_f64())
            .filter(|_| playing)
            .unwrap_or(0.0);
        if wanted != rate && !rates.is_empty() {
            rate = wanted;
            if let Err(e) = xr.session.request_display_refresh_rate(rate) {
                tracing::warn!("{rate} Hz: {e}");
            }
        }

        let state = xr.waiter.wait()?;
        let time = state.predicted_display_time;
        let period = state.predicted_display_period.as_nanos();
        xr.stream.begin()?;
        if !state.should_render {
            xr.stream.end(time, xr::EnvironmentBlendMode::OPAQUE, &[])?;
            app.advance(&mut pace, time.as_nanos(), period);
            continue;
        }
        let actions = bindings.read(&xr, &spaces, &state)?;
        if room.place.is_none()
            && let Some(head) = actions.head
        {
            room.first_place(head);
        }
        let pointer = app.controls(&mut room, &mut controls, &mut input, &actions);
        if let Some(head) = &actions.head {
            app.redraw |= room.pick_level(head);
        }
        let picture = room.picture && lit;

        let (flags, views) = xr.session.locate_views(
            xr::ViewConfigurationType::PRIMARY_STEREO,
            time,
            &spaces.space,
        )?;
        let seen = flags.contains(xr::ViewStateFlags::ORIENTATION_VALID);
        let place = room.place.filter(|_| seen);
        let eyes = views.iter().map(eye_view).collect::<Vec<_>>();
        if let Some(place) = &place {
            let off = !room.picture;
            let loose = room.loose(place);
            room.renderer.draw(&xr, &eyes, place, loose, picture, off)?;
        }
        let projections = projections(&room.renderer, &views);
        let projection = xr::CompositionLayerProjection::new()
            .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
            .space(&spaces.space)
            .views(&projections);

        let mut layers = Vec::new();
        let screens = place.map_or(Vec::new(), |place| room.screens(&place));
        for (screen, panel) in &screens {
            if *screen == Screen::Emulator {
                let (w, h) = room.picture_size;
                let part = (0.0, 0.0, w as f32, h as f32);
                layers.push(spaces.layer(panel, &room.emulator_target, part));
                continue;
            }
            let layer = spaces.layer(panel, &room.ui_target, full(&room.ui_target));
            let mut layer = layer.into_raw();
            if xr.instance.exts().fb_composition_layer_settings.is_some() {
                layer.next = (&raw const FILTER).cast();
            }
            // SAFETY: as made above, with a static added.
            layers.push(unsafe { xr::CompositionLayerQuad::from_raw(layer) });
        }
        if let Some(Pointer { from, to, on }) = pointer {
            let dot = full(&dot_target);
            let eye = actions.head.map_or(Vec3::ZERO, |h| h.position);
            if let Some(beam) = beam(from, to, BEAM_WIDTH, eye) {
                layers.push(spaces.layer(&beam, &dot_target, dot));
            }
            if let Some((center, rotation)) = on {
                let panel = Panel {
                    center,
                    rotation,
                    size: Vec2::splat(DOT_SIZE),
                };
                layers.push(spaces.layer(&panel, &dot_target, dot));
            }
        }
        let mut layers: Vec<&xr::CompositionLayerBase<_>> = layers.iter().map(|l| &**l).collect();
        if place.is_some() {
            // Over the screens, under the pointer.
            layers.insert(screens.len(), &projection);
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

        // Not before the frame is handed in: the runtime times them by how long
        // they take, and one in two is late if only those have this to do.
        lit = app.advance(&mut pace, time.as_nanos(), period);
        let mixed = room.mixed;
        app.refresh_room(&xr, &mut room, &mut controls, &crt, &mut input)?;
        if room.mixed != mixed {
            spaces.settle(&xr, &mut room)?;
            xr.run_passthrough(room.mixed);
        }
        if app.ui.soft_keyboard != keyboard {
            keyboard = app.ui.soft_keyboard;
            keyboard::show(android, keyboard);
        }
    }
}
