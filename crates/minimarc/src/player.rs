//! The window: the VICE libretro core through the lottes CRT shader, with the
//! picker drawn over it.

use retro_core::libretro;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use tracing::info;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceId, ElementState, KeyEvent, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::window::{Window, WindowId};

use retro_core::audio::{AudioSink, rate_adjust, smooth_fill};
use retro_core::backend::{Backend, VideoFrame, frame_bytes};
use retro_core::retro_emu::RetroCoreThreaded;
use retro_core::{dylib_name, find_core};

use crate::load::{Demo, Loaded, Loader, Picture, Platform};
use crate::media::{self, Media};
use crate::roms::{MissingRoms, Pick, RomKind};
use crate::stars::Stars;
use crate::ui::{Button, Ui};
use database::emu_file::EmuFile;
use release_io::workfile::WorkFile;

mod gfx;
mod keys;
#[cfg(any(target_os = "android", target_os = "ios"))]
mod startup;
mod timing;
mod touch;

use gfx::*;
pub(crate) use keys::key_by_name;
use keys::*;
#[cfg(target_os = "android")]
pub use startup::android_main;
#[cfg(target_os = "ios")]
pub use startup::ios_setup;
use timing::*;
use touch::*;

const WINDOW_SIZE: (u32, u32) = (720, 576);

/// Phone text is read at arm's length on a small screen.
const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));
const UI_ZOOM: f32 = if MOBILE { 2.0 } else { 1.0 };
/// Window height in logical pixels past which the UI stops growing with it.
const UI_MAX_HEIGHT: f32 = if MOBILE { 600.0 } else { f32::INFINITY };
/// A second headset tap within this skips to the next release.
const DOUBLE_TAP: Duration = Duration::from_millis(400);
/// Autoplay moves on after this long without sound.
const AUTOPLAY_SILENCE: Duration = Duration::from_secs(10);

pub struct App {
    core: Option<RetroCoreThreaded>,
    /// What is shown in place of a core.
    picture: Option<Picture>,
    platform: Platform,
    /// The release `core` is running, kept for the temp dir it may sit in.
    work: Option<WorkFile>,
    core_frames: u64,
    ui: Ui,
    loader: Loader,
    gfx: Option<Gfx>,
    audio: AudioSink,
    /// Smoothed fill of `audio`, see `smooth_fill`.
    audio_fill: f64,
    /// Frames waiting out `VIDEO_DELAY`, oldest first.
    frames: VecDeque<VideoFrame>,
    /// How many frames the core's thread may run ahead, see `QUEUE`.
    queue: usize,
    /// What `settle` found of the queue.
    waiting: usize,
    queue_avg: f64,
    alt: bool,
    shift: bool,
    ctrl: bool,
    /// Android's meta state, which winit does not pass on.
    meta: i32,
    /// What each held physical key sent, so its release cancels that key even
    /// if the modifiers changed in between, and the shift it forced on the C64.
    pressed: HashMap<KeyCode, (libretro::retro_key, Option<bool>)>,
    /// Key changes not yet given to the core, see `flush_keys`.
    key_queue: VecDeque<(libretro::retro_key, bool, u16)>,
    /// The core frame each key the core has down went down on.
    keys_down: HashMap<libretro::retro_key, u64>,
    last_key_frame: Option<u64>,
    /// Every finger currently down and where, so a second one can veto the
    /// swipe.
    touches: Vec<(u64, (f64, f64))>,
    /// Fingers that came down on the picker, which are egui's until lifted.
    ui_touches: Vec<u64>,
    cursor: (f64, f64),
    /// The mouse button went down on the emulator.
    mouse_touch: bool,
    /// The release being loaded was picked, so scroll to it once it shows.
    picked: bool,
    /// Letting go of the quit strip asked for it.
    quit: bool,
    /// Scroll to the emulator at its first frame.
    reveal: bool,
    /// Whether each touch device seen is a touchpad, see [`is_touchpad`].
    touchpads: HashMap<DeviceId, bool>,
    /// How far apart two fingers started, while they may still pinch.
    pinch: Option<f64>,
    gesture: Gesture,
    /// The finger holding a mouse button on the key bar, apart from `gesture`
    /// so another finger can move the mouse meanwhile.
    mouse: Option<(u64, Button)>,
    /// The core frame a tap's left click ends on.
    click: Option<u64>,
    /// Mouse movement not yet a whole mouse unit.
    mouse_rest: (f64, f64),
    /// Frames since the picture was last undelayed, see `DELAY_RAMP`.
    idle_frames: usize,
    frame_time: Duration,
    next_frame: Instant,
    disk: u32,
    /// A headset tap waiting to see if a second one follows.
    tap_at: Option<Instant>,
    /// Autoplay already asked for the next release.
    autoplayed: bool,
    perf: Option<Perf>,
    /// Where the databases are downloaded to, when they are.
    db_dir: Option<PathBuf>,
    db_paths: Vec<PathBuf>,
}

