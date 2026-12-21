use std::time::Duration;

use bevy::window::{Monitor, OnMonitor, PrimaryMonitor, PrimaryWindow, WindowMode};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    image::Image,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::backend::ViewFocus;
use crate::config::ScaleMode;
use crate::config::{AppSettings, Args, FrameConvMethod, LatencySetting, RenderSettings};
use crate::emulator::{Emulator, FrameConvert};
use crate::frame_conv::FrameConvPlugin;
use crate::frame_upload::FrameUploadPlugin;
use crate::headless::{HeadlessTarget, camera_target};
use crate::loading::LoadingPlugin;
use crate::mouse_cursor::HideMouse;
use crate::newsys::{META_REFRESH, META_WIDESCREEN};
use crate::post_process::{EmuCamera, PostProcess, ViewRect};
use crate::ui::{HudLocation, SetHudText, UiState};
use crate::wine::{META_FILTER, is_yes};

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum FrontendSet {
    Input,  // Collect Inputs
    Update, // Normal Update.
    Loading,
}

pub struct FrontendPlugin;

/// Marks an emulator view as occupying a sub-rectangle of the window,
/// expressed in normalized `[0, 1]` coordinates. [`update_view_rects`] keeps
/// the view's [`ViewRect`] sized to this cell as the window changes.
#[derive(Component, Clone, Copy)]
pub(crate) struct GridCell {
    /// Top-left corner as a fraction of the window size.
    pub offset: Vec2,
    /// Size as a fraction of the window size.
    pub size: Vec2,
}

/// Identifies an emulator's on-screen view and its stable index, so the
/// "current" emulator (cycled with RightAlt+Tab) can be looked up and its
/// output area outlined. The rect itself comes from the optional [`GridCell`];
/// a view without one fills the whole window.
#[derive(Component, Clone, Copy)]
pub(crate) struct EmuView {
    pub index: usize,
}

/// Color of the outline drawn around the currently-focused emulator.
const CURRENT_OUTLINE_COLOR: Color = Color::srgb(1.0, 0.55, 0.0);

/// Build the cells for a `cols`x`rows` grid, laid out left-to-right then
/// top-to-bottom so cell index `i` is the emulator's stable index.
pub(crate) fn grid_cells(cols: u32, rows: u32) -> Vec<GridCell> {
    let mut cells = Vec::with_capacity((cols * rows) as usize);
    for row in 0..rows {
        for col in 0..cols {
            cells.push(GridCell {
                offset: Vec2::new(col as f32 / cols as f32, row as f32 / rows as f32),
                size: Vec2::new(1.0 / cols as f32, 1.0 / rows as f32),
            });
        }
    }
    cells
}

fn grid_layout(args: &Args) -> Vec<GridCell> {
    if let Some((cols, rows)) = args.grid {
        grid_cells(cols, rows)
    } else {
        Vec::new()
    }
}

fn fix_window(mut window: Single<&mut Window, With<PrimaryWindow>>) {
    window.mode = WindowMode::Windowed;
}

/// The area views are laid out in: the window, or the offscreen target when
/// `--headless` left us without one.
fn screen_size(window: Option<&Window>, headless: Option<&HeadlessTarget>) -> Option<UVec2> {
    match window {
        Some(window) => Some(window.physical_size()),
        None => headless.map(|h| h.size),
    }
}

/// The OS cursor in physical pixels. Headless there is none.
fn cursor_pos(window: Option<&Window>) -> Option<Vec2> {
    let window = window?;
    Some(window.cursor_position()? * window.scale_factor())
}

