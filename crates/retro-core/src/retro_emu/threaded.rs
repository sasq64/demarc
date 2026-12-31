//! Runs a libretro core on a thread of its own, so the frontend never blocks on
//! emulation. Commands go out over a channel, finished frames come back.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use tracing::{error, trace};

use crate::audio::AudioOut;
use crate::backend::{
    Backend, GpuFrame, InputEvent, MAX_LATENCY, STATE_SKIPPING, VideoFrame, ViewFocus,
};
use crate::pixels::{FrameStatsLog, get_frame_diff, get_frame_stats, get_sample_diff};

use super::{FrameTarget, RetroCoreDirect};

/// Stack for the thread a core runs on. See the `stack_size` call in
/// [`RetroCoreThreaded::new`] for why the default is not enough.
pub(super) const WORKER_STACK_SIZE: usize = 32 * 1024 * 1024;

/// How long a key scheduled by [`RetroCmd::SendEvents`] stays down before the
/// matching release is sent. Long enough for any core to notice the press.
/// A click also hovers this long before it presses.
pub(super) const KEY_HOLD_FRAMES: u64 = 2;

/// The frame limit a backend starts with, from its `latency` meta.
pub(super) fn latency_from_meta(meta: &HashMap<String, String>) -> usize {
    let latency = meta
        .get("latency")
        .and_then(|l| l.parse().ok())
        .unwrap_or(3);
    clamp_latency(latency)
}

pub(super) fn clamp_latency(frames: usize) -> usize {
    frames.clamp(1, MAX_LATENCY)
}

/// The frames in the update channel, and how many the worker may put there.
struct Fill {
    queued: AtomicUsize,
    limit: AtomicUsize,
    epoch: Instant,
    /// Milliseconds since `epoch` the frontend last ticked.
    last_tick: AtomicU64,
    paused: AtomicBool,
    warp: AtomicBool,
}

impl Default for Fill {
    fn default() -> Self {
        Self {
            queued: AtomicUsize::new(0),
            limit: AtomicUsize::new(0),
            epoch: Instant::now(),
            last_tick: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            warp: AtomicBool::new(false),
        }
    }
}

impl Fill {
    fn tick(&self) {
        let ms = self.epoch.elapsed().as_millis() as u64;
        self.last_tick.store(ms, Ordering::Relaxed);
    }

    fn stalled(&self) -> bool {
        let ms = self.epoch.elapsed().as_millis() as u64;
        ms.saturating_sub(self.last_tick.load(Ordering::Relaxed)) > STALL_TIME.as_millis() as u64
    }
}

/// How long the frontend may go without ticking before the worker paces
/// itself on the audio ring instead.
const STALL_TIME: Duration = Duration::from_millis(100);

/// Commands the main thread sends to the worker that owns the `RetroCore`.
pub(super) enum RetroCmd {
    Reset,
    PressKey {
        code: u32,
        down: bool,
        mods: u16,
    },
    AddMouseMotion {
        dx: f32,
        dy: f32,
    },
    SetMousePosition {
        x: f32,
        y: f32,
    },
    SetMouseButtons {
        left: bool,
        right: bool,
        middle: bool,
    },
    SetJoypad {
        port: u32,
        id: u32,
        down: bool,
    },
    SetDisk {
        no: u32,
    },
    SetFloppy {
        drive: u32,
        image: Option<PathBuf>,
    },
    InsertDisk {
        image: Option<PathBuf>,
    },
    Unload,
    Skip {
        frames: u32,
    },
    SetFocus {
        focus: ViewFocus,
    },
    /// `(frame, event)` pairs, where the frame is relative to whenever the
    /// worker picks the command up — `0` meaning the next stepped frame.
    SendEvents {
        events: Vec<(u32, InputEvent)>,
    },
    SetAudioOut(AudioOut),
    CpuFrames(bool),
}

/// One step of a scheduled event, due on an absolute frame.
#[derive(Copy, Clone)]
pub(super) enum Scheduled {
    Key(u32, bool),
    Pointer(f32, f32, bool),
}

/// Play every scheduled input that is due by `frame` into the core.
pub(super) fn play_due(core: &mut RetroCoreDirect, queue: &mut Vec<(u64, Scheduled)>, frame: u64) {
    queue.retain(|&(at, step)| {
        if at > frame {
            return true;
        }
        match step {
            Scheduled::Key(code, down) => core.press_key(code, down, 0),
            Scheduled::Pointer(x, y, pressed) => core.set_pointer(x, y, pressed),
        }
        false
    });
}

