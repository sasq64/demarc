//! The app in VR: a monitor, in the real room or a drawn one, with a hole for
//! the screen, over a layer with the emulator's picture, which the compositor
//! samples at the display's rate. The UI is a layer on top. See
//! `docs/QUEST.md`.

use glam::{Quat, Vec2, Vec3};
use openxr as xr;
use winit::platform::android::activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use xr::sys::Handle;

use super::pace::{Pace, pick_rate};
use super::panel::{Grab, Panel, Pose, beam, inside};
use super::*;
use crt::Crt;
use device::{Device, FORMAT, Target};
use input::Input;
use render::Renderer;

mod crt;
mod device;
mod input;
mod render;

/// The picture goes on behind the monitor's frame, or the room shows between.
const OVERSCAN: f32 = 1.02;

const UI_PIXELS: (u32, u32) = (1536, 960);
const UI_SCALE: f64 = 1.5;
/// Beside the monitor, above the table.
const UI_CENTER: Vec3 = Vec3::new(0.62, -0.12, -0.8);
const UI_SIZE: Vec2 = Vec2::new(0.8, 0.5);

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

/// How often to look for the session's return.
const HIDDEN_POLL: Duration = Duration::from_millis(50);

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
    gripping: bool,
    /// The grip was seen open last time. A hand that comes into view as a
    /// fist has to open before that counts as `gripping`.
    open: bool,
    /// It is a tracked hand, not a controller.
    bare: bool,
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
    /// The interaction profile of tracked hands.
    bare_profile: xr::Path,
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
        let hand = |path| -> Result<Hand> {
            Ok(Hand {
                path,
                aim: aim.create_space(&xr.session, path, xr::Posef::IDENTITY)?,
                down: false,
                gripping: false,
                open: false,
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
    /// The panels are locked to the head, at this place.
    headlock: Option<Pose>,
    /// Where the monitor was left, if it stays there.
    place_file: Option<PathBuf>,
    /// The system's keyboard was asked for.
    keyboard: bool,
    /// The part of the screen with the picture on it.
    emulator: Panel,
    ui: Panel,
    emulator_target: Target,
    ui_target: Target,
    dot_target: Target,
    /// `ui_target` has been drawn: a layer without an image is an error.
    ui_drawn: bool,
    /// `emulator_target` has a picture.
    picture: bool,
    /// The finest level of it that is seen, and that was last drawn.
    level: u32,
    drawn_level: u32,
    /// How much of the target it takes up.
    picture_size: (u32, u32),
    renderer: Renderer,
}

impl Room {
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
        let mut dot_target = Target::new(xr, DOT_PIXELS)?;
        draw_dot(xr, &mut dot_target)?;
        let emulator_target = Target::with_levels(xr, crt::PIXELS, crt::LEVELS)?;
        if let Err(e) = emulator_target.set_trilinear(&xr.instance) {
            tracing::warn!("{e}");
        }
        let mixed = Self::wants_mixed(xr);
        let mut room = Self {
            space: space(xr::ReferenceSpaceType::VIEW)?,
            head: space(xr::ReferenceSpaceType::VIEW)?,
            mixed,
            place: None,
            headlock,
            place_file: None,
            keyboard: false,
            emulator: Panel {
                center: scene::SCREEN_CENTER,
                rotation: Quat::IDENTITY,
                size: scene::SCREEN_SIZE,
            },
            ui: Panel::facing_eyes(UI_CENTER, UI_SIZE),
            emulator_target,
            ui_target: Target::new(xr, UI_PIXELS)?,
            dot_target,
            ui_drawn: false,
            picture: false,
            level: 0,
            drawn_level: 0,
            picture_size: crt::PIXELS,
            renderer: Renderer::new(xr, mixed)?,
        };
        room.settle(xr)?;
        if !mixed {
            xr.run_passthrough(false);
        }
        Ok(room)
    }

    fn wants_mixed(xr: &Device) -> bool {
        xr.passthrough.is_some() && crate::settings::get().mixed_reality
    }

    /// Choose the space and the place for the real room or the drawn one.
    fn settle(&mut self, xr: &Device) -> Result<()> {
        // Unlike LOCAL, STAGE stays where it is in the real room when the
        // view is reset.
        let stage = self.mixed
            && xr
                .session
                .enumerate_reference_spaces()?
                .contains(&xr::ReferenceSpaceType::STAGE);
        info!("mixed reality: {}, stage: {stage}", self.mixed);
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
        self.place = self
            .headlock
            .or_else(|| (!self.mixed).then_some(Pose::IDENTITY));
        self.place_file = (stage && self.headlock.is_none())
            .then(|| retro_core::system_dir().join("monitor.json"));
        Ok(())
    }

    /// Follow the setting. Whether it had changed.
    fn update_mixed(&mut self, xr: &Device) -> Result<bool> {
        let mixed = Self::wants_mixed(xr);
        if mixed == self.mixed {
            return Ok(false);
        }
        self.mixed = mixed;
        self.renderer.set_mixed(&xr.device, mixed);
        self.settle(xr)?;
        xr.run_passthrough(mixed);
        Ok(true)
    }

    /// Where the monitor was left, else in front of the head.
    fn first_place(&self, head: Pose) -> Pose {
        let saved = self.place_file.as_ref().and_then(|file| {
            let saved = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
            Pose::from_saved(saved, head.position)
        });
        saved.unwrap_or(head.upright())
    }

    fn save_place(&self) {
        if let (Some(file), Some(place)) = (&self.place_file, &self.place) {
            let saved = serde_json::json!(place.to_saved()).to_string();
            if let Err(e) = std::fs::write(file, saved) {
                tracing::warn!("{}: {e}", file.display());
            }
        }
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

    fn panel(&self, place: &Pose, screen: Screen) -> Panel {
        place.panel(match screen {
            Screen::Emulator => &self.emulator,
            Screen::Ui => &self.ui,
        })
    }

    /// With the black bars of a picture that does not fill it.
    fn whole_screen(&self, place: &Pose) -> Panel {
        place.panel(&Panel {
            size: scene::SCREEN_SIZE * OVERSCAN,
            ..self.emulator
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
    /// Step the core if the display frame after `state`'s is to show a new
    /// one. False when that repeats the last.
    fn advance(&mut self, pace: &mut Pace, state: &xr::FrameState) -> bool {
        let period = state.predicted_display_period.as_nanos();
        let next = state.predicted_display_time.as_nanos() + period;
        let due = pace.step(next, period, self.frame_time);
        match due {
            Some(true) => {
                self.next_frame = Instant::now() + self.frame_time;
                self.step();
            }
            Some(false) => {}
            None => {
                self.tick();
            }
        }
        due.unwrap_or(true)
    }

    /// Draw the UI and the emulator, each on its own target.
    fn draw_room(&mut self, room: &mut Room, crt: &Crt, input: &mut Input) -> Result<()> {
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
            room.ui_drawn = true;
            room.picture = false;
            let mut patches = scene::Patches::default();
            if gfx.has_frame {
                let size = Crt::size(gfx);
                let (rect, crop) = gfx.frame_rect(size, 0.0, 0.0);
                crt.draw(gfx, &mut room.emulator_target, room.level, rect, crop)?;
                room.drawn_level = room.level;
                room.picture_size = size;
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
            let scale = room.place.map_or(1.0, |place| place.scale);
            room.place = Some(Pose {
                scale,
                ..head.upright()
            });
            room.save_place();
        }
        let Some(mut place) = room.place else {
            return Ok(None);
        };
        let allow_bare = crate::settings::get().hand_tracking;
        let mut pulled = false;
        let mut gripped = false;
        for (i, hand) in controls.hands.iter_mut().enumerate() {
            let bare = xr.session.current_interaction_profile(hand.path)? == controls.bare_profile;
            if bare != hand.bare {
                info!("hand {i} tracked: {bare}");
                hand.bare = bare;
            }
            let usable = allow_bare || !bare;
            let grip = controls.grip.state(&xr.session, hand.path)?;
            let down = usable && controls.select.state(&xr.session, hand.path)?.current_state;
            let gripping = usable && grip.current_state && (hand.open || hand.gripping);
            if controls.held.is_none() && controls.grab.is_none() && !pulled && !gripped {
                pulled = down && !hand.down;
                gripped = room.mixed && gripping && !hand.gripping && !pulled;
                if pulled || gripped {
                    controls.active = i;
                }
            }
            hand.down = down;
            hand.gripping = gripping;
            hand.open = usable && grip.is_active && !grip.current_state;
        }
        let hand = &controls.hands[controls.active];
        if !hand.gripping && controls.grab.take().is_some() {
            room.save_place();
        }
        let aim = if allow_bare || !hand.bare {
            room.locate(&hand.aim, time)?
        } else {
            None
        };
        let Some(aim) = aim else {
            if controls.held.take().is_some() {
                self.xr_touch(input, TouchPhase::Cancelled, controls.pos);
            }
            return Ok(None);
        };
        let from = aim.position;
        let dir = aim.rotation * Vec3::NEG_Z;
        let monitor = |place: &Pose| {
            let dir = place.rotation.inverse() * dir;
            scene::hit_monitor(place.find(from), dir).map(|distance| distance * place.scale)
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
            let other = &controls.hands[1 - controls.active];
            let other = match other.gripping {
                true => room.locate(&other.aim, time)?,
                false => None,
            };
            grab.stretch(other.map(|other| other.position.distance(from)));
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
            while iter.next(|event| input.event(android, app, event)) {}
        }
        input.typed(app);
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
                    room.keyboard = false;
                }
                xr::SessionState::STOPPING => {
                    xr.session.end()?;
                    running = false;
                    controls.held = None;
                    if controls.grab.take().is_some() {
                        room.save_place();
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
        xr.stream.begin()?;
        if !state.should_render {
            xr.stream.end(time, xr::EnvironmentBlendMode::OPAQUE, &[])?;
            app.advance(&mut pace, &state);
            continue;
        }
        if room.place.is_none() {
            let head = room.locate(&room.head, time)?;
            room.place = head.map(|head| room.first_place(head));
        }
        let pointer = app.controls(&xr, &mut room, &mut controls, &mut input, &state)?;
        if let (Some(place), Some(head)) = (&room.place, room.locate(&room.head, time)?) {
            let panel = room.whole_screen(place);
            let level = panel.halvings(head.position, room.picture_size.0);
            room.level = level.clamp(0.0, (crt::LEVELS - 1) as f32) as u32;
            app.redraw |= room.picture && room.level < room.drawn_level;
        }
        let picture = room.picture && lit;

        let (flags, views) = xr.session.locate_views(
            xr::ViewConfigurationType::PRIMARY_STEREO,
            time,
            &room.space,
        )?;
        let seen = flags.contains(xr::ViewStateFlags::ORIENTATION_VALID);
        let place = room.place.filter(|_| seen);
        if let Some(place) = &place {
            let off = !room.picture;
            room.renderer.draw(&xr, &views, place, picture, off)?;
        }
        let projections = room.renderer.projections(&views);
        let projection = xr::CompositionLayerProjection::new()
            .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
            .space(&room.space)
            .views(&projections);

        let mut layers = Vec::new();
        let picture = picture && place.is_some();
        let shown = place.unwrap_or(Pose::IDENTITY);
        if picture {
            let panel = room.whole_screen(&shown);
            let (w, h) = room.picture_size;
            let part = (0.0, 0.0, w as f32, h as f32);
            layers.push(room.layer(&panel, &room.emulator_target, part));
        }
        if place.is_some() && room.ui_drawn {
            let panel = room.panel(&shown, Screen::Ui);
            let layer = room.layer(&panel, &room.ui_target, full(&room.ui_target));
            let mut layer = layer.into_raw();
            if xr.instance.exts().fb_composition_layer_settings.is_some() {
                layer.next = (&raw const FILTER).cast();
            }
            // SAFETY: as made above, with a static added.
            layers.push(unsafe { xr::CompositionLayerQuad::from_raw(layer) });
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

        // Not before the frame is handed in: the runtime times them by how long
        // they take, and one in two is late if only those have this to do.
        lit = app.advance(&mut pace, &state) || !crate::settings::get().black_frames;
        if room.update_mixed(&xr)? {
            controls.grab = None;
            app.redraw();
        }
        if std::mem::take(&mut app.redraw) {
            app.draw_room(&mut room, &crt, &mut input)?;
        }
        if app.ui.soft_keyboard != room.keyboard {
            room.keyboard = app.ui.soft_keyboard;
            input::show_keyboard(android, room.keyboard);
        }
    }
}