impl App {
    /// An app browsing the databases at `dbs`; only the first must exist.
    pub fn new(dbs: Vec<PathBuf>) -> Self {
        Self::with_db_dir(dbs, None)
    }

    /// [`App::new`], first downloading newer databases into `db_dir`.
    pub fn with_db_dir(dbs: Vec<PathBuf>, db_dir: Option<PathBuf>) -> Self {
        let mut ui = Ui::new();
        let loader = Loader::new();
        match &db_dir {
            Some(dir) => {
                ui.db_updated = Some(crate::dbsync::last_updated(dir));
                loader.sync_db(dir.clone(), dbs.clone(), false);
            }
            None => loader.load_db(dbs.clone()),
        }
        Self {
            core: None,
            picture: None,
            platform: Platform::C64,
            work: None,
            core_frames: 0,
            ui,
            loader,
            gfx: None,
            audio: AudioSink::default(),
            audio_fill: 0.0,
            frames: VecDeque::new(),
            queue: 0,
            waiting: QUEUE,
            queue_avg: QUEUE as f64,
            alt: false,
            shift: false,
            ctrl: false,
            pressed: HashMap::new(),
            key_queue: VecDeque::new(),
            keys_down: HashMap::new(),
            last_key_frame: None,
            touches: Vec::new(),
            ui_touches: Vec::new(),
            cursor: (0.0, 0.0),
            mouse_touch: false,
            picked: false,
            quit: false,
            reveal: false,
            meta: 0,
            touchpads: HashMap::new(),
            mouse: None,
            click: None,
            pinch: None,
            gesture: Gesture::None,
            mouse_rest: (0.0, 0.0),
            idle_frames: usize::MAX,
            frame_time: Duration::from_secs_f64(1.0 / 50.0),
            next_frame: Instant::now(),
            disk: 0,
            tap_at: None,
            autoplayed: false,
            perf: std::env::var_os("MINIMARC_PERF").map(|_| Perf::default()),
            db_dir,
            db_paths: dbs,
        }
    }

    /// Act on what the loader threads have finished.
    fn poll_loader(&mut self) {
        match crate::roms::take_picked() {
            Some((Pick::Roms(kind), _)) => {
                let name = kind.name();
                match kind.import() {
                    Ok(0) => self
                        .ui
                        .message(format!("No new {name} found in the picked files")),
                    Ok(_) => self.ui.message(format!("{name} successfully imported")),
                    Err(e) => self.ui.error(&format!("Could not import {name}: {e:#}")),
                }
            }
            Some((Pick::Local, 0)) => self.ui.message("Could not copy the picked files"),
            Some((Pick::Local, _)) => {
                self.ui.reload_local();
                self.ui.message("Successfully imported to Local");
            }
            None => {}
        }
        while let Some(loaded) = self.loader.poll() {
            let (demo, result) = match loaded {
                Loaded::Db(dbs) => {
                    self.refresh_db_date();
                    (false, dbs.and_then(|dbs| self.ui.set_db(dbs)))
                }
                Loaded::DbSynced(result) => {
                    self.ui.db_updating = false;
                    self.refresh_db_date();
                    match result {
                        Ok(true) => self.ui.message("Databases updated"),
                        Ok(false) => self.ui.message("Databases are up to date"),
                        Err(e) => self.ui.error(&format!("{e:#}")),
                    }
                    self.redraw();
                    continue;
                }
                Loaded::Demo(_, demo) => (true, demo.and_then(|demo| self.start(demo))),
                Loaded::Fetched(result) => {
                    self.ui.fetched(result);
                    self.redraw();
                    continue;
                }
            };
            if let Err(e) = result {
                tracing::error!("{e:#}");
                if !demo {
                    self.ui.error(&format!("{e:#}"));
                    self.ui.open();
                    continue;
                }
                self.unload();
                self.ui.load_error(&format!("{e:#}"));
                if std::mem::take(&mut self.picked) {
                    self.ui.close();
                }
                match e.downcast_ref::<MissingRoms>() {
                    Some(missing) if cfg!(target_os = "android") => {
                        self.ui.message_import(rom_message(missing), missing.kind)
                    }
                    Some(missing) => self.ui.message(rom_message(missing)),
                    None => {}
                }
            }
        }
    }