/// A single stepped frame's worth of data, pushed from the worker to main thread
#[derive(Default)]
struct RetroUpdate {
    width: usize,
    height: usize,
    used_width: usize,
    used_height: usize,
    frame: Arc<Vec<u32>>,
    gpu: Option<GpuFrame>,
    audio: Vec<f32>,
    aspect_ratio: f32,
    sample_rate: f64,
    fps: f64,
    exited: bool,
    frame_diff: f32,
    aggregated_diff: f32,
    /// Share of the worker's time spent not waiting, over the last
    /// [`CPU_WINDOW`].
    cpu: f32,
}

pub struct RetroCoreThreaded {
    cmd_tx: mpsc::Sender<RetroCmd>,
    // Wrapped in a `Mutex` purely so the type is `Sync`: `mpsc::Receiver` is
    // `Send` but not `Sync`, and Bevy requires components to be `Sync`. All
    // access is through `&mut self` (`run`/`Drop`), so `get_mut` is used and
    // the lock is never actually contended.
    update_rx: Mutex<mpsc::Receiver<RetroUpdate>>,
    handle: Option<thread::JoinHandle<()>>,
    frame: Arc<Vec<u32>>,
    gpu: Option<GpuFrame>,
    /// Where `with_frame` reads a GPU frame's pixels from.
    #[cfg(unix)]
    ring: Option<Arc<super::dmabuf::Ring>>,
    cpu_frames: bool,
    /// Motion in the last frame handed over, and the moving average of it —
    /// see [`get_frame_diff`]. Together they are [`Self::screen_changed`].
    frame_diff: f32,
    aggregated_diff: f32,
    cpu: f32,
    silent: bool,
    exited: bool,
    frame_width: usize,
    frame_height: usize,
    used_width: usize,
    used_height: usize,
    audio: Vec<f32>,
    aspect_ratio: f32,
    aspect_tweak: f32,
    sample_rate: f64,
    fps: f64,
    disk_count: u32,
    /// Emulated frames stepped by the worker so far (shared with the worker
    /// thread); read by `--speed-test`.
    frames: Arc<AtomicU64>,
    /// Bitmask of what the core is doing, for the frontend — see the `STATE_*`
    /// constants in [`crate::backend`]. Like `frames`, shared with the worker
    /// and only ever read on the main thread.
    ///
    /// [`STATE_SKIPPING`] is *set* here on the main thread the moment a skip is
    /// requested, rather than by the worker once it picks the command up: the
    /// frontend polls this every displayed frame and would otherwise see the
    /// skip as already finished during the frame or two the command spends in
    /// the channel. The worker only ever clears it, on the frame the skip runs
    /// out, so the two sides never fight over the bit.
    state: Arc<AtomicU64>,
    fill: Arc<Fill>,
    speed_test: bool,
    info: Option<String>,
}

struct SetupResult {
    fps: f64,
    width: usize,
    height: usize,
    used: (usize, usize),
    disks: u32,
    #[cfg(unix)]
    ring: Option<Arc<super::dmabuf::Ring>>,
}

