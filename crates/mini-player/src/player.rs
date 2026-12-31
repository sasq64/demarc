//! Plays a release: loads it, steps its core and has the UI to pick one, for an app
//! that has the screen and the input.

use retro_core::libretro;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use tracing::{info, warn};
use winit::event::{DeviceId, Touch, TouchPhase};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

use retro_core::audio::{AudioSink, rate_adjust, smooth_fill};
use retro_core::backend::{Backend, VideoFrame, frame_bytes};
use retro_core::retro_emu::RetroCoreThreaded;
use retro_core::{dylib_name, find_core};

use crate::load::{Boot, Demo, Loaded, Loader, Picture, c64_disk};
use crate::media::{self, Media};
use crate::platform::Platform;
use crate::roms::{MissingRoms, Pick, RomKind};
use crate::stars::Stars;
use crate::ui::{Button, Pages, Ui, UiRequest};
use database::emu_file::EmuFile;
use release_io::workfile::WorkFile;

mod gfx;
mod keys;
#[cfg(any(target_os = "android", target_os = "ios"))]
mod startup;
mod timing;
mod touch;

pub use gfx::*;
pub use keys::*;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub use startup::*;
pub use timing::*;
pub use touch::*;

pub const WINDOW_SIZE: (u32, u32) = (720, 576);

/// Use `local/` of the current directory as the Local folder, if there is one.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn use_local_dir() {
    if let Ok(dir) = std::path::Path::new("local").canonicalize()
        && dir.is_dir()
    {
        crate::paths::set_local_dir(dir);
    }
}

/// Phone text is read at arm's length on a small screen.
pub const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));
pub const UI_ZOOM: f32 = if MOBILE { 2.0 } else { 1.0 };
/// Window height in logical pixels past which the UI stops growing with it.
pub const UI_MAX_HEIGHT: f32 = if MOBILE { 600.0 } else { f32::INFINITY };
/// A second headset tap within this skips to the next release.
const DOUBLE_TAP: Duration = Duration::from_millis(400);
/// Autoplay moves on after this long without sound.
const AUTOPLAY_SILENCE: Duration = Duration::from_secs(10);

/// What plays a release and has the UI to pick one, for an app that has the screen and the input.
pub struct Player {
    pub core: Option<RetroCoreThreaded>,
    /// What is shown in place of a core.
    pub picture: Option<Picture>,
    /// There are files in `roms::import_dir`, for the VR app.
    pub imported: bool,
    /// The release `core` is running, kept for the temp dir it may sit in.
    pub work: Option<WorkFile>,
    pub core_frames: u64,
    pub ui: Ui,
    pub loader: Loader,
    pub gfx: Option<Gfx>,
    /// There is something to draw on, which there is not in the background on
    /// Android.
    pub visible: bool,
    /// What is on screen is out of date.
    pub redraw: bool,
    pub audio: AudioSink,
    /// Smoothed fill of `audio`, see `smooth_fill`.
    pub audio_fill: f64,
    /// Frames waiting out `Delays::video`, oldest first.
    pub frames: VecDeque<VideoFrame>,
    /// How many have gone into it.
    pub pulled: u64,
    /// How many frames the core's thread may run ahead, see `QUEUE`.
    pub queue: usize,
    /// What `settle` found of the queue.
    pub waiting: usize,
    pub queue_avg: f64,
    /// The release being loaded was picked, so scroll to it once it shows.
    pub picked: bool,
    /// The app is to scroll to the emulator at its first frame.
    pub reveal: bool,
    pub input: InputState,
    /// Run the core as fast as it goes.
    pub warp: bool,
    /// What is done has to show at once: the picture is not held back.
    pub live: bool,
    /// Set as the core goes, for the app to drop what it kept for that.
    pub unloaded: bool,
    pub delays: Delays,
    /// Frames since the picture was last undelayed, see `DELAY_RAMP`.
    pub idle_frames: usize,
    pub frame_time: Duration,
    pub next_frame: Instant,
    pub disk: u32,
    /// The disk the next release starts with.
    pub side: u32,
    /// The machine is started by itself, without a release.
    pub booted: bool,
    /// What it was started with, while it waits for a disk to boot.
    pub waits: Option<Boot>,
    /// The disk image in the first drive, for a machine that is `booted`, and whether its back is up.
    pub first: Option<(PathBuf, bool)>,
    /// What a C64 has of that.
    first_disk: Option<WorkFile>,
    /// The disk image in the second floppy drive, for every release that has one.
    pub second: Option<PathBuf>,
    /// A headset tap waiting to see if a second one follows.
    pub tap_at: Option<Instant>,
    /// Autoplay already asked for the next release.
    pub autoplayed: bool,
    pub perf: Option<Perf>,
    /// Where the databases are downloaded to, when they are.
    pub db_dir: Option<PathBuf>,
    pub db_paths: Vec<PathBuf>,
}

