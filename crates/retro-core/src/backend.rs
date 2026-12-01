//! The interface the frontend uses to drive an emulated view, and the shared
//! frame representation that goes with it.
//!
//! Deliberately free of any libretro dependency: the libretro cores in
//! [`crate::retro_emu`] are only one implementation, alongside the image, music,
//! Flash and Wine backends.

use std::any::Any;
use std::sync::Arc;

use crate::audio::AudioOut;

/// A frame already on the GPU, as the frontend's
/// [`FrameImporter`](crate::frame_import::FrameImporter) made it.
pub type GpuFrame = Arc<dyn Any + Send + Sync>;

/// A finished frame of packed RGBA pixels, cheap to clone and hold on to.
/// A frame with `gpu` set has no `pixels`.
#[derive(Clone, Default)]
pub struct VideoFrame {
    pub width: usize,
    pub height: usize,
    pub pixels: Arc<Vec<u32>>,
    pub gpu: Option<GpuFrame>,
}

impl VideoFrame {
    pub fn same(a: &VideoFrame, b: &VideoFrame) -> bool {
        match (&a.gpu, &b.gpu) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => Arc::ptr_eq(&a.pixels, &b.pixels),
            _ => false,
        }
    }
}

/// One scheduled input for [`Backend::send_events`].
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum InputEvent {
    /// A retro keycode, released two frames after it is pressed.
    Key(u32),
    /// A retro keycode going down or up, with no release to follow.
    KeyState(u32, bool),
    /// A left click at a position normalized 0..1 over the frame.
    Click(f32, f32),
}

/// How much of the user's attention a view has, handed to the backend by
/// [`Backend::focus`].
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum ViewFocus {
    /// Not on screen at all: another view is maximized over this one.
    Invisible,
    /// Drawn as one tile of the grid, but not the selected view.
    Visible,
    /// The selected view — exactly one emulator has this at a time, whether it
    /// is maximized or one tile among many.
    #[default]
    Focus,
}

/// The non-libretro views that take plain-key navigation.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum MediaKind {
    Music,
    Video,
    Image,
}

/// A navigation command for a [`MediaKind`] backend.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum MediaCmd {
    NextSong,
    PrevSong,
    /// Seconds to move forward (or back, when negative).
    Seek(i32),
    NextSubtitle,
}

/// Bit in the mask returned by [`Backend::state`]: the backend is fast-forwarding
/// through the frames asked for by [`Backend::skip_frames`] and has not caught up
/// yet. Cleared on the frame the skip runs out.
pub const STATE_SKIPPING: u64 = 1 << 0;

/// The upper half of [`Backend::state`]: bits 32..48 are the core's LEDs,
/// bits 48..56 how many it has reported.
pub const STATE_LEDS_SHIFT: u32 = 32;

/// The LED count and on/off mask from a [`Backend::state`] mask.
pub fn leds(state: u64) -> (usize, u16) {
    (
        ((state >> 48) & 0xff) as usize,
        (state >> STATE_LEDS_SHIFT) as u16,
    )
}

/// The most finished frames a backend may hold for the frontend.
pub const MAX_LATENCY: usize = 10;

pub fn i16_to_f32(sample: i16) -> f32 {
    sample as f32 / 32768.0
}

/// Abstract interface over a libretro emulator core.
pub trait Backend {
    fn set_disk(&mut self, no: u32);
    /// Takes `&mut self` because the libretro implementation calls into the
    /// core, which may issue environment callbacks while it does.
    fn get_number_of_disks(&mut self) -> u32;
    /// Step the emulator by one presented frame
    fn run(&mut self) -> bool;

    fn reset(&mut self);
    fn press_key(&mut self, code: u32, down: bool, mods: u16);
    fn add_mouse_motion(&mut self, dx: f32, dy: f32);
    /// Set the absolute pointer position in normalized frame coordinates
    /// (`0.0..=1.0`, origin top-left). Cores driven by relative mouse motion
    /// (libretro) ignore this; Flash needs it so Ruffle's internal cursor tracks
    /// the visible OS cursor for hit-testing buttons.
    fn set_mouse_position(&mut self, _x: f32, _y: f32) {}
    /// Whether the user points at the frame, so the OS pointer stays visible.
    fn wants_pointer(&self) -> bool {
        false
    }
    fn set_mouse_buttons(&mut self, left: bool, right: bool, middle: bool);
    fn set_joypad(&mut self, port: u32, id: u32, down: bool);
    fn with_frame(&self, f: &mut dyn FnMut(usize, usize, &[u32]));
    fn frame(&self) -> VideoFrame {
        let mut frame = VideoFrame::default();
        self.with_frame(&mut |width, height, pixels| {
            frame = VideoFrame {
                width,
                height,
                pixels: Arc::new(pixels.to_vec()),
                gpu: None,
            };
        });
        frame
    }
    /// Interleaved stereo, nominally -1..1 but free to go past it.
    fn with_audio(&mut self, f: &mut dyn FnMut(&[f32]));
    fn get_frame_size(&self) -> (usize, usize);