impl RetroCoreThreaded {
    pub fn new(
        core_path: &Path,
        system_dir: &Path,
        game: Option<&Path>,
        meta: HashMap<String, String>,
        speed_test: bool,
    ) -> Result<Self> {
        let core_path = core_path.to_path_buf();
        let system_dir = system_dir.to_path_buf();
        let game = game.map(|g| g.to_path_buf());

        let fill = Arc::new(Fill::default());
        fill.limit
            .store(latency_from_meta(&meta), Ordering::Relaxed);
        let worker_fill = Arc::clone(&fill);

        let (cmd_tx, cmd_rx) = mpsc::channel::<RetroCmd>();
        let (update_tx, update_rx) = mpsc::sync_channel::<RetroUpdate>(MAX_LATENCY);
        let (setup_tx, setup_rx) = mpsc::channel::<Result<SetupResult, String>>();

        let info = meta.get("info").cloned();
        let frames = Arc::new(AtomicU64::new(0));
        let worker_frames = Arc::clone(&frames);
        let state = Arc::new(AtomicU64::new(0));
        let worker_state = Arc::clone(&state);
        let handle = thread::Builder::new()
            .name("retro-emu".into())
            // Well above the 2 MiB default. Cores recurse deeply on this thread —
            // a dynarec or shader compiler can overflow the default and take the
            // process down with a SIGSEGV that looks nothing like a stack overflow.
            .stack_size(WORKER_STACK_SIZE)
            .spawn(move || {
                let mut core =
                    match RetroCoreDirect::new(&core_path, &system_dir, game.as_deref(), meta) {
                        Ok(mut core) => {
                            let _ = setup_tx.send(Ok(SetupResult {
                                fps: core.fps(),
                                width: core.get_frame_size().0,
                                height: core.get_frame_size().1,
                                used: core.get_used_frame_size(),
                                disks: core.get_number_of_disks(),
                                #[cfg(unix)]
                                ring: core.dmabuf.as_ref().map(|d| Arc::clone(&d.ring)),
                            }));
                            core
                        }
                        Err(e) => {
                            let _ = setup_tx.send(Err(e.to_string()));
                            return;
                        }
                    };
                worker_loop(
                    &mut core,
                    &cmd_rx,
                    &update_tx,
                    &worker_frames,
                    &worker_state,
                    &worker_fill,
                    speed_test,
                );
                // `core` is dropped here, running retro_deinit on this thread.
            })?;

        match setup_rx.recv() {
            Ok(Ok(SetupResult {
                fps,
                width,
                height,
                used,
                disks,
                #[cfg(unix)]
                ring,
            })) => Ok(Self {
                cmd_tx,
                update_rx: Mutex::new(update_rx),
                handle: Some(handle),
                frame: Arc::default(),
                gpu: None,
                #[cfg(unix)]
                ring,
                cpu_frames: false,
                frame_diff: 0.0,
                aggregated_diff: 0.0,
                cpu: 0.0,
                silent: true,
                exited: false,
                frame_width: width,
                frame_height: height,
                used_width: used.0,
                used_height: used.1,
                audio: Vec::new(),
                aspect_ratio: 0.0,
                aspect_tweak: 1.0,
                sample_rate: 0.0,
                fps,
                disk_count: disks,
                frames,
                state,
                fill,
                speed_test,
                info,
            }),
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(anyhow!("failed to create core: {e}"))
            }
            Err(_) => {
                let _ = handle.join();
                Err(anyhow!("retro worker thread exited before setup"))
            }
        }
    }
}

/// Longest the worker sleeps on a full queue before looking at its commands
/// again; the frontend wakes it sooner by taking a frame.
const THROTTLE_POLL: Duration = Duration::from_millis(5);

/// Frames in a row without samples after which a low ring is no reason to run.
const MAX_SOUNDLESS: u32 = 50;

const CPU_WINDOW: Duration = Duration::from_millis(250);

impl RetroCoreThreaded {
    /// Run flat out and unheard, dropping the frames nobody takes.
    pub fn set_warp(&self, warp: bool) {
        if self.fill.warp.swap(warp, Ordering::Relaxed) != warp {
            self.wake_worker();
        }
    }

    fn wake_worker(&self) {
        if let Some(handle) = &self.handle {
            handle.thread().unpark();
        }
    }
}