    fn refresh_db_date(&mut self) {
        if let Some(dir) = &self.db_dir {
            self.ui.db_updated = Some(crate::dbsync::last_updated(dir));
        }
    }

    /// Drop the running core and the key and touch state that went with it.
    fn unload(&mut self) {
        self.cancel_touch();
        self.pressed.clear();
        self.key_queue.clear();
        self.keys_down.clear();
        self.last_key_frame = None;
        self.reveal = false;
        self.click = None;
        self.core = None;
        self.picture = None;
        self.work = None;
        self.autoplayed = false;
        self.audio.reset_silence();
        self.ui.clear_load_error();
        self.ui.paused = false;
        self.ui.touch_input = false;
        self.ui.amiga = false;
        self.ui.dos = false;
        self.ui.spectrum = false;
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.has_frame = false;
        }
    }

    /// Replace the running core with one booting `demo`.
    fn start(&mut self, demo: Demo) -> Result<()> {
        let Demo {
            platform,
            work,
            events,
            info,
            picture,
        } = demo;
        // One core at a time: Android loads it in place, so the old instance
        // has to be gone before the new one starts.
        self.unload();
        if let Some(picture) = picture {
            if let Some(gfx) = self.gfx.as_mut() {
                gfx.zoomed &= gfx.picture;
            }
            self.platform = platform;
            self.picture = Some(picture);
            self.ui.paused = true;
            self.frame_time = Duration::from_secs_f64(1.0 / ilbm::CYCLE_FPS);
            self.work = Some(work);
            self.reveal = std::mem::take(&mut self.picked);
            self.ui.info(&info);
            return Ok(());
        }
        let mut core = load_core(platform, &work)?;
        if let Platform::Tracker(_) = platform {
            // Park the tracker's pointer in the corner, out of the way.
            Backend::add_mouse_motion(&mut core, 10000.0, 10000.0);
        }
        self.platform = platform;
        self.ui.amiga = matches!(platform, Platform::Amiga | Platform::AtariSt);
        self.ui.dos = matches!(platform, Platform::Dos | Platform::Cpc | Platform::Tic80);
        self.ui.spectrum = platform == Platform::Spectrum;
        self.ui.atari_xl = platform == Platform::AtariXl;
        if let Some(gfx) = self.gfx.as_mut() {
            let plain_zoom = matches!(
                platform,
                Platform::Amiga
                    | Platform::Dos
                    | Platform::AtariSt
                    | Platform::AtariXl
                    | Platform::Spectrum
                    | Platform::Cpc
                    | Platform::Tic80
            );
            gfx.zoomed &= gfx.plain_zoom == plain_zoom && !gfx.picture;
            gfx.plain_zoom = plain_zoom;
            gfx.picture = false;
        }
        let fps = if core.fps() > 1.0 { core.fps() } else { 50.0 };
        self.frame_time = Duration::from_secs_f64(1.0 / fps);
        core.send_events(&events);
        self.audio.set_low_water(AUDIO_BUF.0);
        core.set_audio_out(self.audio.out());
        self.core_frames = 0;
        self.audio_fill = 0.0;
        self.frames.clear();
        self.queue = 0;
        self.waiting = QUEUE;
        self.queue_avg = QUEUE as f64;
        self.disk = 0;
        self.core = Some(core);
        self.work = Some(work);
        self.reveal = std::mem::take(&mut self.picked);
        self.ui.info(&info);
        Ok(())
    }

    fn toggle_pause(&mut self) {
        self.ui.paused = !self.ui.paused;
    }

    /// Show the running release's page, from its db's `release_url` template.
    fn open_web(&self) {
        let Some(work) = self.work.as_ref() else {
            return;
        };
        crate::web::open_release(
            &work.get_meta_or("release_url", ""),
            &work.get_meta_or("id", ""),
            &work.get_meta_or("release_css", ""),
        );
    }

    /// Unload the running release and go back to the picker.
    fn stop(&mut self) {
        self.unload();
        self.ui.playing = None;
        self.ui.info("");
        self.ui.open();
    }

    fn media(&mut self, m: Media) {
        match m {
            Media::Tap if self.tap_at.take().is_some() => self.skip(1),
            Media::Tap => self.tap_at = Some(Instant::now()),
            Media::Toggle => self.toggle_pause(),
            Media::Next => self.skip(1),
            Media::Prev => self.skip(-1),
        }
    }

    /// Load the release `d` steps along the list the running one was picked from.
    fn skip(&mut self, d: isize) {
        if let Some(file) = self.ui.step(d) {
            self.load(file);
        }
    }

    fn load(&mut self, file: EmuFile) {
        self.ui.playing = Some(file.clone());
        self.ui.clear_load_error();
        self.loader.load_demo(file);
    }

    /// Whether autoplay should move on: the release ended or went quiet.
    fn autoplay_done(&self) -> bool {
        let Some(core) = self.core.as_ref() else {
            return false;
        };
        crate::settings::get().autoplay
            && !self.autoplayed
            && !self.ui.paused
            && (core.has_exited()
                || self.audio.silent_for().is_some_and(|t| t >= AUTOPLAY_SILENCE))
    }

    /// Whether there is anything on the emulator's page.
    fn has_page(&self) -> bool {
        self.core.is_some() || self.picture.is_some() || self.ui.load_failed
    }

    fn redraw(&self) {
        if let Some(gfx) = self.gfx.as_ref() {
            gfx.window.request_redraw();
        }
    }

    /// Scroll to a picked release once it has something to show.
    fn reveal(&mut self) {
        if self.reveal && self.gfx.as_ref().is_some_and(|g| g.has_frame) {
            self.reveal = false;
            self.ui.close_menu();
            self.cancel_touch();
            self.ui.close();
        }
    }

    /// Step the core one frame and hand the result to the GPU. Without a
    /// surface (on Android, in the background) the core only plays its sound.
    fn step(&mut self) {
        if let Some(perf) = self.perf.as_mut() {
            let core = self.core.as_ref();
            perf.tick(
                core.map_or(0, |c| c.frames_stepped()),
                core.map_or(0.0, |c| c.cpu_load()),
            );
        }
        let Some(gfx) = self.gfx.as_ref() else {
            return;
        };
        let visible = gfx.surface.is_some();
        if visible {
            gfx.window.request_redraw();
            self.check_long_press();
        }
        // On Android every change of output can close the stream.
        if cfg!(target_os = "android") && self.audio.failed() {
            self.audio.deactivate();
            self.audio.activate();
        }
        self.poll_loader();
        for m in media::take() {
            self.media(m);
        }
        match crate::web::take() {
            Some(crate::web::Request::Open(path)) => self.ui.goto(path),
            Some(crate::web::Request::Run(file)) => {
                self.picked = true;
                self.load(file);
            }
            None => {}
        }
        if self.autoplay_done() {
            self.autoplayed = true;
            self.skip(1);
        }
        if self.tap_at.is_some_and(|t| t.elapsed() >= DOUBLE_TAP) {
            self.tap_at = None;
            self.toggle_pause();
        }
        if let (Some(p), Some(gfx)) = (self.picture.as_mut(), self.gfx.as_mut())
            && visible
            && ((!self.ui.paused && p.advance()) || !gfx.has_frame)
        {
            gfx.picture = true;
            gfx.aspect = p.width as f32 / p.height as f32;
            gfx.upload(p.width, p.height, &p.pixels);
        }
        self.reveal();
        if let Some(core) = self.core.as_ref() {
            core.keep_alive(self.ui.paused);
            core.set_warp(self.gesture.warp());
        }
        if self.core.is_none() || self.ui.paused {
            return;
        }
        self.audio_fill = smooth_fill(self.audio_fill, self.audio.occupied_len());
        if let Some(perf) = self.perf.as_mut() {
            let n = self.audio.occupied_len();
            perf.latency = self.audio.latency();
            perf.audio_min = Some(perf.audio_min.map_or(n, |m| m.min(n)));
        }
        let adjust = rate_adjust(self.audio_fill, AUDIO_BUF.0, AUDIO_BUF.1);
        self.audio.set_adjust(adjust);

        self.idle_frames = if self.ui.touch_input || self.ui.soft_keyboard {
            0
        } else {
            self.idle_frames
                .saturating_add(1)
                .min(delay_frames(self.frame_time, self.audio.latency()) * DELAY_RAMP)
        };
        let delay = self.idle_frames / DELAY_RAMP;
        self.pull(delay);
        let (Some(core), Some(gfx)) = (self.core.as_ref(), self.gfx.as_mut()) else {
            return;
        };
        if !visible {
            self.frames.clear();
            return;
        }
        if let Some(frame) = self.frames.front() {
            gfx.aspect = core.aspect_ratio();
            gfx.upload(frame.width as u32, frame.height as u32, &frame.pixels);
        }
        self.reveal();
    }

    /// Take the next frame off the core's thread, leaving the one to show at
    /// the front of `frames`.
    fn pull(&mut self, delay: usize) {
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let queue = delay.clamp(1, QUEUE);
        // A queue that may grow does so by a frame left in it.
        let grows = queue > std::mem::replace(&mut self.queue, queue);
        core.set_latency(queue);
        let queued = core.queued_frames();
        let mut pulled = !grows && core.run();
        loop {
            if pulled {
                let frame = core.frame();
                if frame.width > 0 && frame.height > 0 {
                    self.frames.push_back(frame);
                }
            }
            if core.queued_frames() <= queue {
                break;
            }
            pulled = core.run();
            if !pulled {
                break;
            }
        }
        self.waiting = settle(self.waiting, &mut self.queue_avg, queued).min(queue);
        while self.frames.len() > delay.saturating_sub(self.waiting) + 1 {
            self.frames.pop_front();
        }
        // A DOS or ST program changes it with the video mode.
        if matches!(self.platform, Platform::Dos | Platform::AtariSt) && core.fps() > 1.0 {
            self.frame_time = Duration::from_secs_f64(1.0 / core.fps());
        }
        self.core_frames = core.frames_stepped();
        self.flush_keys();
        self.end_click();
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
            if let PhysicalKey::Code(code) = physical_key {
                let bit = meta_bit(*code);
                self.meta = if down {
                    self.meta | bit
                } else {
                    self.meta & !bit
                };
            }
            if let Some(m) = media::from_key(logical_key) {
                if down && !repeat {
                    self.media(m);
                }
                return true;
            }
            // Android's Back has a logical key only.
            if *logical_key == Key::Named(NamedKey::BrowserBack)
                || *physical_key == PhysicalKey::Code(KeyCode::Escape)
            {
                if down && !repeat {
                    if self.ui.has_menu() {
                        self.ui.close_menu();
                        self.redraw();
                    } else if self.ui.has_settings() {
                        self.ui.close_settings();
                        self.redraw();
                    } else if !self.ui.is_open() {
                        self.cancel_touch();
                        self.ui.open();
                    } else if self.has_page() {
                        self.cancel_touch();
                        self.ui.close();
                    }
                }
                return true;
            }
            if self.ui.is_open()
                && !self.ui.has_menu()
                && let PhysicalKey::Code(code @ (KeyCode::ArrowLeft | KeyCode::ArrowRight)) =
                    physical_key
            {
                if down && *code == KeyCode::ArrowLeft {
                    self.ui.back();
                } else if down {
                    self.ui.forward();
                }
                return true;
            }
        }
        if let WindowEvent::Touch(t) = event {
            if t.phase == TouchPhase::Started {
                self.ui_touches.retain(|id| *id != t.id);
                if !self.ui.takes_input() {
                    return false;
                }
                self.ui_touches.push(t.id);
            } else if !self.ui_touches.contains(&t.id) {
                return false;
            }
            let was = self.gesture;
            self.nav_touch(t);
            let mut t = *t;
            if let Gesture::Pan { id, y, .. } = match self.gesture {
                Gesture::Pan { .. } => self.gesture,
                _ => was,
            } && id == t.id
            {
                t.location.y = y;
            }
            if matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                self.ui_touches.retain(|id| *id != t.id);
            }
            if let Some(gfx) = self.gfx.as_mut() {
                let event = WindowEvent::Touch(t);
                let _ = gfx.egui_state.on_window_event(&gfx.window, &event);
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
        if !self.ui.takes_input() && !follow {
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
            && self.meta != 0
            && let Some(code) = letter_keycode(&key.logical_key)
            && let Some(c) = builtin_char(code, full_meta(self.meta))
        {
            key.logical_key = Key::Character(c.to_string().into());
            key.text = key.text.take().map(|_| c.to_string().into());
        }
        if let Some(gfx) = self.gfx.as_mut() {
            let _ = gfx.egui_state.on_window_event(&gfx.window, &event);
        }
        input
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
        if let Some(gfx) = self.gfx.as_mut() {
            match gfx.resume() {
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
            .and_then(|window| Gfx::new(Arc::new(window), &self.ui.ctx))
        {
            Ok(gfx) => {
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
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.surface = None;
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
            if let Some(gfx) = self.gfx.as_ref() {
                gfx.window.request_redraw();
            }
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gfx) = self.gfx.as_mut() {
                    gfx.resize(size);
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
            WindowEvent::RedrawRequested => {
                if let Some(gfx) = self.gfx.as_mut() {
                    self.ui.key_held = self.mouse.map(|(_, b)| b).or(self.gesture.held());
                    let began = Instant::now();
                    let (frame, picked) = gfx.run_ui(&mut self.ui);
                    let drawn = Instant::now();
                    if frame.repaint {
                        gfx.window.request_redraw();
                    }
                    let stars = frame.stars > 0.0;
                    // Paced by the display; `step` starts it again if not shown.
                    if gfx.render(frame) && stars {
                        gfx.window.request_redraw();
                    }
                    if let Some(perf) = self.perf.as_mut() {
                        perf.ui.add(drawn - began);
                        perf.render.add(drawn.elapsed());
                    }
                    if let Some(file) = picked {
                        self.picked = true;
                        self.load(file);
                    }
                    if std::mem::take(&mut self.ui.shuffle_requested) {
                        // Shuffling a big list stalls this thread.
                        self.unload();
                        self.ui.info("");
                        if let Some(file) = self.ui.shuffle() {
                            self.picked = true;
                            self.load(file);
                        }
                    }
                    if let Some(url) = self.ui.fetch_request.take() {
                        self.loader.fetch(url);
                    }
                    if std::mem::take(&mut self.ui.db_update_requested)
                        && let Some(dir) = &self.db_dir
                    {
                        self.ui.db_updating = true;
                        self.loader.sync_db(dir.clone(), self.db_paths.clone(), true);
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_frame {
            // Skip missed frames rather than trying to catch up on them.
            self.next_frame = (self.next_frame + self.frame_time).max(now);
            self.step();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

fn load_core(platform: Platform, work: &WorkFile) -> Result<RetroCoreThreaded> {
    let name = platform.core();
    let path = find_core(name).ok_or_else(|| {
        anyhow!(
            "could not find {} — set DEMARC_CORE_DIR, or run demarc once to \
             download it into the core cache",
            dylib_name(name)
        )
    })?;
    let system = platform.system_dir(work)?;
    info!("Core: {}", path.display());
    info!("System dir: {}", system.display());
    RetroCoreThreaded::new(&path, &system, Some(&work.path), work.get_all_meta(), false)
        .with_context(|| format!("could not start {}", path.display()))
}

fn rom_message(missing: &MissingRoms) -> String {
    let (needs, files) = match missing.kind {
        RomKind::Kickstart => ("Amiga demos need the Kickstart ROMs", "Kickstart files"),
        RomKind::Tos => ("Atari demos need a TOS ROM", "TOS images"),
    };
    let own = if cfg!(target_os = "android") {
        "\n".to_owned()
    } else {
        format!(
            "Copy your own {files} to\n{}",
            missing.kind.user_dir().display()
        )
    };
    format!("{needs}\nMissing: {}\n{own}", missing.names)
}

#[cfg(test)]
#[path = "tests/player_tests.rs"]
mod tests;