pub(crate) fn setup_frontend(world: &mut World) {
    let args = world.resource::<Args>();

    let color_cycle = args.color_cycle;
    let max_time = args.max_time;
    let speed_test = args.speed_test;
    let select = args.select;

    let cells = grid_layout(args);

    let target = camera_target(world.get_resource::<HeadlessTarget>());

    world.spawn((
        Camera2d,
        Camera {
            order: 0,
            ..default()
        },
        target,
        EmuCamera,
        RenderLayers::layer(1),
    ));

    if !cells.is_empty() {
        for (i, cell) in cells.into_iter().enumerate() {
            spawn_emulator(world, color_cycle, max_time, speed_test, i, Some(cell));
        }
    } else {
        spawn_emulator(world, color_cycle, max_time, speed_test, 0, None);
        world
            .get_resource_mut::<HideMouse>()
            .map(|mut h| h.0 = true);
    }

    // With `--select` the user picks a file from the selector before anything
    // runs, so clear the default `run_next` that would otherwise auto-load the
    // first file. `open_select_menu` opens the selector on the first frame.
    if select {
        let mut emus = world.query::<&mut Emulator>();
        for mut emu in emus.iter_mut(world) {
            emu.run_next = false;
        }
    }
}

/// Create a single emulator entity: its own audio stream + ring buffer, its own
/// render-target texture, and the [`PostProcess`] state that samples that
/// texture. Call this once per emulator you want on screen.
///
/// The view lives on the *same* entity as the emulator it shows, so the
/// frontend can walk an emulator and its view with one query.
///
/// `index` is the emulator's stable index — what [`AppSettings::current_emu`]
/// names.
///
/// `cell`, when `Some`, places this emulator in one cell of a grid: it gets a
/// [`GridCell`] marker so [`update_view_rects`] keeps its [`ViewRect`] sized to
/// that cell. Without one the view fills the whole window. The views are *not*
/// cameras — they are all composited by the single [`EmuCamera`] spawned in
/// [`setup_retro`].
pub(crate) fn spawn_emulator(
    world: &mut World,
    color_cycle: bool,
    max_time: Option<usize>,
    speed_test: bool,
    index: usize,
    cell: Option<GridCell>,
) -> Entity {
    let mut res = world.resource_mut::<Assets<Image>>();
    let emu = Emulator::new(&mut res, max_time, color_cycle, speed_test);
    let handle = emu.image.clone();

    // The view samples this emulator's texture directly and draws it to the
    // screen, letting the post-process shader handle scaling to its rectangle
    // of the window.
    let mut view = world.spawn((
        emu,
        PostProcess {
            source: handle,
            aspect: 0.0, // updated each frame from the core's reported aspect
            aspect_tweak: 1.0,
            used: UVec2::ZERO,
            // The actual rectangle is set from the live window size by
            // `update_view_rects`, before anything reads it.
            view: ViewRect {
                position: UVec2::ZERO,
                size: UVec2::ZERO,
                active: true,
            },
            alpha: 1.0,
            raw: false,
            no_crt: false,
            zoom: 1.0,
            pan: Vec2::ZERO,
            dark: false,
        },
        EmuView { index },
    ));
    if let Some(cell) = cell {
        // Which fraction of the window this view fills.
        view.insert(cell);
    }
    view.id()
}

