//! The OpenXR side: where the head and hands are, and the layers.

use winit::platform::android::activity::{AndroidApp, MainEvent, PollEvent};
use xr::sys::Handle;

use super::*;
use crate::pace::pick_rate;
use crate::panel::beam;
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
/// On a fingertip.
const TIP_SIZE: f32 = 0.01;
const BEAM_WIDTH: f32 = 0.006;

/// How often to look for the session's return.
const HIDDEN_POLL: Duration = Duration::from_millis(50);

struct Controller {
    path: xr::Path,
    aim: xr::Space,
    /// The middle of the palm, around it.
    palm: xr::Space,
}

struct HandPath {
    /// In the hand, and as the headset has it when it thinks that it was put down.
    controllers: Vec<Controller>,
    /// The tip of the index finger, of a tracked hand.
    tip: xr::Space,
    /// It is a tracked hand, not a controller.
    bare: bool,
    tracker: Option<xr::HandTracker>,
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
    /// Controllers are followed out of the hand too.
    detached: bool,
}

impl Bindings {
    fn new(xr: &Device) -> Result<Self> {
        let instance = &xr.instance;
        let left = instance.string_to_path("/user/hand/left")?;
        let right = instance.string_to_path("/user/hand/right")?;
        let can_detach = instance.exts().meta_detached_controllers.is_some();
        info!("detached controllers: {can_detach}");
        let mut sides = vec![left, right];
        if can_detach {
            sides.push(instance.string_to_path("/user/detached_controller_meta/left")?);
            sides.push(instance.string_to_path("/user/detached_controller_meta/right")?);
        }
        let set = instance.create_action_set("main", "Main", 0)?;
        let aim = set.create_action::<xr::Posef>("aim", "Point", &sides)?;
        let palm = set.create_action::<xr::Posef>("palm", "Hold", &sides)?;
        let tip = set.create_action::<xr::Posef>("tip", "Touch", &[left, right])?;
        let select = set.create_action::<bool>("select", "Select", &sides)?;
        let back = set.create_action::<bool>("back", "Back", &[])?;
        let grip = set.create_action::<bool>("grip", "Pick up", &sides)?;
        let clicks = [
            set.create_action::<bool>("left_click", "Left mouse button", &sides)?,
            set.create_action::<bool>("right_click", "Right mouse button", &sides)?,
        ];
        let stick = set.create_action::<xr::Vector2f>("stick", "Turn and push", &sides)?;
        let summon = set.create_action::<bool>("summon", "Bring here", &[])?;
        let path = |path| instance.string_to_path(path);
        let mut touch = Vec::new();
        for user in ["/user/hand", "/user/detached_controller_meta"].iter().take(sides.len() / 2) {
            let left = |input| instance.string_to_path(&format!("{user}/left/input/{input}"));
            let right = |input| instance.string_to_path(&format!("{user}/right/input/{input}"));
            touch.extend([
                xr::Binding::new(&aim, left("aim/pose")?),
                xr::Binding::new(&aim, right("aim/pose")?),
                xr::Binding::new(&palm, left("grip/pose")?),
                xr::Binding::new(&palm, right("grip/pose")?),
                xr::Binding::new(&select, left("trigger/value")?),
                xr::Binding::new(&select, right("trigger/value")?),
                xr::Binding::new(&back, left("y/click")?),
                xr::Binding::new(&back, right("b/click")?),
                xr::Binding::new(&clicks[0], left("x/click")?),
                xr::Binding::new(&clicks[0], right("a/click")?),
                xr::Binding::new(&clicks[1], left("y/click")?),
                xr::Binding::new(&clicks[1], right("b/click")?),
                xr::Binding::new(&grip, left("squeeze/value")?),
                xr::Binding::new(&grip, right("squeeze/value")?),
                xr::Binding::new(&stick, left("thumbstick")?),
                xr::Binding::new(&stick, right("thumbstick")?),
                xr::Binding::new(&summon, left("thumbstick/click")?),
                xr::Binding::new(&summon, right("thumbstick/click")?),
            ]);
        }
        instance.suggest_interaction_profile_bindings(
            path("/interaction_profiles/oculus/touch_controller")?,
            &touch,
        )?;
        let bare_profile = path("/interaction_profiles/ext/hand_interaction_ext")?;
        let hands = instance.exts().ext_hand_interaction.is_some();
        info!("hand tracking: {hands}");
        if hands {
            instance.suggest_interaction_profile_bindings(
                bare_profile,
                &[
                    xr::Binding::new(&tip, path("/user/hand/left/input/poke_ext/pose")?),
                    xr::Binding::new(&tip, path("/user/hand/right/input/poke_ext/pose")?),
                ],
            )?;
        }
        xr.session.attach_action_sets(&[&set])?;
        let hand = |i: usize, side| -> Result<HandPath> {
            let tracker = xr.instance.exts().ext_hand_tracking.and_then(|_| {
                // Around a controller too.
                let sources =
                    [xr::HandTrackingDataSourceEXT::UNOBSTRUCTED, xr::HandTrackingDataSourceEXT::CONTROLLER];
                let tracker = if xr.instance.exts().ext_hand_tracking_data_source.is_some() {
                    xr.session.create_hand_tracker_with_data_sources(side, &sources)
                } else {
                    xr.session.create_hand_tracker(side)
                };
                tracker.map_err(|e| tracing::warn!("hand: {e}")).ok()
            });
            let controller = |&path: &xr::Path| -> Result<Controller> {
                Ok(Controller {
                    path,
                    aim: aim.create_space(&xr.session, path, xr::Posef::IDENTITY)?,
                    palm: palm.create_space(&xr.session, path, xr::Posef::IDENTITY)?,
                })
            };
            Ok(HandPath {
                controllers: sides[i..].iter().step_by(2).map(controller).collect::<Result<_>>()?,
                tip: tip.create_space(&xr.session, sides[i], xr::Posef::IDENTITY)?,
                bare: false,
                tracker,
            })
        };
        Ok(Self {
            hands: [hand(1, xr::Hand::RIGHT)?, hand(0, xr::Hand::LEFT)?],
            bare_profile,
            detached: false,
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
        if self.detached == allow_bare {
            self.detached = !allow_bare;
            follow_detached(xr, self.detached);
        }
        let mut hands = [Hand::default(); 2];
        for (i, (hand, now)) in self.hands.iter_mut().zip(&mut hands).enumerate() {
            let bare = xr.session.current_interaction_profile(hand.controllers[0].path)? == self.bare_profile;
            if bare != hand.bare {
                info!("hand {i} tracked: {bare}");
                hand.bare = bare;
            }
            if bare && allow_bare {
                if let Some(tracker) = &hand.tracker {
                    now.joints = spaces.joints(xr, tracker, time)?;
                }
                now.tip = spaces.locate(&hand.tip, time)?.map(|tip| tip.position);
                now.away = true;
                now.bare = now.joints.map(|joints| joints[hands::PALM].position);
                continue;
            }
            let mut controller = &hand.controllers[0];
            let mut grip = self.grip.state(&xr.session, controller.path)?;
            let away = !grip.is_active;
            if !grip.is_active && let Some(detached) = hand.controllers.get(1) {
                controller = detached;
                grip = self.grip.state(&xr.session, controller.path)?;
            }
            let stick = self.stick.state(&xr.session, controller.path)?.current_state;
            let click = |i: usize| -> Result<bool> {
                Ok(self.clicks[i].state(&xr.session, controller.path)?.current_state)
            };
            let tracker = hand.tracker.as_ref();
            let joints = tracker.map(|tracker| spaces.joints(xr, tracker, time)).transpose()?.flatten();
            *now = Hand {
                joints: joints.filter(|_| grip.is_active),
                aim: spaces.locate(&controller.aim, time)?,
                palm: spaces.locate(&controller.palm, time)?.map(|palm| palm.position),
                select: self.select.state(&xr.session, controller.path)?.current_state,
                grip: grip.current_state,
                tracked: grip.is_active,
                clicks: [click(0)?, click(1)?],
                stick: Vec2::new(stick.x, stick.y),
                notches: 0.0,
                tip: None,
                away,
                bare: joints.filter(|_| away).map(|joints| joints[hands::PALM].position),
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

/// The headset takes a controller that is held still for one that was put down. With this it
/// still says where that is, instead of changing to the hands.
fn follow_detached(xr: &Device, on: bool) {
    let Some(ext) = xr.instance.exts().meta_simultaneous_hands_and_controllers.as_ref() else { return };
    let session = xr.session.as_raw();
    // SAFETY: the session is alive.
    let result = unsafe {
        if on {
            let info = xr::sys::SimultaneousHandsAndControllersTrackingResumeInfoMETA {
                ty: xr::sys::SimultaneousHandsAndControllersTrackingResumeInfoMETA::TYPE,
                next: std::ptr::null(),
            };
            (ext.resume_simultaneous_hands_and_controllers_tracking)(session, &info)
        } else {
            let info = xr::sys::SimultaneousHandsAndControllersTrackingPauseInfoMETA {
                ty: xr::sys::SimultaneousHandsAndControllersTrackingPauseInfoMETA::TYPE,
                next: std::ptr::null(),
            };
            (ext.pause_simultaneous_hands_and_controllers_tracking)(session, &info)
        }
    };
    info!("follow detached controllers: {on}, {result}");
}

/// How often the settings show the GPU's time.
const STATS_TIME: Duration = Duration::from_secs(1);

struct Spaces {
    /// What everything is located in.
    space: xr::Space,
    head: xr::Space,
    /// The panels are locked to the head, at this place.
    headlock: Option<Pose>,
    kind: xr::ReferenceSpaceType,
    /// Where `space` is in that of its `kind`: the view was turned.
    turned: Pose,
}

impl Spaces {
    fn new(xr: &Device) -> Result<Self> {
        // `adb shell setprop debug.minimarc.headlock 1` keeps the panels in
        // front of a headset that lies on the desk.
        // With `headlock`, `near` is how many cm away the screen is.
        let property = device::property;
        let near = property("near");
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
            kind: xr::ReferenceSpaceType::VIEW,
            turned: Pose::IDENTITY,
        })
    }

    /// Turn the view by `angle` to the left, around the head.
    fn turn(&mut self, xr: &Device, head: &Pose, angle: f32) -> Result<()> {
        if self.headlock.is_some() {
            return Ok(());
        }
        let rotation = Quat::from_rotation_y(angle);
        let position = head.position - rotation * head.position;
        let turn = Pose { position, rotation, scale: 1.0 };
        self.set_turned(xr, self.turned.put(&Pose::IDENTITY.within(&turn)))
    }

    fn set_turned(&mut self, xr: &Device, turned: Pose) -> Result<()> {
        let turned = Pose { rotation: turned.rotation.normalize(), ..turned };
        self.space = xr.session.create_reference_space(self.kind, posef(&turned))?;
        self.turned = turned;
        Ok(())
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
        self.kind = if self.headlock.is_some() {
            xr::ReferenceSpaceType::VIEW
        } else if stage {
            xr::ReferenceSpaceType::STAGE
        } else {
            xr::ReferenceSpaceType::LOCAL
        };
        room.seated = false;
        let seat = if self.headlock.is_some() { Pose::IDENTITY } else { room.seat() };
        self.set_turned(xr, seat)?;
        room.forget_places();
        room.place = self
            .headlock
            .or_else(|| (!room.mixed).then_some(Pose::IDENTITY));
        room.place_file = (stage && self.headlock.is_none())
            .then(|| retro_core::system_dir().join("monitor.json"));
        room.tidy();
        Ok(())
    }

    fn locate(&self, space: &xr::Space, time: xr::Time) -> Result<Option<Pose>> {
        let location = space.locate(&self.space, time)?;
        Ok(is_valid(location.location_flags).then(|| pose(location.pose)))
    }

    /// Those of a hand, when all are known.
    fn joints(
        &self,
        xr: &Device,
        tracker: &xr::HandTracker,
        time: xr::Time,
    ) -> Result<Option<hands::Joints>> {
        let Some(ext) = xr.instance.exts().ext_hand_tracking.as_ref() else { return Ok(None) };
        // As if there was no controller in the hand.
        let range = xr::sys::HandJointsMotionRangeInfoEXT {
            ty: xr::sys::HandJointsMotionRangeInfoEXT::TYPE,
            next: std::ptr::null(),
            hand_joints_motion_range: xr::HandJointsMotionRangeEXT::UNOBSTRUCTED,
        };
        let has_range = xr.instance.exts().ext_hand_joints_motion_range.is_some();
        let info = xr::sys::HandJointsLocateInfoEXT {
            ty: xr::sys::HandJointsLocateInfoEXT::TYPE,
            next: if has_range { (&raw const range).cast() } else { std::ptr::null() },
            base_space: self.space.as_raw(),
            time,
        };
        let mut joints = [xr::HandJointLocation::default(); hands::JOINTS];
        let mut located = xr::sys::HandJointLocationsEXT {
            ty: xr::sys::HandJointLocationsEXT::TYPE,
            next: std::ptr::null_mut(),
            is_active: false.into(),
            joint_count: joints.len() as u32,
            joint_locations: joints.as_mut_ptr(),
        };
        // SAFETY: both handles are alive and of one session, and the array is as long as it says.
        let result = unsafe { (ext.locate_hand_joints)(tracker.as_raw(), &info, &mut located) };
        anyhow::ensure!(result.into_raw() >= 0, "hand joints: {result}");
        let known = bool::from(located.is_active)
            && joints.iter().all(|joint| is_valid(joint.location_flags));
        Ok(known.then(|| joints.map(|joint| pose(joint.pose))))
    }

    fn layer<'a>(
        &'a self,
        panel: &Panel,
        target: &'a Target,
        rect: (f32, f32, f32, f32),
    ) -> xr::CompositionLayerQuad<'a, xr::Vulkan> {
        xr::CompositionLayerQuad::new()
            .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
            .space(&self.space)
            .eye_visibility(xr::EyeVisibility::BOTH)
            .sub_image(sub_image(target, rect))
            .pose(posef(&Pose { position: panel.center, rotation: panel.rotation, scale: 1.0 }))
            .size(xr::Extent2Df {
                width: panel.size.x,
                height: panel.size.y,
            })
    }
}

fn is_valid(flags: xr::SpaceLocationFlags) -> bool {
    flags
        .contains(xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID)
}

fn posef(pose: &Pose) -> xr::Posef {
    let (p, q) = (pose.position, pose.rotation);
    xr::Posef {
        orientation: xr::Quaternionf { x: q.x, y: q.y, z: q.z, w: q.w },
        position: xr::Vector3f { x: p.x, y: p.y, z: p.z },
    }
}

fn pose(pose: xr::Posef) -> Pose {
    let (p, q) = (pose.position, pose.orientation);
    Pose {
        position: Vec3::new(p.x, p.y, p.z),
        rotation: Quat::from_xyzw(q.x, q.y, q.z, q.w),
        scale: 1.0,
    }
}

/// The shape of the hand that `tracker` follows.
fn hand_mesh(xr: &Device, tracker: &xr::HandTracker) -> Result<hands::Mesh> {
    use anyhow::Context;
    let ext = xr.instance.exts().fb_hand_tracking_mesh;
    let ext = ext.context("the headset has no hand mesh")?;
    let ask = |mesh: &mut xr::sys::HandTrackingMeshFB| {
        // SAFETY: the tracker is alive, and the arrays are as long as `mesh` says.
        let result = unsafe { (ext.get_hand_mesh)(tracker.as_raw(), mesh) };
        anyhow::ensure!(result.into_raw() >= 0, "hand mesh: {result}");
        Ok(())
    };
    let mut mesh = xr::sys::HandTrackingMeshFB {
        ty: xr::sys::HandTrackingMeshFB::TYPE,
        next: std::ptr::null_mut(),
        joint_capacity_input: 0,
        joint_count_output: 0,
        joint_bind_poses: std::ptr::null_mut(),
        joint_radii: std::ptr::null_mut(),
        joint_parents: std::ptr::null_mut(),
        vertex_capacity_input: 0,
        vertex_count_output: 0,
        vertex_positions: std::ptr::null_mut(),
        vertex_normals: std::ptr::null_mut(),
        vertex_u_vs: std::ptr::null_mut(),
        vertex_blend_indices: std::ptr::null_mut(),
        vertex_blend_weights: std::ptr::null_mut(),
        index_capacity_input: 0,
        index_count_output: 0,
        indices: std::ptr::null_mut(),
    };
    ask(&mut mesh)?;
    let joints = mesh.joint_count_output as usize;
    let vertices = mesh.vertex_count_output as usize;
    let count = mesh.index_count_output as usize;
    let mut rest = vec![xr::Posef::IDENTITY; joints];
    let mut radii = vec![0.0; joints];
    let mut parents = vec![xr::HandJoint::PALM; joints];
    let mut positions = vec![xr::Vector3f::default(); vertices];
    let mut normals = positions.clone();
    let mut uvs = vec![xr::Vector2f::default(); vertices];
    let mut blend = vec![xr::sys::Vector4sFB::default(); vertices];
    let mut weights = vec![xr::Vector4f::default(); vertices];
    let mut indices = vec![0i16; count];
    mesh.joint_capacity_input = joints as u32;
    mesh.joint_bind_poses = rest.as_mut_ptr();
    mesh.joint_radii = radii.as_mut_ptr();
    mesh.joint_parents = parents.as_mut_ptr();
    mesh.vertex_capacity_input = vertices as u32;
    mesh.vertex_positions = positions.as_mut_ptr();
    mesh.vertex_normals = normals.as_mut_ptr();
    mesh.vertex_u_vs = uvs.as_mut_ptr();
    mesh.vertex_blend_indices = blend.as_mut_ptr();
    mesh.vertex_blend_weights = weights.as_mut_ptr();
    mesh.index_capacity_input = count as u32;
    mesh.indices = indices.as_mut_ptr();
    ask(&mut mesh)?;
    info!("hand: {vertices} vertices, {count} indices");
    let rest: Vec<_> = rest.into_iter().map(pose).collect();
    let rest = rest.try_into();
    let vector = |v: xr::Vector3f| Vec3::new(v.x, v.y, v.z);
    Ok(hands::Mesh {
        rest: rest.map_err(|_| anyhow::anyhow!("a hand of {joints} joints"))?,
        vertices: (0..vertices)
            .map(|i| hands::Vertex {
                position: vector(positions[i]),
                normal: vector(normals[i]),
                joints: [blend[i].x, blend[i].y, blend[i].z, blend[i].w].map(|j| j as usize),
                weights: [weights[i].x, weights[i].y, weights[i].z, weights[i].w],
            })
            .collect(),
        indices: indices.into_iter().map(|i| i as u16).collect(),
    })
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

/// Log when frames without anything in them start and stop, as they look like a blink.
fn log_empty(last: &mut Option<&'static str>, reason: Option<&'static str>) {
    if *last != reason {
        match reason {
            Some(reason) => info!("empty frames: {reason}"),
            None => info!("empty frames: over"),
        }
        *last = reason;
    }
}

/// Run `app` in the headset until it is closed.
pub(crate) fn run(android: &AndroidApp, app: &mut VrApp) -> Result<()> {
    let mut xr = device::open(android)?;
    crate::places::create(&crate::paths::local_dir());
    let mut vr = VrSession::new(app, &xr)?;
    let mut spaces = Spaces::new(&xr)?;
    spaces.settle(&xr, &mut vr.room)?;
    if !vr.room.mixed {
        xr.run_passthrough(false);
    }
    let mut bindings = Bindings::new(&xr)?;
    for (i, hand) in bindings.hands.iter().enumerate() {
        let tracker = hand.tracker.as_ref().context("no hand tracker");
        let mesh = tracker.and_then(|tracker| hand_mesh(&xr, tracker)).unwrap_or_else(|e| {
            tracing::warn!("{e}");
            hands::Mesh::plain(i)
        });
        vr.room.renderer.set_hand(&xr, i, mesh);
    }
    let mut dot_target = Target::new(&xr, DOT_PIXELS)?;
    draw_dot(&xr, &mut dot_target)?;
    let rates = match xr.instance.exts().fb_display_refresh_rate {
        Some(_) => xr.session.enumerate_display_refresh_rates()?,
        None => Vec::new(),
    };
    info!("refresh rates: {rates:?}");
    // What was last asked for; the runtime's own choice is 0.
    let mut rate = 0.0;
    // The system's keyboard was asked for.
    let mut keyboard = false;

    let mut stats_shown = Instant::now();

    let mut events = xr::EventDataBuffer::new();
    // Between the session's begin and end, when there are frames to wait for.
    let mut running = false;
    let mut empty = None;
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
            while iter.next(|event| keyboard::event(&mut vr.input, android, app, event)) {}
        }
        keyboard::typed(&mut vr.input, app);
        while let Some(event) = xr.instance.poll_event(&mut events)? {
            let event = match event {
                xr::Event::SessionStateChanged(event) => event,
                xr::Event::DisplayRefreshRateChangedFB(event) => {
                    info!("display: {} Hz", event.to_display_refresh_rate());
                    continue;
                }
                // The user has a new front.
                xr::Event::ReferenceSpaceChangePending(event) => {
                    if event.reference_space_type() == spaces.kind {
                        spaces.set_turned(&xr, vr.room.seat())?;
                    }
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
                    app.player.audio.activate();
                }
                // The keyboard, which had the focus, was closed.
                xr::SessionState::FOCUSED => {
                    app.player.ui.soft_keyboard_closed();
                    app.pages.stop_typing(&mut app.player.ui);
                    keyboard = false;
                }
                // Another app or panel gets what is let go of now.
                xr::SessionState::VISIBLE => app.gamepad = Default::default(),
                xr::SessionState::STOPPING => {
                    xr.session.end()?;
                    running = false;
                    vr.controls.held = None;
                    vr.controls.finger = None;
                    if vr.controls.grab.is_some() || vr.controls.is_carrying() {
                        vr.controls.put_back(&mut vr.room);
                        vr.room.save_places();
                    }
                    app.touch.cancel(&mut app.player);
                    app.sync();
                    app.player.audio.deactivate();
                    if let Some(core) = &app.player.core {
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
        app.player.visible = running;
        if app.touch.quit {
            crate::web::quit();
            return Ok(());
        }
        // Hidden, the demo stands still.
        if !running {
            continue;
        }

        let playing = app.player.core.is_some() || app.player.picture.is_some();
        let wanted = pick_rate(&rates, 1.0 / app.player.frame_time.as_secs_f64())
            .filter(|_| playing)
            // A change can blank the display for a moment.
            .unwrap_or(rate);
        let chosen = crate::settings::get().refresh_rate as f32;
        let has_chosen = rates.iter().any(|rate| (rate - chosen).abs() < 0.5);
        let wanted = if has_chosen { chosen } else { wanted };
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
            log_empty(&mut empty, Some("not to be rendered"));
            xr.stream.end(time, xr::EnvironmentBlendMode::OPAQUE, &[])?;
            app.advance(&mut vr.pace, time.as_nanos(), period);
            continue;
        }
        let actions = bindings.read(&xr, &spaces, &state)?;
        if vr.room.place.is_none()
            && let Some(head) = actions.head
        {
            vr.room.first_place(head);
        }
        let pointers = vr.act(app, &actions);

        let (flags, views) = xr.session.locate_views(
            xr::ViewConfigurationType::PRIMARY_STEREO,
            time,
            &spaces.space,
        )?;
        let seen = flags.contains(xr::ViewStateFlags::ORIENTATION_VALID);
        let place = vr.room.place.filter(|_| seen);
        let reason = if seen { "no place for the room" } else { "head not tracked" };
        log_empty(&mut empty, place.is_none().then_some(reason));
        let eyes = views.iter().map(eye_view).collect::<Vec<_>>();
        if let Some(place) = &place {
            vr.room.draw(&xr, &eyes, place, vr.controls.joints, vr.lit)?;
        }
        let projections = projections(&vr.room.renderer, &views);
        let projection = xr::CompositionLayerProjection::new()
            .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
            .space(&spaces.space)
            .views(&projections);

        let mut layers = Vec::new();
        let screens = place.map_or(Vec::new(), |place| vr.room.screens(&place));
        for (screen, panel) in &screens {
            if *screen == Screen::Emulator {
                let (w, h) = vr.room.picture_size;
                let part = (0.0, 0.0, w as f32, h as f32);
                layers.push(spaces.layer(panel, &vr.room.emulator_target, part));
                continue;
            }
            let (target, (w, h)) = match (&vr.room.floating, &vr.room.dialog) {
                (Some(window), _) if *screen == Screen::Window => (&window.target, window.target.size),
                (_, Some(dialog)) if *screen == Screen::Dialog => (&dialog.target, dialog.size),
                _ => (&vr.room.ui_target, vr.room.ui_size()),
            };
            let layer = spaces.layer(panel, target, (0.0, 0.0, w as f32, h as f32));
            let mut layer = layer.into_raw();
            if xr.instance.exts().fb_composition_layer_settings.is_some() {
                layer.next = (&raw const FILTER).cast();
            }
            // SAFETY: as made above, with a static added.
            layers.push(unsafe { xr::CompositionLayerQuad::from_raw(layer) });
        }
        for Pointer { from, to, on, icon } in pointers {
            let dot = full(&dot_target);
            let eye = actions.head.map_or(Vec3::ZERO, |h| h.position);
            if let Some(beam) = beam(from, to, BEAM_WIDTH, eye) {
                layers.push(spaces.layer(&beam, &dot_target, dot));
            }
            if let Some(icon) = icon {
                let target = vr.room.icons.target(icon);
                layers.push(spaces.layer(&Icon::panel(to, eye), target, full(target)));
            } else if let Some((center, rotation)) = on {
                let panel = Panel {
                    center,
                    rotation,
                    size: Vec2::splat(DOT_SIZE),
                };
                layers.push(spaces.layer(&panel, &dot_target, dot));
            }
        }
        for center in vr.controls.dots.into_iter().flatten() {
            let eye = actions.head.map_or(Vec3::ZERO, |h| h.position);
            let panel = Panel {
                center,
                rotation: Quat::from_rotation_arc(Vec3::Z, (eye - center).normalize_or(Vec3::Z)),
                size: Vec2::splat(TIP_SIZE),
            };
            layers.push(spaces.layer(&panel, &dot_target, full(&dot_target)));
        }
        let mut layers: Vec<&xr::CompositionLayerBase<_>> = layers.iter().map(|l| &**l).collect();
        if place.is_some() {
            // Over the screens, under the pointer.
            layers.insert(screens.len(), &projection);
        }
        let real = xr.passthrough.as_ref().filter(|_| vr.room.mixed).map(|p| {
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

        if let Some(seat) = vr.controls.seat.take() {
            spaces.set_turned(&xr, seat)?;
        }
        let angle = std::mem::take(&mut vr.controls.turn);
        if angle != 0.0 && let Some(head) = &actions.head {
            spaces.turn(&xr, head, angle)?;
        }

        // Not before the frame is handed in: the runtime times them by how long
        // they take, and one in two is late if only those have this to do.
        if vr.advance(app, &xr, time.as_nanos(), period)? {
            spaces.settle(&xr, &mut vr.room)?;
            xr.run_passthrough(vr.room.mixed);
        }
        if app.player.ui.has_settings() && stats_shown.elapsed() > STATS_TIME {
            stats_shown = Instant::now();
            if let (Some(gpu), Some(eye)) = (xr.gpu_time(), vr.room.renderer.targets().next()) {
                let (width, height) = eye.size;
                let all = period as f32 / 1e6;
                // It is lowered when there is little to do, and the time is then longer.
                let clock = std::fs::read_to_string("/sys/class/kgsl/kgsl-3d0/clock_mhz");
                let clock = clock.map_or(String::new(), |mhz| format!(" at {} MHz", mhz.trim()));
                app.pages.render_stats = format!("{width}x{height}, GPU {gpu:.1} ms of {all:.1}{clock}");
                app.player.redraw();
            }
        }
        if app.player.ui.soft_keyboard != keyboard {
            keyboard = app.player.ui.soft_keyboard;
            keyboard::show(keyboard);
        }
    }
}