/// Worker-thread main loop
fn worker_loop(
    core: &mut RetroCoreDirect,
    cmd_rx: &mpsc::Receiver<RetroCmd>,
    update_tx: &mpsc::SyncSender<RetroUpdate>,
    frames: &AtomicU64,
    state: &AtomicU64,
    fill: &Fill,
    speed_test: bool,
) {
    // Input scheduled by `RetroCmd::SendEvents`, as (frame to fire on, step).
    // Frames are absolute counts of `frames`, so nothing can be scheduled into
    // the past.
    let mut key_queue: Vec<(u64, Scheduled)> = Vec::new();
    // Only opened when `DEMARC_FRAME_STATS` asks for a log; the average colour
    // it adds costs a couple of extra passes over the framebuffer.
    let mut stats_log = FrameStatsLog::from_env();
    // The log wants every pixel.
    core.set_cpu_frames(stats_log.is_some());
    let mut last_frame: Arc<Vec<u32>> = Arc::default();
    // A GPU frame has no pixels: it comes with `empty`, and with the samples
    // the frame diff needs.
    let empty: Arc<Vec<u32>> = Arc::default();
    let mut last_gpu: Option<GpuFrame> = None;
    let mut last_samples: Vec<u32> = Vec::new();
    // Frame buffers the core converts straight into; one is free again once
    // the frontend has dropped every other reference to it.
    let mut pool: Vec<Arc<Vec<u32>>> = Vec::new();
    let mut aggregated_diff = 0.0f32;
    let mut window_start = Instant::now();
    let mut idle = Duration::ZERO;
    let mut cpu = 0.0f32;
    let mut out: Option<AudioOut> = None;
    // A ring nothing is pushed to stays low.
    let mut soundless = 0u32;
    loop {
        let frame = frames.load(Ordering::Relaxed);

        // Drain all pending commands without blocking.
        loop {
            match cmd_rx.try_recv() {
                Ok(RetroCmd::SetAudioOut(o)) => out = Some(o),
                Ok(RetroCmd::CpuFrames(cpu)) => core.set_cpu_frames(cpu || stats_log.is_some()),
                Ok(cmd) => {
                    if apply_cmd(core, cmd, &mut key_queue, frame, state) {
                        return; // Unload
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }

        let full = fill.queued.load(Ordering::Acquire) >= fill.limit.load(Ordering::Relaxed);
        let warp = fill.warp.load(Ordering::Relaxed);
        let free_run = full
            && !fill.paused.load(Ordering::Relaxed)
            && (warp
                || soundless < MAX_SOUNDLESS
                    && out.as_ref().is_some_and(|o| o.is_low(fill.stalled())));
        if !core.visible || (!speed_test && full && !free_run) {
            let t = Instant::now();
            thread::park_timeout(THROTTLE_POLL);
            idle += t.elapsed();
            continue;
        }

        play_due(core, &mut key_queue, frame);

        if core.visible {
            let mut frame = match pool.iter_mut().position(|b| Arc::get_mut(b).is_some()) {
                Some(i) => pool.swap_remove(i),
                None => Arc::default(),
            };
            let (width, height) = core.get_frame_size();
            let pixels = Arc::get_mut(&mut frame).unwrap();
            pixels.resize(width * height, 0);
            core.frame_target = Some(FrameTarget {
                ptr: pixels.as_mut_ptr(),
                len: pixels.len(),
            });
            core.run();
            set_led_bits(state, core.led_bits());
            let written = core.frame_target.take().is_none();
            let gpu_frame = core.take_gpu_frame();
            // Count every emulated frame the core steps, including skipped ones.
            frames.fetch_add(1, Ordering::Relaxed);
            if core.skip_frames > 0 {
                pool.push(frame);
                core.skip_frames -= 1;
                if core.skip_frames == 0 {
                    set_state_bit(state, STATE_SKIPPING, false);
                }
                // Throw away the audio the core just produced.
                core.with_audio(|_| {});
                continue;
            }

            let (width, height) = core.get_frame_size();
            let (used_width, used_height) = core.get_used_frame_size();
            let pixels = Arc::get_mut(&mut frame).unwrap();
            let frame_diff;
            let gpu;
            if let Some((handle, samples)) = gpu_frame {
                pool.push(frame);
                frame = Arc::clone(&empty);
                (frame_diff, aggregated_diff) =
                    get_sample_diff(&samples, &last_samples, aggregated_diff);
                last_samples = samples;
                last_frame = Arc::clone(&empty);
                last_gpu = Some(Arc::clone(&handle));
                gpu = Some(handle);
            } else {
                if written {
                    pixels.truncate(width * height);
                } else if pixels.len() != width * height {
                    // The frame outgrew the buffer and went to `state.frame`.
                    pixels.clear();
                    core.with_frame(|_, _, fr| pixels.extend_from_slice(fr));
                } else {
                    // The core produced no frame this run.
                    pool.push(frame);
                    frame = Arc::clone(&last_frame);
                }
                if !Arc::ptr_eq(&frame, &last_frame) {
                    pool.push(Arc::clone(&frame));
                    last_gpu = None;
                    last_samples.clear();
                }
                gpu = last_gpu.clone();

                if let Some(log) = &mut stats_log {
                    let stats = get_frame_stats(&frame, &last_frame, width, aggregated_diff);
                    (frame_diff, aggregated_diff) = (stats.frame_diff, stats.aggregated_diff);
                    log.log(frames.load(Ordering::Relaxed), width, height, &stats);
                } else {
                    (frame_diff, aggregated_diff) =
                        get_frame_diff(&frame, &last_frame, width, aggregated_diff);
                }
                last_frame = Arc::clone(&frame);
            }

            let mut audio = Vec::new();
            core.with_audio(|s| audio.extend_from_slice(s));
            soundless = if audio.is_empty() { soundless + 1 } else { 0 };
            if let Some(out) = &out
                && !warp
            {
                out.push(core.sample_rate() as f32, &audio);
            }

            let window = window_start.elapsed();
            if window >= CPU_WINDOW {
                cpu = 1.0 - idle.as_secs_f32() / window.as_secs_f32();
                window_start = Instant::now();
                idle = Duration::ZERO;
            }

            let update = RetroUpdate {
                width,
                height,
                used_width,
                used_height,
                frame,
                gpu,
                audio,
                aspect_ratio: core.aspect_ratio(),
                sample_rate: core.sample_rate(),
                fps: core.fps(),
                exited: core.has_exited(),
                frame_diff,
                aggregated_diff,
                cpu,
            };
            if speed_test {
                // Benchmark: never block on the consumer. Hand off the latest frame
                // if there's room, otherwise drop it and keep emulating flat-out so
                // throughput reflects the core, not the (vsync-limited) main loop.
                match update_tx.try_send(update) {
                    Ok(()) | Err(mpsc::TrySendError::Full(_)) => {}
                    Err(mpsc::TrySendError::Disconnected(_)) => return,
                }
            } else if free_run {
                // Nobody is taking frames; drop this one rather than block.
            } else {
                fill.queued.fetch_add(1, Ordering::AcqRel);
                let t = Instant::now();
                if update_tx.send(update).is_err() {
                    return; // main side gone
                }
                idle += t.elapsed();
            }
        }
    }
}

/// Apply one command to the core. Returns `true` if the worker should stop.
///
/// `key_queue` is the worker's scheduled-input list and `frame` its current frame
/// counter; `SendEvents` appends to the former relative to the latter.
pub(super) fn apply_cmd(
    core: &mut RetroCoreDirect,
    cmd: RetroCmd,
    key_queue: &mut Vec<(u64, Scheduled)>,
    frame: u64,
    state: &AtomicU64,
) -> bool {
    match cmd {
        RetroCmd::Reset => core.reset(),
        RetroCmd::PressKey { code, down, mods } => core.press_key(code, down, mods),
        RetroCmd::AddMouseMotion { dx, dy } => core.add_mouse_motion(dx, dy),
        RetroCmd::SetMousePosition { x, y } => core.set_mouse_position(x, y),
        RetroCmd::SetMouseButtons {
            left,
            right,
            middle,
        } => core.set_mouse_buttons(left, right, middle),
        RetroCmd::SetJoypad { port, id, down } => core.set_joypad(port, id, down),
        RetroCmd::SetDisk { no } => {
            core.set_disk(no);
        }
        RetroCmd::SetFloppy { drive, image } => core.set_floppy(drive, image.as_deref()),
        RetroCmd::InsertDisk { image } => core.insert_disk(image.as_deref()),
        RetroCmd::SetFocus { focus } => {
            core.focus(focus);
        }
        RetroCmd::Unload => {
            core.unload();
            return true;
        }
        RetroCmd::SetAudioOut(_) => {}
        RetroCmd::CpuFrames(cpu) => core.set_cpu_frames(cpu),
        RetroCmd::Skip { frames } => {
            core.skip_frames = frames;
            // A zero-frame skip is a no-op, so make sure it doesn't leave the
            // bit the sender optimistically set standing forever.
            if frames == 0 {
                set_state_bit(state, STATE_SKIPPING, false);
            }
        }
        RetroCmd::SendEvents { events } => {
            for (at, event) in events {
                // Relative to now, so a core's startup keys can't land in the past.
                let at = frame + at as u64;
                match event {
                    InputEvent::Key(code) => {
                        key_queue.push((at, Scheduled::Key(code, true)));
                        key_queue.push((at + KEY_HOLD_FRAMES, Scheduled::Key(code, false)));
                    }
                    InputEvent::KeyState(code, down) => {
                        key_queue.push((at, Scheduled::Key(code, down)));
                    }
                    InputEvent::Click(x, y) => {
                        key_queue.push((at, Scheduled::Pointer(x, y, false)));
                        key_queue.push((at + KEY_HOLD_FRAMES, Scheduled::Pointer(x, y, true)));
                        key_queue.push((at + 2 * KEY_HOLD_FRAMES, Scheduled::Pointer(x, y, false)));
                    }
                }
            }
        }
    }
    false
}

/// Set or clear one bit of the shared state mask.
pub(super) fn set_state_bit(state: &AtomicU64, bit: u64, on: bool) {
    if on {
        state.fetch_or(bit, Ordering::Relaxed);
    } else {
        state.fetch_and(!bit, Ordering::Relaxed);
    }
}

/// Replace the LED half of the shared state mask with `bits`.
pub(super) fn set_led_bits(state: &AtomicU64, bits: u64) {
    let low = (1u64 << crate::backend::STATE_LEDS_SHIFT) - 1;
    let _ = state.try_update(Ordering::Relaxed, Ordering::Relaxed, |old| {
        let new = (old & low) | bits;
        (new != old).then_some(new)
    });
}

impl RetroCoreThreaded {
    /// As [`RetroCoreDirect::set_floppy`].
    pub fn set_floppy(&mut self, drive: u32, image: Option<PathBuf>) {
        let _ = self.cmd_tx.send(RetroCmd::SetFloppy { drive, image });
    }

    /// As [`RetroCoreDirect::insert_disk`].
    pub fn insert_disk(&mut self, image: Option<PathBuf>) {
        let _ = self.cmd_tx.send(RetroCmd::InsertDisk { image });
    }
}

impl Backend for RetroCoreThreaded {
    fn run(&mut self) -> bool {
        self.fill.tick();
        if let Ok(update) = self.update_rx.get_mut().unwrap().try_recv() {
            if !self.speed_test {
                self.fill.queued.fetch_sub(1, Ordering::AcqRel);
                self.wake_worker();
            }
            self.frame = update.frame;
            self.gpu = update.gpu;
            self.frame_diff = update.frame_diff;
            self.aggregated_diff = update.aggregated_diff;
            self.cpu = update.cpu;
            self.frame_width = update.width;
            self.frame_height = update.height;
            self.used_width = update.used_width;
            self.used_height = update.used_height;
            self.silent = crate::audio::is_silent(&update.audio);
            self.audio.extend_from_slice(&update.audio);
            self.aspect_ratio = update.aspect_ratio;
            self.sample_rate = update.sample_rate;
            self.fps = update.fps;
            self.exited = update.exited;
            true
        } else {
            trace!("Starving");
            false
        }
    }
    fn get_info(&self) -> Option<String> {
        self.info.clone()
    }

    fn set_latency(&mut self, frames: usize) {
        self.fill
            .limit
            .store(clamp_latency(frames), Ordering::Relaxed);
        self.wake_worker();
    }

    fn focus(&mut self, focus: ViewFocus) {
        let _ = self.cmd_tx.send(RetroCmd::SetFocus { focus });
    }

    fn set_audio_out(&mut self, out: AudioOut) -> bool {
        self.fill.tick();
        self.cmd_tx.send(RetroCmd::SetAudioOut(out)).is_ok()
    }

    fn keep_alive(&self, paused: bool) {
        self.fill.tick();
        self.fill.paused.store(paused, Ordering::Relaxed);
    }

    fn send_events(&mut self, events: &[(u32, InputEvent)]) {
        let _ = self.cmd_tx.send(RetroCmd::SendEvents {
            events: events.to_vec(),
        });
    }

    fn is_silent(&self) -> bool {
        self.silent
    }

    fn has_exited(&self) -> bool {
        self.exited
    }

    fn screen_activity(&self) -> f32 {
        self.aggregated_diff
    }

    fn screen_changed(&self) -> bool {
        self.frame_diff > 0.0
    }

    fn get_number_of_disks(&mut self) -> u32 {
        self.disk_count
    }
    fn reset(&mut self) {
        let _ = self.cmd_tx.send(RetroCmd::Reset);
    }
    fn set_disk(&mut self, no: u32) {
        if self.cmd_tx.send(RetroCmd::SetDisk { no }).is_err() {}
    }
    fn press_key(&mut self, code: u32, down: bool, mods: u16) {
        let _ = self.cmd_tx.send(RetroCmd::PressKey { code, down, mods });
    }
    fn add_mouse_motion(&mut self, dx: f32, dy: f32) {
        let _ = self.cmd_tx.send(RetroCmd::AddMouseMotion { dx, dy });
    }
    fn set_mouse_position(&mut self, x: f32, y: f32) {
        let _ = self.cmd_tx.send(RetroCmd::SetMousePosition { x, y });
    }
    fn set_mouse_buttons(&mut self, left: bool, right: bool, middle: bool) {
        let _ = self.cmd_tx.send(RetroCmd::SetMouseButtons {
            left,
            right,
            middle,
        });
    }
    fn set_joypad(&mut self, port: u32, id: u32, down: bool) {
        let _ = self.cmd_tx.send(RetroCmd::SetJoypad { port, id, down });
    }
    fn with_frame(&self, f: &mut dyn FnMut(usize, usize, &[u32])) {
        #[cfg(unix)]
        if self.gpu.is_some()
            && let Some(ring) = &self.ring
            && ring.with_newest(f)
        {
            return;
        }
        f(self.frame_width, self.frame_height, &self.frame);
    }
    fn frame(&self) -> VideoFrame {
        VideoFrame {
            width: self.frame_width,
            height: self.frame_height,
            pixels: Arc::clone(&self.frame),
            gpu: self.gpu.clone(),
        }
    }
    fn set_cpu_frames(&mut self, cpu: bool) {
        if cpu != self.cpu_frames {
            self.cpu_frames = cpu;
            let _ = self.cmd_tx.send(RetroCmd::CpuFrames(cpu));
        }
    }
    fn with_audio(&mut self, f: &mut dyn FnMut(&[f32])) {
        f(&self.audio);
        self.audio.clear();
    }
    fn get_frame_size(&self) -> (usize, usize) {
        (self.frame_width, self.frame_height)
    }
    fn get_used_frame_size(&self) -> (usize, usize) {
        (self.used_width, self.used_height)
    }
    fn aspect_ratio(&self) -> f32 {
        self.aspect_ratio * self.aspect_tweak
    }
    fn sample_rate(&self) -> f64 {
        self.sample_rate
    }
    fn fps(&self) -> f64 {
        self.fps
    }
    // fn unload(&mut self) {
    //     let _ = self.cmd_tx.send(RetroCmd::Unload);
    // }

    fn skip_frames(&mut self, frames: u32) {
        set_state_bit(&self.state, STATE_SKIPPING, frames > 0);
        let _ = self.cmd_tx.send(RetroCmd::Skip { frames });
    }
    fn state(&self) -> u64 {
        self.state.load(Ordering::Relaxed)
    }
    fn frames_stepped(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }
    fn queued_frames(&self) -> usize {
        self.fill.queued.load(Ordering::Relaxed)
    }
    fn cpu_load(&self) -> f32 {
        self.cpu
    }
}

/// How long to wait for the worker to shut the core down before giving up on
/// it. Generous: it covers a core still finishing the frame it is in the
/// middle of, and every core here is done long inside it. What it rules out is
/// the other case — a core wedged in its own shutdown taking the whole
/// application down with it, since this runs on the main thread while the user
/// is trying to quit.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

impl Drop for RetroCoreThreaded {
    fn drop(&mut self) {
        // Ask the worker to stop. It only checks for Unload at the top of its
        // loop, but with a bounded update channel it may currently be parked in
        // a full `update_tx.send()`. Keep draining the channel so that send
        // completes and the worker can loop back, observe the Unload, and
        // return — otherwise the join below would deadlock. `recv` returns Err
        // once the worker has dropped its SyncSender, which it does after the
        // core has been unloaded, so a disconnect means the join is free.
        let _ = self.cmd_tx.send(RetroCmd::Unload);
        self.wake_worker();
        let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
        let rx = self.update_rx.get_mut().unwrap();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(_) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // The worker is stuck inside the core — the one place this
                    // has been seen is a core whose emulation thread never
                    // stops. Leave it running rather than joining it: a hung
                    // worker would otherwise hang the caller, which is the main
                    // thread on its way out of the process.
                    error!("Core did not shut down in {SHUTDOWN_TIMEOUT:?}, leaving it running");
                    return;
                }
            }
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Compile-time guarantee that the direct core can be moved onto the worker
/// thread, and that the threaded handle is `Send + Sync` so it can live inside
/// a Bevy component (the `Emulator`).
const _: () = {
    fn _assert_send<T: Send>() {}
    fn _assert_send_sync<T: Send + Sync>() {}
    fn _check() {
        _assert_send::<RetroCoreDirect>();
        _assert_send_sync::<RetroCoreThreaded>();
    }
};