/// Keep every emulator view's [`ViewRect`] sized to its slice of the window as
/// the window resizes. Each edge is rounded to a whole pixel; because adjacent
/// cells share an edge fraction they round to the same pixel, so the cells
/// always tile the full window with no gap or overlap.
fn update_view_rects(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    headless: Option<Res<HeadlessTarget>>,
    mut settings: ResMut<AppSettings>,
    mut views: Query<(&EmuView, &Emulator, Option<&GridCell>, &mut PostProcess)>,
) {
    let window = window.as_deref().copied();
    let Some(size) = screen_size(window, headless.as_deref()) else {
        return;
    };
    if size.x == 0 || size.y == 0 {
        return;
    }

    // Headless the cursor is nowhere, which must not read as the top-left cell.
    let pos = cursor_pos(window).unwrap_or(Vec2::splat(-1.0));
    settings.mouse_index = None;

    let fsize = size.as_vec2();
    for (view, emu, cell, mut pp) in &mut views {
        let Some(cell) = cell else {
            // No grid: this view owns the whole window, always.
            pp.view = ViewRect {
                position: UVec2::ZERO,
                size,
                active: true,
            };
            continue;
        };
        // When maximized, the focused emulator fills the whole window and the
        // rest stop drawing, so it looks exactly like it was the only core
        // running.
        let active = !settings.maximized || view.index == settings.current_emu;
        let (position, vp_size) = if settings.maximized {
            (UVec2::ZERO, size)
        } else {
            let position = (cell.offset * fsize).round().as_uvec2();
            let far = ((cell.offset + cell.size) * fsize).round().as_uvec2();
            (position, far - position)
        };

        if !settings.maximized && !emu.is_crossfade {
            let p0 = cell.offset * fsize;
            let p1 = (cell.offset + cell.size) * fsize;
            let r = Rect::from_corners(p0, p1);
            if r.contains(pos) {
                settings.mouse_index = Some(view.index);
            }
        } else if settings.maximized {
            settings.mouse_index = Some(99999);
        }

        pp.view = ViewRect {
            position,
            size: vp_size,
            active,
        };
    }
}

/// Right Ctrl + wheel zooms the view under the cursor, Right Ctrl + mouse move pans it.
fn zoom_pan(
    input: Res<ButtonInput<KeyCode>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut settings: ResMut<AppSettings>,
    render: Res<RenderSettings>,
    images: Res<Assets<Image>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut views: Query<(&EmuView, &Emulator, &mut PostProcess)>,
) {
    if !input.pressed(KeyCode::ControlRight) {
        return;
    }
    let wheel = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
    };
    let motion = mouse_motion.delta;
    if wheel == 0.0 && motion == Vec2::ZERO {
        return;
    }
    let index = settings
        .mouse_index
        .filter(|&i| i < 999)
        .unwrap_or(settings.current_emu);
    let Some(mut pp) = views
        .iter_mut()
        .find(|(v, emu, _)| v.index == index && !emu.is_crossfade)
        .map(|(_, _, pp)| pp)
    else {
        return;
    };
    let Some(rect) = pp.view.rect() else {
        return;
    };
    // Using the mouse means right Ctrl was not tapped for the command list.
    settings.hotkey_pressed_at = f32::NEG_INFINITY;
    let size = rect.size().as_vec2();
    if wheel != 0.0 {
        let src = images
            .get(&pp.source)
            .map(|i| i.size())
            .unwrap_or(UVec2::ONE);
        let zoom = (pp.zoom * 1.1f32.powf(wheel)).clamp(1.0, 32.0);
        if zoom == 1.0 {
            pp.pan = Vec2::ZERO;
        } else {
            // Keep the point under the cursor where it is.
            let cursor = cursor_pos(window.as_deref().copied())
                .map(|p| (p - rect.min.as_vec2()) / size)
                .unwrap_or(Vec2::splat(0.5));
            let (_, offset) = pp.transform(rect.size(), src, render.scale_mode);
            let ratio = zoom / pp.zoom;
            pp.pan = Vec2::ZERO;
            pp.zoom = zoom;
            let (_, base) = pp.transform(rect.size(), src, render.scale_mode);
            pp.pan = cursor - (cursor - offset) * ratio - base;
        }
        pp.zoom = zoom;
    }
    if motion != Vec2::ZERO && pp.zoom > 1.0 {
        let scale = window.as_deref().map_or(1.0, |w| w.scale_factor());
        pp.pan += motion * scale / size;
    }
}

/// Route the default gizmos onto the UI render layer (layer 2) so they draw
/// through the full-res UI camera, on top of every emulator camera.
fn setup_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<DefaultGizmoConfigGroup>();
    config.render_layers = RenderLayers::layer(2);
    config.line.width = config_line_width();
}