impl Player {
    /// One browsing the databases at `dbs`; only the first must exist. With a `db_dir` it first
    /// downloads newer ones into that.
    pub fn new(dbs: Vec<PathBuf>, db_dir: Option<PathBuf>, delays: Delays) -> Self {
        let mut ui = Ui::new();
        ui.ctx
            .options_mut(|o| o.input_options.max_click_dist *= slop());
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
            imported: false,
            work: None,
            core_frames: 0,
            ui,
            loader,
            gfx: None,
            visible: false,
            redraw: true,
            audio: AudioSink::default(),
            audio_fill: 0.0,
            frames: VecDeque::new(),
            pulled: 0,
            queue: 0,
            waiting: QUEUE,
            queue_avg: QUEUE as f64,
            picked: false,
            reveal: false,
            input: InputState::default(),
            warp: false,
            live: false,
            unloaded: false,
            delays,
            idle_frames: usize::MAX,
            frame_time: Duration::from_secs_f64(1.0 / 50.0),
            next_frame: Instant::now(),
            disk: 0,
            side: 0,
            booted: false,
            waits: None,
            first: None,
            first_disk: None,
            second: None,
            tap_at: None,
            autoplayed: false,
            perf: std::env::var_os("MINIMARC_PERF").map(|_| Perf::default()),
            db_dir,
            db_paths: dbs,
        }
    }

    /// Act on what the loader threads have finished.
    pub fn poll_loader(&mut self) {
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
            Some((Pick::Local | Pick::Disks, 0)) => self.ui.message("Could not copy the picked files"),
            Some((Pick::Local, _)) => {
                self.ui.reload_local();
                self.ui.message("Successfully imported to Local");
            }
            Some((Pick::Disks, _)) => self.imported = true,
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
                Loaded::Demo(_, demo) => (true, demo.and_then(|demo| self.start(*demo))),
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

    /// Drop the running core and the key state that went with it.
    pub fn unload(&mut self) {
        self.input.release_all();
        self.unloaded = true;
        self.warp = false;
        self.reveal = false;
        self.booted = false;
        self.waits = None;
        self.core = None;
        self.picture = None;
        self.work = None;
        self.autoplayed = false;
        self.audio.reset_silence();
        self.ui.clear_load_error();
        self.ui.paused = false;
        self.ui.touch_input = false;
        self.ui.platform = Platform::C64;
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
            booted,
        } = demo;
        // One core at a time: Android loads it in place, so the old instance
        // has to be gone before the new one starts.
        self.unload();
        if let Some(picture) = picture {
            if let Some(gfx) = self.gfx.as_mut() {
                gfx.zoomed &= gfx.picture;
            }
            self.ui.platform = platform;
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
        self.ui.platform = platform;
        if let Some(gfx) = self.gfx.as_mut() {
            let plain_zoom = platform.info().plain_zoom;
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
        let side = std::mem::take(&mut self.side);
        if side > 0 && side < core.get_number_of_disks() {
            core.set_disk(side);
            self.disk = side;
        }
        self.booted = booted.is_some();
        let has_disk = booted.as_ref().is_some_and(|own| own.has_disk && own.boot.disk == self.first);
        self.waits = booted.filter(|own| own.waits).map(|own| own.boot);
        if self.second.is_some() {
            core.set_floppy(1, self.second.clone());
        }
        self.core = Some(core);
        self.work = Some(work);
        if self.first.is_some() && !has_disk {
            self.insert_first();
        }
        self.reveal = std::mem::take(&mut self.picked);
        self.ui.info(&info);
        Ok(())
    }

    /// Have `image` in the first drive. A release has its own disks there, and a machine that waits for one starts
    /// again with it, see `hard_drive::prepare`.
    pub fn set_first(&mut self, image: Option<(PathBuf, bool)>) {
        if self.first != image {
            self.first = image;
            if self.first.is_some()
                && let Some(boot) = self.waits.take()
            {
                return self.boot(boot);
            }
            self.insert_first();
        }
    }

    fn insert_first(&mut self) {
        let Some(core) = self.core.as_mut().filter(|_| self.booted) else { return };
        let mut image = self.first.as_ref().map(|(image, _)| image.clone());
        if let Some((own, flipped)) = &self.first
            && self.ui.platform == Platform::C64
        {
            let disk = c64_disk(own, *flipped);
            self.first_disk = disk.inspect_err(|e| warn!("Could not insert {}: {e:#}", own.display())).ok();
            image = self.first_disk.as_ref().map(|disk| disk.path.clone());
        }
        core.insert_disk(image);
    }

    /// Have `image` in the second floppy drive.
    pub fn set_second(&mut self, image: Option<PathBuf>) {
        if self.second != image {
            self.second = image;
            if let Some(core) = self.core.as_mut() {
                core.set_floppy(1, self.second.clone());
            }
        }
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
    pub fn stop(&mut self) {
        self.unload();
        self.ui.playing = None;
        self.ui.emulator_keys = false;
        self.ui.info("");
        self.ui.open();
    }

    pub fn media(&mut self, m: Media) {
        match m {
            Media::Tap if self.tap_at.take().is_some() => self.skip(1),
            Media::Tap => self.tap_at = Some(Instant::now()),
            Media::Toggle => self.toggle_pause(),
            Media::Next => self.skip(1),
            Media::Prev => self.skip(-1),
        }
    }

    /// Load the release `d` steps along the list the running one was picked from.
    pub fn skip(&mut self, d: isize) {
        if let Some(file) = self.ui.step(d) {
            self.load(file);
        }
    }

    pub fn load(&mut self, file: EmuFile) {
        self.booted &= self.core.is_some();
        self.ui.playing = Some(file.clone());
        self.ui.clear_load_error();
        self.loader.load_demo(file);
    }

    /// Start a machine without a release.
    pub fn boot(&mut self, mut boot: Boot) {
        boot.disk = self.first.clone();
        self.unload();
        self.ui.playing = None;
        self.ui.info("");
        self.picked = true;
        self.booted = true;
        self.loader.boot(boot);
    }

    /// Something runs, or is about to.
    pub fn is_on(&self) -> bool {
        self.booted || self.core.is_some() || self.picture.is_some() || self.ui.playing.is_some()
    }

    /// Stop what runs or is being loaded.
    pub fn power_off(&mut self) {
        self.loader.cancel();
        self.stop();
    }

    /// Whether autoplay should move on: the release ended or went quiet.
    fn autoplay_done(&self) -> bool {
        let Some(core) = self.core.as_ref() else {
            return false;
        };
        crate::settings::get().autoplay
            && !self.booted
            && !self.autoplayed
            && !self.ui.paused
            && (core.has_exited()
                || self.audio.silent_for().is_some_and(|t| t >= AUTOPLAY_SILENCE))
    }

    /// Whether there is anything on the emulator's page.
    pub fn has_page(&self) -> bool {
        self.core.is_some() || self.picture.is_some() || self.ui.load_failed
    }

    pub fn redraw(&mut self) {
        self.redraw = true;
    }

    /// Whether a picked release has something to show at last.
    pub fn take_reveal(&mut self) -> bool {
        let shows = self.gfx.as_ref().is_some_and(|gfx| gfx.has_frame);
        shows && std::mem::take(&mut self.reveal)
    }

    /// Show pixels that are not a core's. It has to be unloaded.
    pub fn show(&mut self, (width, height): (u32, u32), aspect: f32, pixels: &[u32]) {
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.zoomed &= gfx.has_frame;
            gfx.picture = true;
            gfx.aspect = aspect;
            gfx.upload(width, height, pixels);
        }
    }

    /// What `step` last had to show.
    pub fn pixels(&self) -> Option<(u32, u32, &[u32])> {
        if let Some(picture) = &self.picture {
            return Some((picture.width, picture.height, &picture.pixels));
        }
        let frame = self.frames.front().filter(|_| self.core.is_some())?;
        Some((frame.width as u32, frame.height as u32, &frame.pixels))
    }

    /// Step the core one frame and hand the result to the GPU. Without a
    /// surface (on Android, in the background) the core only plays its sound.
    /// Whether there is something new to show.
    pub fn step(&mut self) -> bool {
        if let Some(perf) = self.perf.as_mut() {
            let core = self.core.as_ref();
            perf.tick(
                core.map_or(0, |c| c.frames_stepped()),
                core.map_or(0.0, |c| c.cpu_load()),
            );
        }
        if self.gfx.is_none() {
            return false;
        }
        let visible = self.visible;
        if visible {
            self.redraw();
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
        let mut new = false;
        if let (Some(p), Some(gfx)) = (self.picture.as_mut(), self.gfx.as_mut())
            && visible
            && ((!self.ui.paused && p.advance()) || !gfx.has_frame)
        {
            gfx.picture = true;
            gfx.aspect = p.width as f32 / p.height as f32;
            gfx.upload(p.width, p.height, &p.pixels);
            new = true;
        }
        if let Some(core) = self.core.as_ref() {
            core.keep_alive(self.ui.paused);
            core.set_warp(self.warp);
        }
        if self.core.is_none() || self.ui.paused {
            return new;
        }
        self.audio_fill = smooth_fill(self.audio_fill, self.audio.occupied_len());
        if let Some(perf) = self.perf.as_mut() {
            let n = self.audio.occupied_len();
            perf.latency = self.audio.latency();
            perf.audio_min = Some(perf.audio_min.map_or(n, |m| m.min(n)));
        }
        let adjust = rate_adjust(self.audio_fill, AUDIO_BUF.0, AUDIO_BUF.1);
        self.audio.set_adjust(adjust);

        self.idle_frames = if self.ui.touch_input || self.ui.soft_keyboard || self.live {
            0
        } else {
            self.idle_frames
                .saturating_add(1)
                .min(self.delays.frames(self.frame_time, self.audio.latency()) * DELAY_RAMP)
        };
        let delay = self.idle_frames / DELAY_RAMP;
        self.pull(delay);
        let (Some(core), Some(gfx)) = (self.core.as_ref(), self.gfx.as_mut()) else {
            return new;
        };
        if !visible {
            self.frames.clear();
            return new;
        }
        if let Some(frame) = self.frames.front() {
            gfx.aspect = core.aspect_ratio();
            gfx.upload(frame.width as u32, frame.height as u32, &frame.pixels);
            new = true;
        }
        new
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
        let shown = self.pulled - self.frames.len() as u64;
        let mut pulled = !grows && core.run();
        loop {
            if pulled {
                let frame = core.frame();
                if frame.width > 0 && frame.height > 0 {
                    self.frames.push_back(frame);
                    self.pulled += 1;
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
        if let Some(perf) = self.perf.as_mut() {
            perf.uneven += (self.pulled - self.frames.len() as u64 != shown + 1) as u32;
        }
        // A DOS or ST program changes it with the video mode.
        if self.ui.platform.info().changes_fps && core.fps() > 1.0 {
            self.frame_time = Duration::from_secs_f64(1.0 / core.fps());
        }
        self.core_frames = core.frames_stepped();
        self.flush_keys();
        self.end_click();
    }

    /// Whether it is time to `step`, which this takes as done.
    pub fn is_due(&mut self) -> bool {
        let now = Instant::now();
        let due = now >= self.next_frame;
        if due {
            // Skip missed frames rather than trying to catch up on them.
            self.next_frame = (self.next_frame + self.frame_time).max(now);
        }
        due
    }

    /// Run the UI over `input`. What it asks for goes to `ui_request`.
    pub fn run_ui(
        &mut self,
        input: egui::RawInput,
        pages: &mut dyn Pages,
    ) -> Option<(UiFrame, egui::PlatformOutput, Vec<UiRequest>)> {
        let gfx = self.gfx.as_mut()?;
        let began = Instant::now();
        let out = gfx.run_ui(&mut self.ui, input, pages);
        self.redraw |= out.0.repaint;
        if let Some(perf) = self.perf.as_mut() {
            perf.ui.add(began.elapsed());
        }
        Some(out)
    }

    /// Do what the UI asked for.
    pub fn ui_request(&mut self, request: UiRequest) {
        match request {
            UiRequest::Play(file) => {
                self.picked = true;
                self.load(file);
            }
            UiRequest::Shuffle => {
                // Shuffling a big list stalls this thread.
                self.unload();
                self.ui.info("");
                if let Some(file) = self.ui.shuffle() {
                    self.picked = true;
                    self.load(file);
                }
            }
            UiRequest::Fetch(url) => self.loader.fetch(url),
            UiRequest::UpdateDbs => {
                if let Some(dir) = &self.db_dir {
                    self.ui.db_updating = true;
                    self.loader.sync_db(dir.clone(), self.db_paths.clone(), true);
                }
            }
            // That needs the VR room.
            UiRequest::Create(_) => {}
        }
    }

    /// Whether a key was for the app itself.
    pub fn ui_key(
        &mut self,
        physical_key: PhysicalKey,
        logical_key: &Key,
        down: bool,
        repeat: bool,
    ) -> bool {
        if let PhysicalKey::Code(code) = physical_key {
            self.input.hold_meta(code, down);
        }
        if let Some(m) = media::from_key(logical_key) {
            if down && !repeat {
                self.media(m);
            }
            return true;
        }
        if is_back(physical_key, logical_key) {
            if down && !repeat {
                if self.ui.has_menu() {
                    self.ui.close_menu();
                    self.redraw();
                } else if self.ui.setup.take().is_some() {
                    self.redraw();
                } else if self.ui.has_settings() {
                    self.ui.close_settings();
                    self.redraw();
                } else if self.ui.one_page {
                    if !std::mem::take(&mut self.ui.emulator_keys) {
                        self.ui.back();
                    }
                    self.redraw();
                } else if !self.ui.is_open() {
                    self.ui.open();
                } else if self.has_page() {
                    self.ui.close();
                }
            }
            return true;
        }
        if self.ui.is_open()
            && self.ui.takes_input()
            && !self.ui.has_menu()
            && self.ui.setup.is_none()
            && let PhysicalKey::Code(code @ (KeyCode::ArrowLeft | KeyCode::ArrowRight)) =
                physical_key
        {
            if down && code == KeyCode::ArrowLeft {
                self.ui.back();
            } else if down {
                self.ui.forward();
            }
            return true;
        }
        false
    }
}

/// Android's Back has a logical key only.
pub fn is_back(physical: PhysicalKey, logical: &Key) -> bool {
    *logical == Key::Named(NamedKey::BrowserBack) || physical == PhysicalKey::Code(KeyCode::Escape)
}

fn load_core(platform: Platform, work: &WorkFile) -> Result<RetroCoreThreaded> {
    let platform = platform.info();
    let name = platform.core;
    let path = find_core(name).ok_or_else(|| anyhow!("could not find {}", dylib_name(name)))?;
    let system = (platform.system_dir)(work)?;
    let game = Some(work.path.as_path()).filter(|path| !path.as_os_str().is_empty());
    info!("Core: {}", path.display());
    info!("System dir: {}", system.display());
    RetroCoreThreaded::new(&path, &system, game, work.get_all_meta(), false)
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
