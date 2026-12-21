use std::sync::{Arc, Mutex, MutexGuard};

use crate::backend::{Backend, InputEvent, MediaCmd, MediaKind, VideoFrame, ViewFocus};

/// What a [`FakeBackend`] was told, and what it answers with.
pub struct FakeState {
    pub runs: u32,
    pub resets: u32,
    pub disk: u32,
    pub disks: u32,
    pub skipped: u32,
    pub keys: Vec<(u32, bool, u16)>,
    pub events: Vec<(u32, InputEvent)>,
    pub joypad: Vec<(u32, u32, bool)>,
    pub motion: Vec<(f32, f32)>,
    pub pointer: Vec<(f32, f32)>,
    pub buttons: Vec<(bool, bool, bool)>,
    pub focus: Vec<ViewFocus>,
    pub latency: Option<usize>,
    pub media: Vec<MediaCmd>,

    pub frame: VideoFrame,
    pub used: Option<(usize, usize)>,
    pub audio: Vec<f32>,
    pub fps: f64,
    pub aspect: f32,
    pub idle: bool,
    pub activity: f32,
    pub state: u64,
    pub info: Option<String>,
    pub media_kind: Option<MediaKind>,
    /// Runs that deliver no frame, as a threaded core that is behind.
    pub starve: u32,
}

impl Default for FakeState {
    fn default() -> Self {
        Self {
            runs: 0,
            resets: 0,
            disk: 0,
            disks: 1,
            skipped: 0,
            keys: Vec::new(),
            events: Vec::new(),
            joypad: Vec::new(),
            motion: Vec::new(),
            pointer: Vec::new(),
            buttons: Vec::new(),
            focus: Vec::new(),
            latency: None,
            media: Vec::new(),
            frame: VideoFrame::default(),
            used: None,
            audio: Vec::new(),
            fps: 50.0,
            aspect: 4.0 / 3.0,
            idle: false,
            activity: 0.5,
            state: 0,
            info: None,
            media_kind: None,
            starve: 0,
        }
    }
}

/// A core that emulates nothing: it records what the frontend asks of it and
/// answers from [`FakeState`], which the test keeps a handle on.
#[derive(Clone, Default)]
pub struct FakeBackend(Arc<Mutex<FakeState>>);

impl FakeBackend {
    pub fn lock(&self) -> MutexGuard<'_, FakeState> {
        self.0.lock().unwrap()
    }

    pub fn boxed(&self) -> Option<Box<dyn Backend + Send + Sync>> {
        Some(Box::new(self.clone()))
    }
}

/// A `width`x`height` frame with every pixel set to `pixel`.
pub fn solid_frame(width: usize, height: usize, pixel: u32) -> VideoFrame {
    VideoFrame {
        width,
        height,
        pixels: Arc::new(vec![pixel; width * height]),
        gpu: None,
    }
}

impl Backend for FakeBackend {
    fn set_disk(&mut self, no: u32) {
        self.lock().disk = no;
    }

    fn get_number_of_disks(&mut self) -> u32 {
        self.lock().disks
    }

    fn run(&mut self) -> bool {
        let mut state = self.lock();
        state.runs += 1;
        if state.starve > 0 {
            state.starve -= 1;
            return false;
        }
        true
    }

    fn reset(&mut self) {
        self.lock().resets += 1;
    }

    fn set_latency(&mut self, frames: usize) {
        self.lock().latency = Some(frames);
    }

    fn press_key(&mut self, code: u32, down: bool, mods: u16) {
        self.lock().keys.push((code, down, mods));
    }

    fn send_events(&mut self, events: &[(u32, InputEvent)]) {
        self.lock().events.extend_from_slice(events);
    }

    fn add_mouse_motion(&mut self, dx: f32, dy: f32) {
        self.lock().motion.push((dx, dy));
    }

    fn set_mouse_position(&mut self, x: f32, y: f32) {
        self.lock().pointer.push((x, y));
    }

    fn set_mouse_buttons(&mut self, left: bool, right: bool, middle: bool) {
        self.lock().buttons.push((left, right, middle));
    }

    fn set_joypad(&mut self, port: u32, id: u32, down: bool) {
        self.lock().joypad.push((port, id, down));
    }

    fn with_frame(&self, f: &mut dyn FnMut(usize, usize, &[u32])) {
        let frame = self.frame();
        f(frame.width, frame.height, &frame.pixels);
    }

    fn frame(&self) -> VideoFrame {
        self.lock().frame.clone()
    }

    fn with_audio(&mut self, f: &mut dyn FnMut(&[f32])) {
        f(&self.lock().audio);
    }

    fn get_frame_size(&self) -> (usize, usize) {
        let state = self.lock();
        (state.frame.width, state.frame.height)
    }

    fn get_used_frame_size(&self) -> (usize, usize) {
        let used = self.lock().used;
        used.unwrap_or_else(|| self.get_frame_size())
    }

    fn aspect_ratio(&self) -> f32 {
        self.lock().aspect
    }

    fn sample_rate(&self) -> f64 {
        44100.0
    }

    fn fps(&self) -> f64 {
        self.lock().fps
    }

    fn skip_frames(&mut self, frames: u32) {
        self.lock().skipped += frames;
    }

    fn state(&self) -> u64 {
        self.lock().state
    }

    fn is_idle(&self) -> bool {
        self.lock().idle
    }

    fn screen_activity(&self) -> f32 {
        self.lock().activity
    }

    fn focus(&mut self, focus: ViewFocus) {
        self.lock().focus.push(focus);
    }

    fn get_info(&self) -> Option<String> {
        self.lock().info.clone()
    }

    fn media_kind(&self) -> Option<MediaKind> {
        self.lock().media_kind
    }

    fn media(&mut self, cmd: MediaCmd) {
        self.lock().media.push(cmd);
    }
}