/// Draw an orange rectangle around the output area of the currently-focused
/// emulator (see [`AppSettings::current_emu`], cycled with RightAlt+Tab). The
/// outline is skipped when only one emulator is on screen, where it would just
/// frame the whole window.
fn draw_current_emu_outline(
    mut gizmos: Gizmos,
    settings: Res<AppSettings>,
    time: Res<Time>,
    window: Single<&Window, With<PrimaryWindow>>,
    views: Query<(&EmuView, &Emulator, Option<&GridCell>)>,
) {
    // A single (or maximized) emulator fills the window, so an outline would
    // just frame the whole screen — not useful.
    if settings.maximized
        || views.iter().filter(|(_, emu, _)| !emu.is_crossfade).count() < 2
        || time.elapsed_secs_f64() - settings.select_box_drawn_at > 2.0
    {
        return;
    }
    let (w, h) = (window.width(), window.height());
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let window = Vec2::new(w, h);
    if settings.all_emus {
        let (center, rect) = outline_rect(window, None);
        gizmos.rect_2d(
            Isometry2d::from_translation(center),
            rect,
            CURRENT_OUTLINE_COLOR,
        );
        return;
    }
    for (view, emu, cell) in &views {
        if view.index != settings.current_emu || emu.is_crossfade {
            continue;
        }
        let (center, rect) = outline_rect(window, cell);
        gizmos.rect_2d(
            Isometry2d::from_translation(center),
            rect,
            CURRENT_OUTLINE_COLOR,
        );
    }
}

/// Center and size of the outline around `cell` in a window of `window`
/// logical pixels, or around the whole window without one.
fn outline_rect(window: Vec2, cell: Option<&GridCell>) -> (Vec2, Vec2) {
    let (offset, size) = cell.map_or((Vec2::ZERO, Vec2::ONE), |c| (c.offset, c.size));
    // The default Camera2d uses logical pixels with the origin centered and
    // y pointing up; cell offsets are top-left fractions with y down.
    let center = Vec2::new(
        (offset.x + size.x * 0.5 - 0.5) * window.x,
        (0.5 - (offset.y + size.y * 0.5)) * window.y,
    );
    // Inset by the line width so the outline sits inside the cell instead
    // of being clipped against the window/cell edges.
    let rect = (size * window - config_line_width()).max(Vec2::ZERO);
    (center, rect)
}

/// Line width used both for the gizmo config and the outline inset.
const fn config_line_width() -> f32 {
    4.0
}

/// Wider than this and the screen counts as a widescreen one — 16:10 and 16:9
/// do, 3:2, 4:3 and 5:4 don't.
const WIDE_ASPECT: f32 = 1.55;

/// The monitor [`detect_screen`] last answered for, and which answers the
/// command line gave instead.
#[derive(Resource, Default)]
pub(crate) struct ScreenDetection {
    checked: bool,
    given_widescreen: bool,
    given_refresh: bool,
    monitor: Option<Entity>,
}