    fn get_used_frame_size(&self) -> (usize, usize) {
        self.get_frame_size()
    }

    fn aspect_ratio(&self) -> f32;
    fn sample_rate(&self) -> f64;
    fn fps(&self) -> f64;
    // fn unload(&mut self);
    fn skip_frames(&mut self, frames: u32);
    /// Total number of emulated frames the core has stepped so far. Used by the
    /// `--speed-test` benchmark to measure throughput. Defaults to 0 for cores
    /// that don't track it.
    fn frames_stepped(&self) -> u64 {
        0
    }
    /// Finished frames waiting in the backend's update channel.
    fn queued_frames(&self) -> usize {
        0
    }
    /// Share (0..1) of the time the core's worker spent busy rather than
    /// waiting, measured over the last delivered frame.
    fn cpu_load(&self) -> f32 {
        0.0
    }
    /// Bitmask of what the backend is doing right now, for the frontend to
    /// reflect in the UI — see the `STATE_*` constants. Read every displayed
    /// frame, so it must be cheap (an atomic load for the threaded core, which
    /// is the only backend that has anything to report). Backends that don't
    /// track it report nothing.
    fn state(&self) -> u64 {
        0
    }

    fn is_idle(&self) -> bool {
        self.is_silent() && !self.screen_changed()
    }

    /// The content has ended for good, e.g. a captured demo that quit.
    fn has_exited(&self) -> bool {
        false
    }

    // Value between 0 -> 1 indicating "current" screen activity,
    // an aggregated value of screen diffs.
    fn screen_activity(&self) -> f32 {
        0.5
    }

    #[allow(dead_code)]
    fn audio_activity(&self) -> f32 {
        0.5
    }

    fn is_silent(&self) -> bool {
        false
    }

    /// Whether the picture is still moving. Backends that cannot tell say it
    /// is, so they are never called idle on the strength of the screen alone.
    fn screen_changed(&self) -> bool {
        self.screen_activity() > 0.01
    }

    /// Tell the backend how much the user is looking at it — see [`ViewFocus`].
    /// A backend that runs just as well unwatched ignores it; the music backend
    /// uses it to stop rendering audio nobody is listening to.
    fn focus(&mut self, _focus: ViewFocus) {}

    /// Schedule input to be played back into the core, as `(frame, event)`
    /// pairs. The frame is relative to now — `0` means the next stepped frame.
    /// Used to feed a core its "startup keys".
    fn send_events(&mut self, _events: &[(u32, InputEvent)]) {}

    fn get_info(&self) -> Option<String> {
        None
    }

    /// How many finished frames the backend may run ahead of the frontend, up
    /// to [`MAX_LATENCY`].
    fn set_latency(&mut self, _frames: usize) {}

    /// Have the backend push its audio into `out` from its own thread instead
    /// of through [`Backend::with_audio`]. Returns whether it will.
    fn set_audio_out(&mut self, _out: AudioOut) -> bool {
        false
    }

    /// Called every frontend tick, so the backend can tell the frontend has
    /// stopped running, from having paused it (`paused`) or from a stall.
    fn keep_alive(&self, _paused: bool) {}

    /// Whether every frame has to come with its pixels, for a frontend that
    /// works on them on the CPU.
    fn set_cpu_frames(&mut self, _cpu: bool) {}

    fn media_kind(&self) -> Option<MediaKind> {
        None
    }

    fn media(&mut self, _cmd: MediaCmd) {}

    /// Name of the subtitle track shown, or `"None"`; `None` without subtitles.
    fn subtitle_name(&self) -> Option<String> {
        None
    }

    /// How far into the file playback has come.
    fn position(&self) -> Option<std::time::Duration> {
        None
    }

    fn length(&self) -> Option<std::time::Duration> {
        None
    }
}

/// Reinterpret a slice of packed RGBA pixels as the raw bytes the GPU texture
/// upload (and PNG encoder) expect. Each `u32` holds one pixel with its bytes
/// already in `[r, g, b, a]` memory order (see the LUTs / `video_refresh`), so
/// this is a plain, always-sound width-narrowing view.
pub fn frame_bytes(pixels: &[u32]) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts(pixels.as_ptr() as *const u8, std::mem::size_of_val(pixels))
    }
}