fn detect_screen(
    monitors: Query<(Entity, &Monitor, Has<PrimaryMonitor>)>,
    window: Query<&OnMonitor, With<PrimaryWindow>>,
    headless: Option<Res<HeadlessTarget>>,
    settings: Res<AppSettings>,
    mut detection: ResMut<ScreenDetection>,
) {
    // The monitor the window is on. Until winit says, the primary one or the
    // first: Wayland has no notion of a primary display.
    let monitor = window
        .single()
        .ok()
        .and_then(|on| monitors.get(on.0).ok())
        .or_else(|| monitors.iter().find(|(_, _, primary)| *primary))
        .or_else(|| monitors.iter().next());
    let entity = monitor.map(|(entity, _, _)| entity);
    if !detection.checked {
        detection.checked = true;
        detection.given_widescreen = settings.system.has_meta(META_WIDESCREEN);
        detection.given_refresh = settings.system.has_meta(META_REFRESH);
    } else if detection.monitor == entity {
        return;
    }
    detection.monitor = entity;
    let monitor = monitor.map(|(_, monitor, _)| monitor);
    let size = match headless.as_deref() {
        Some(headless) => headless.size,
        None => match monitor {
            Some(monitor) => monitor.physical_size(),
            None => return,
        },
    };
    debug!("MONITOR SIZE: {}x{}", size.x, size.y);
    if !detection.given_widescreen && size.x != 0 && size.y != 0 {
        let wide = size.x as f32 / size.y as f32 >= WIDE_ASPECT;
        debug!("Screen is {}x{}, widescreen={wide}", size.x, size.y);
        settings.system.set_meta(META_WIDESCREEN, wide.to_string());
    }
    // Nothing to answer with when headless, and nothing that wants an answer
    // either: there is no display to be out of step with.
    if !detection.given_refresh
        && let Some(mhz) = monitor.and_then(|monitor| monitor.refresh_rate_millihertz)
        && mhz > 0
    {
        let hz = (mhz + 500) / 1000;
        debug!("Screen refreshes at {hz}Hz");
        settings.system.set_meta(META_REFRESH, hz.to_string());
    }
}

/// Map the OS cursor to normalized frame coordinates of one view, inverting the
/// same letterbox transform the post-process shader uses
/// (`source_uv = (screen_uv - uv_offset) / uv_scale`). Pointer-driven cores
/// (Flash) need this so the emulator's cursor tracks the visible OS cursor.
///
/// `None` when there is no cursor, the view has no rectangle yet, or the cursor
/// sits outside it — including in the letterbox bars, where it is off-image.
fn cursor_frame_uv(
    pos: Option<Vec2>,
    pp: &PostProcess,
    images: &Assets<Image>,
    scale_mode: ScaleMode,
) -> Option<Vec2> {
    let pos = pos?;
    let rect = pp.view.rect()?;
    let vp_min = rect.min.as_vec2();
    let vp_size = rect.size().as_vec2();
    if vp_size.x <= 0.0 || vp_size.y <= 0.0 {
        return None;
    }
    if !Rect::from_corners(vp_min, vp_min + vp_size).contains(pos) {
        return None;
    }
    let screen_uv = (pos - vp_min) / vp_size;
    let src = images
        .get(&pp.source)
        .map(|i| i.size())
        .unwrap_or(UVec2::ONE);
    let (uv_scale, uv_offset) = pp.transform(rect.size(), src, scale_mode);
    let frame_uv = (screen_uv - uv_offset) / uv_scale;
    ((0.0..=1.0).contains(&frame_uv.x) && (0.0..=1.0).contains(&frame_uv.y)).then_some(frame_uv)
}

#[hotpath::measure]
pub(crate) fn run_frontend(
    mut emus: Query<(&mut Emulator, &EmuView, &mut PostProcess)>,
    input: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<AppSettings>,
    render: Res<RenderSettings>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    mut writer: MessageWriter<SetHudText>,
    mut images: ResMut<Assets<Image>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    headless: Option<Res<HeadlessTarget>>,
    ui_state: Res<UiState>,
    // Bevy's input resources are app wide, so this is what keeps the keyboard
    // and mouse on the window that has focus -- see `crate::dj`.
    dj: Option<Res<crate::dj::DjWindow>>,
    demo_settings: Res<crate::demarc_settings::DemarcSettings>,
    (mut navigator, mut show_list, mut key_events): (
        ResMut<crate::navigator::Navigator>,
        MessageWriter<crate::ui::ShowFuzzyList>,
        MessageReader<bevy::input::keyboard::KeyboardInput>,
    ),
) {
    let typed: Vec<(KeyCode, char)> = key_events
        .read()
        .filter(|k| k.state.is_pressed())
        .filter_map(|k| crate::ui::typed_char(&k.logical_key).map(|c| (k.key_code, c)))
        .collect();
    let dj_focused = crate::dj::has_focus(dj.as_deref());
    let cursor = cursor_pos(window.as_deref().copied());
    let mut no_input =
        input.pressed(KeyCode::AltRight) || input.pressed(KeyCode::ControlRight) || ui_state.modal;
    let mut show_info = false;

    // Handle double click maximize/unmaximize
    if !no_input
        && !dj_focused
        && mouse_buttons.just_pressed(MouseButton::Left)
        && let Some(i) = settings.mouse_index
    {
        no_input = true;
        let t = time.elapsed_secs_f64();
        if t - settings.select_box_drawn_at < 0.35 {
            settings.maximized = !settings.maximized;
        }
        if i < 999 {
            settings.current_emu = i;
            show_info = true;
        }
        settings.select_box_drawn_at = t;
    }

    let now = time.elapsed_secs_f64();

    for (mut emu, view, mut pp) in &mut emus {
        let i = view.index;
        if images.get(&emu.image).is_none_or(|i| i.data.is_none()) {
            continue;
        }
        // Drop audio entirely in the speed-test benchmark and when headless.
        // The cross fade spare keeps its sink open and its volume at zero, so
        // the fade can ramp it up without opening a stream — and refilling its
        // ring buffer — in the middle of one.
        let audio = !settings.speed_test
            && headless.is_none()
            && (settings.all_emus || i == settings.current_emu || emu.is_crossfade);
        emu.audio_active(audio);
        // Exactly one view is focused; the others are on screen as grid tiles
        // unless the focused one is maximized over them. The cross fade spare
        // matches no view index but still has to keep running: a core told it
        // is invisible stops, and the fade would blend in the frame it stopped
        // on rather than the release it just loaded.
        let focus = match (i == settings.current_emu, settings.maximized) {
            (true, _) => ViewFocus::Focus,
            (false, true) if !emu.is_crossfade => ViewFocus::Invisible,
            (false, _) => ViewFocus::Visible,
        };
        emu.focus(focus);

        if show_info && i == settings.current_emu {
            writer.write_batch(emu.info_hud(Duration::ZERO, Duration::from_secs(2)));
        }

        if !emu.is_crossfade {
            if let Some(mt) = emu.max_time
                && now > emu.start_time + (mt as f64)
                && (now - settings.select_box_drawn_at) > 1.0
            {
                emu.start_time = now + 100.0;
                emu.run_next = true;
            };

            // Idle handling
            let mut max_idle = settings.idle_timeout;
            if max_idle == 0 && settings.tv_mode {
                max_idle = 20;
            }
            if settings.tv_mode && emu.sink.stops_on_silence() {
                max_idle = 0;
            }
            if emu.core.as_ref().is_some_and(|core| core.has_exited()) {
                info!("Content exited");
                if settings.tv_mode {
                    emu.run_next = true;
                } else {
                    emu.stop();
                    if navigator.current_launch.is_some() {
                        navigator.open(&mut show_list);
                    }
                }
            } else if max_idle > 0 && emu.idle_time > max_idle as f32 {
                debug!("Idle for {max_idle}, running next");
                emu.run_next = true;
                emu.reset_idle(&time);
            }
            if emu.sink.take_silence_stop() {
                if settings.tv_mode {
                    debug!("Recording stopped on silence, running next");
                    emu.run_next = true;
                } else if settings.record {
                    let mut opts = demo_settings.recording.options();
                    opts.start_on_audio.get_or_insert(0.01);
                    emu.start_recording(&time, opts);
                }
            }
        }

        if emu.core.is_none() {
            continue;
        }

        // The DJ window shows the cue and nothing else, so it has no grid tile
        // to point at: its emulator takes the input whole, without a cursor
        // position, which the main window's view rectangles do not describe.
        let feed = if dj_focused {
            emu.is_crossfade
        } else {
            (settings.all_emus || i == settings.current_emu)
                && !emu.is_crossfade
                && settings.maximized
        };
        if feed && !no_input {
            let abs = (!dj_focused)
                .then(|| cursor_frame_uv(cursor, &pp, &images, render.scale_mode))
                .flatten();
            emu.feed_inputs(&input, &typed, &mouse_buttons, &mouse_motion, abs);
        }
        // RIFE gets as far ahead as the sound is, so it needs a deep audio buffer.
        let latency = match settings.frame_convert {
            Some(FrameConvMethod::Rife) => LatencySetting::MOTION_COMPENSATION,
            _ => settings.latency.setting(),
        };
        emu.set_latency(latency);
        emu.frame_convert = match (settings.frame_convert.is_some(), headless.is_some()) {
            (false, _) => FrameConvert::Off,
            (true, false) => FrameConvert::Matching,
            // No display, so no rate to wait for.
            (true, true) => FrameConvert::Always,
        };
        emu.run(&time);

        if emu.skip_finished() {
            // Remove warp indicator
            writer.write(SetHudText {
                text: String::new(),
                location: HudLocation::TopRight,
                ..Default::default()
            });
        }

        let bg_w = emu.width as usize;
        let bg_h = emu.height as usize;

        let frame = emu.core.as_ref().unwrap().frame();
        if !emu.converting() {
            emu.frame_queue.push_back(frame.clone());
            let stepped = emu.stepped;
            emu.stepped_queue.push_back(stepped);
            let video_delay = emu.video_delay();
            while emu.frame_queue.len() > video_delay + 1 {
                emu.frame_queue.pop_front();
            }
        }
        while emu.stepped_queue.len() > emu.frame_queue.len() {
            emu.stepped_queue.pop_front();
        }
        let frame = emu.frame_queue.front().cloned().unwrap_or(frame);

        let dark = demo_settings.black_frame_insertion
            && !emu.converting()
            && emu.stepped_queue.front() == Some(&false);
        if pp.dark != dark {
            pp.dark = dark;
        }

        let aspect = emu.core.as_mut().unwrap().aspect_ratio();
        if pp.aspect != aspect {
            pp.aspect = aspect;
        }

        let no_crt = !is_yes(&emu.work_file.get_meta_or(META_FILTER, "true"));
        if pp.no_crt != no_crt {
            pp.no_crt = no_crt;
        }

        let (used_w, used_h) = emu.core.as_mut().unwrap().get_used_frame_size();
        let used = UVec2::new(used_w as u32, used_h as u32);
        if pp.used != used {
            pp.used = used;
        }

        let (w, h) = (frame.width, frame.height);

        if (w != bg_w || h != bg_h) && w > 0 && h > 0 {
            debug!("Emulator size changed to {w}x{h}");
            emu.width = w as u32;
            emu.height = h as u32;
            if let Some(mut image) = images.get_mut(&emu.image) {
                // Recreate with new dimensions
                *image = Image::new(
                    Extent3d {
                        width: w as u32,
                        height: h as u32,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    vec![0u8; w * h * 4],
                    // Raw display-space frame, not sRGB — see the note at the
                    // initial texture creation in `emulator.rs`.
                    TextureFormat::Rgba8Unorm,
                    RenderAssetUsages::default(),
                );
            }
        }
    }
}

impl Plugin for FrontendPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Update,
            (
                FrontendSet::Input,
                FrontendSet::Update,
                FrontendSet::Loading,
            )
                .chain(),
        );
        app.add_systems(Startup, (setup_frontend, fix_window, setup_gizmos));
        app.add_systems(
            Update,
            (
                run_frontend,
                update_view_rects,
                zoom_pan,
                draw_current_emu_outline,
                detect_screen,
            ),
        );
        app.init_resource::<ScreenDetection>();
        app.add_systems(PostStartup, detect_screen);
        app.add_plugins((LoadingPlugin, FrameUploadPlugin, FrameConvPlugin));
    }
}

#[cfg(test)]
#[path = "tests/frontend_tests.rs"]
mod tests;
