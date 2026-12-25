use super::*;

/// How far a finger has to travel, in logical pixels, before it is a pan or a
/// vertical drag. Past egui's `max_click_dist`, so a pan never clicks.
pub(super) const PAN_SLOP: f64 = 12.0;

/// How many times further a press may wander: a Quest controller's ray shakes.
#[cfg(target_os = "android")]
pub(super) fn slop() -> f32 {
    static SLOP: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *SLOP.get_or_init(|| {
        let maker = std::process::Command::new("getprop")
            .arg("ro.product.manufacturer")
            .output();
        let quest = maker.is_ok_and(|out| out.stdout.starts_with(b"Oculus"));
        if quest { 3.0 } else { 1.0 }
    })
}

#[cfg(not(target_os = "android"))]
pub(super) fn slop() -> f32 {
    1.0
}

/// How far a finger travels to arm the next demo, or quitting, in millimetres.
pub(super) const NEXT_DIST: f32 = 20.0;
/// The finger the mouse is on the emulator.
pub(super) const MOUSE_FINGER: u64 = u64::MAX;
/// How far a finger has to travel, in physical pixels, before it is a swipe,
/// and how long it may take to get there.
pub(super) const SWIPE_DIST: f64 = 80.0;
pub(super) const SWIPE_TIME: Duration = Duration::from_millis(500);

/// Whether `device` is a touchpad rather than the screen. winit reports its
/// touches in pad coordinates as if on the screen; the Titan's keyboard is one.
#[cfg(target_os = "android")]
pub(super) fn is_touchpad(device: DeviceId) -> bool {
    use jni::JavaVM;
    use jni::objects::JValue;

    const TOUCHSCREEN: i32 = 0x1002;
    const TOUCHPAD: i32 = 0x0010_0008;
    // winit keeps the Android id private; its Debug is `DeviceId(DeviceId(6))`.
    let Ok(id) = format!("{device:?}")
        .trim_start_matches("DeviceId(")
        .trim_end_matches(')')
        .parse::<i32>()
    else {
        return false;
    };
    let Some(app) = crate::web::app() else {
        return false;
    };
    let result = (|| -> jni::errors::Result<i32> {
        // SAFETY: the pointer stays valid for as long as the activity.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread()?;
        let call = env.call_static_method(
            "android/view/InputDevice",
            "getDevice",
            "(I)Landroid/view/InputDevice;",
            &[JValue::Int(id)],
        );
        if call.is_err() {
            let _ = env.exception_clear();
        }
        let input = call?.l()?;
        if input.is_null() {
            return Ok(0);
        }
        env.call_method(&input, "getSources", "()I", &[])?.i()
    })();
    let sources = result.unwrap_or(0);
    let touchpad = sources & TOUCHPAD == TOUCHPAD && sources & TOUCHSCREEN != TOUCHSCREEN;
    tracing::info!("Touch device {id}: sources {sources:#x}, touchpad {touchpad}");
    touchpad
}

#[cfg(not(target_os = "android"))]
pub(super) fn is_touchpad(_device: DeviceId) -> bool {
    false
}

/// Physical pixels per inch.
#[cfg(target_os = "android")]
pub(super) fn screen_dpi(scale: f32) -> f32 {
    use jni::JavaVM;
    static DPI: std::sync::OnceLock<f32> = std::sync::OnceLock::new();

    let nominal = 160.0 * scale;
    let Some(app) = crate::web::app() else {
        return nominal;
    };
    *DPI.get_or_init(|| {
        let result = (|| -> jni::errors::Result<f32> {
            // SAFETY: the pointer stays valid for as long as the activity.
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
            let mut env = vm.attach_current_thread()?;
            let class = "android/content/res/Resources";
            let sig = "()Landroid/content/res/Resources;";
            let res = env.call_static_method(class, "getSystem", sig, &[])?.l()?;
            let sig = "()Landroid/util/DisplayMetrics;";
            let metrics = env.call_method(&res, "getDisplayMetrics", sig, &[])?.l()?;
            env.get_field(&metrics, "xdpi", "F")?.f()
        })();
        tracing::info!("Screen dpi: {result:?}, nominal {nominal}");
        result.ok().filter(|dpi| *dpi >= 1.0).unwrap_or(nominal)
    })
}

#[cfg(not(target_os = "android"))]
pub(super) fn screen_dpi(scale: f32) -> f32 {
    160.0 * scale
}

/// What the finger that counts is doing.
#[derive(Clone, Copy)]
pub(super) enum Gesture {
    None,
    /// Down and still: a swipe, a tap or a long press to be.
    Swipe {
        id: u64,
        start: (f64, f64),
        began: Instant,
    },
    /// Holding `key` down: a key bar key, or a swipe's cursor key.
    Key {
        id: u64,
        key: libretro::retro_key,
        button: Option<Button>,
    },
    /// On a key bar button that acts when lifted over it.
    Button {
        id: u64,
        button: Button,
        over: bool,
    },
    /// Moving the mouse on an Amiga; a tap opens or closes the key bar.
    Pointer {
        id: u64,
        start: (f64, f64),
        began: Instant,
    },
    /// On the open picker.
    Nav {
        id: u64,
        start: (f64, f64),
    },
    /// Going up or down the emulator, see [`App::vertical_swipe`].
    Vertical {
        id: u64,
        start: (f64, f64),
    },
    /// Scrolling between folders, or the picker and the emulator.
    Pan {
        id: u64,
        last_x: f64,
        /// Where egui is told the finger stays, so its list does not scroll.
        y: f64,
    },
}

impl Gesture {
    pub(super) fn id(self) -> Option<u64> {
        match self {
            Gesture::None => None,
            Gesture::Swipe { id, .. }
            | Gesture::Key { id, .. }
            | Gesture::Button { id, .. }
            | Gesture::Pointer { id, .. }
            | Gesture::Nav { id, .. }
            | Gesture::Vertical { id, .. }
            | Gesture::Pan { id, .. } => Some(id),
        }
    }

    /// The key bar button shown held.
    pub(super) fn held(self) -> Option<Button> {
        match self {
            Gesture::Key { button, .. } => button,
            Gesture::Button { button, over, .. } => over.then_some(button),
            _ => None,
        }
    }

    pub(super) fn warp(self) -> bool {
        matches!(
            self,
            Gesture::Button {
                button: Button::Warp,
                ..
            }
        )
    }
}

/// The cursor key a movement of `(dx, dy)` means, once it is long enough.
pub(super) fn swipe_key(dx: f64, dy: f64) -> Option<libretro::retro_key> {
    use libretro::*;
    if dx.hypot(dy) < SWIPE_DIST {
        return None;
    }
    Some(if dx.abs() > dy.abs() {
        if dx > 0.0 { RETROK_RIGHT } else { RETROK_LEFT }
    } else if dy > 0.0 {
        RETROK_DOWN
    } else {
        RETROK_UP
    })
}

impl App {
    /// With `touch_input` a swipe is a cursor key, otherwise a sideways one
    /// scrolls to the picker. A tap or a long press opens or closes the key
    /// bar; keys are held for as long as the finger is on them. A second
    /// finger cancels a swipe and blocks another until the screen is clear:
    /// the touchpad sits on the keyboard, so typing drags fingers across it.
    pub(super) fn touch(&mut self, t: Touch) {
        let pos = (t.location.x, t.location.y);
        let mine = self.gesture.id() == Some(t.id);
        match self.touches.iter_mut().find(|(id, _)| *id == t.id) {
            Some(touch) => {
                let (dx, dy) = (pos.0 - touch.1.0, pos.1 - touch.1.1);
                touch.1 = pos;
                if mine
                    && self.fingers() == 1
                    && let Gesture::Pointer { .. } = self.gesture
                {
                    self.move_mouse(dx, dy);
                }
            }
            None if t.phase == TouchPhase::Started => {
                self.touches.push((t.id, pos));
            }
            None => {}
        }
        if let Some(start) = self.pinch {
            let gap = self.finger_gap();
            if gap > start * PINCH || gap * PINCH < start {
                self.pinch = None;
                if let Some(gfx) = self.gfx.as_mut() {
                    gfx.zoomed = if gfx.picture {
                        !gfx.zoomed
                    } else {
                        gap > start
                    };
                }
            }
        }
        match t.phase {
            TouchPhase::Started if matches!(self.gesture, Gesture::Pan { .. }) => {}
            TouchPhase::Started => {
                let id = t.id;
                if let Some(button) = self.ui.key_at(pos.0, pos.1)
                    && matches!(button, Button::MouseLeft | Button::MouseRight)
                {
                    self.mouse = Some((id, button));
                    self.update_mouse_buttons();
                } else if let Some(button) = self.ui.key_at(pos.0, pos.1) {
                    let gesture = match button.key() {
                        Some(key) => {
                            self.press(key, true, self.mods());
                            Gesture::Key {
                                id,
                                key,
                                button: Some(button),
                            }
                        }
                        None => Gesture::Button {
                            id,
                            button,
                            over: true,
                        },
                    };
                    self.set_gesture(gesture);
                } else if self.ui.amiga && self.ui.touch_input {
                    match self.gesture {
                        Gesture::None if self.fingers() == 1 => {
                            self.gesture = Gesture::Pointer {
                                id,
                                start: pos,
                                began: Instant::now(),
                            };
                        }
                        _ => {
                            // A pinch ends the pointer drag until all fingers lift.
                            if let Gesture::Pointer { .. } = self.gesture {
                                self.gesture = Gesture::None;
                            }
                            self.pinch = (self.fingers() == 2).then(|| self.finger_gap());
                        }
                    }
                } else if self.fingers() == 1 {
                    let began = Instant::now();
                    self.set_gesture(Gesture::Swipe {
                        id,
                        start: pos,
                        began,
                    });
                } else {
                    if let Gesture::Swipe { .. } | Gesture::Vertical { .. } = self.gesture {
                        self.gesture = Gesture::None;
                    }
                    self.pinch = (self.fingers() == 2).then(|| self.finger_gap());
                }
            }
            TouchPhase::Moved if mine => match self.gesture {
                Gesture::Button { id, button, .. } => {
                    let over = self.ui.key_at(pos.0, pos.1) == Some(button);
                    self.gesture = Gesture::Button { id, button, over };
                }
                Gesture::Pan { id, last_x, y } => self.pan(id, pos.0, last_x, y),
                Gesture::Swipe { id, start, .. } if !self.ui.touch_input => {
                    self.try_pan(id, start, pos);
                    if matches!(self.gesture, Gesture::None)
                        && (pos.1 - start.1).abs() >= (pos.0 - start.0).abs()
                    {
                        self.gesture = Gesture::Vertical { id, start };
                    }
                }
                Gesture::Swipe { id, start, began } if began.elapsed() <= SWIPE_TIME => {
                    if let Some(key) = swipe_key(pos.0 - start.0, pos.1 - start.1) {
                        self.press(key, true, self.mods());
                        self.gesture = Gesture::Key {
                            id,
                            key,
                            button: None,
                        };
                    }
                }
                _ => {}
            },
            TouchPhase::Moved => {}
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.touches.retain(|&(id, _)| id != t.id);
                self.pinch = None;
                if self.mouse.is_some_and(|(id, _)| id == t.id) {
                    self.release_mouse();
                }
                if !mine {
                    return;
                }
                let gesture = self.gesture;
                let next = self.ui.next_armed();
                self.set_gesture(Gesture::None);
                if t.phase == TouchPhase::Cancelled {
                    return;
                }
                match gesture {
                    Gesture::Button {
                        button, over: true, ..
                    } => {
                        self.bar_button(button);
                        if button.closes_bar() && !self.ui.touch_input {
                            self.ui.keys_open = false;
                        }
                    }
                    Gesture::Pan { .. } if next => self.skip(1),
                    Gesture::Swipe { .. } => self.tap(),
                    Gesture::Vertical { start, .. } => self.vertical_swipe(start, pos),
                    Gesture::Pointer { start, began, .. }
                        if began.elapsed() <= SWIPE_TIME
                            && (pos.0 - start.0).hypot(pos.1 - start.1) < SWIPE_DIST =>
                    {
                        self.tap()
                    }
                    _ => {}
                }
            }
        }
    }

    /// Distance between the first two fingers down.
    pub(super) fn finger_gap(&self) -> f64 {
        let mouse = self.mouse.map(|(id, _)| id);
        let mut it = self.touches.iter().filter(|(id, _)| Some(*id) != mouse);
        match (it.next(), it.next()) {
            (Some((_, a)), Some((_, b))) => (a.0 - b.0).hypot(a.1 - b.1),
            _ => 0.0,
        }
    }

    /// Replace the gesture, letting go of the key the old one held.
    pub(super) fn set_gesture(&mut self, gesture: Gesture) {
        match std::mem::replace(&mut self.gesture, gesture) {
            Gesture::Key { key, .. } => self.press(key, false, self.mods()),
            Gesture::Pan { .. } => {
                self.ui.pan_end();
                self.redraw();
            }
            _ => {}
        }
    }

    pub(super) fn release_mouse(&mut self) {
        if self.mouse.take().is_some() {
            self.update_mouse_buttons();
        }
    }

    /// Fingers down, not counting one holding a mouse button.
    pub(super) fn fingers(&self) -> usize {
        let mouse = self.mouse.map(|(id, _)| id);
        self.touches
            .iter()
            .filter(|(id, _)| Some(*id) != mouse)
            .count()
    }

    pub(super) fn update_mouse_buttons(&mut self) {
        let held = self.mouse.map(|(_, b)| b);
        let left = self.click.is_some() || held == Some(Button::MouseLeft) || self.clicks[0];
        let right = held == Some(Button::MouseRight) || self.clicks[1];
        if let Some(core) = self.core.as_mut() {
            Backend::set_mouse_buttons(core, left, right, false);
        }
    }

    pub(super) fn move_mouse(&mut self, dx: f64, dy: f64) {
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let x = self.mouse_rest.0 + dx * MOUSE_SPEED;
        let y = self.mouse_rest.1 + dy * MOUSE_SPEED;
        self.mouse_rest = (x.fract(), y.fract());
        Backend::add_mouse_motion(core, x.trunc() as f32, y.trunc() as f32);
    }

    pub(super) fn bar_locked(&self) -> bool {
        self.ui.touch_input && self.ui.keys_open
    }

    /// With the key bar locked open, a tap clicks or presses a key instead.
    pub(super) fn tap(&mut self) {
        if !self.bar_locked() {
            self.toggle_keys();
        } else if self.ui.amiga {
            self.click = Some(self.core_frames + MIN_KEY_FRAMES);
            self.update_mouse_buttons();
        } else {
            let key = match self.platform {
                Platform::C64 | Platform::Spectrum => libretro::RETROK_SPACE,
                _ => libretro::RETROK_RETURN,
            };
            self.press(key, true, self.mods());
            self.press(key, false, self.mods());
        }
    }

    /// Let go of the button a tap pressed.
    pub(super) fn end_click(&mut self) {
        if self.click.is_some_and(|until| self.core_frames >= until) {
            self.click = None;
            self.update_mouse_buttons();
        }
    }

    pub(super) fn toggle_keys(&mut self) {
        self.ui.keys_open = !self.ui.keys_open && !self.ui.one_page;
        self.ui.soft_keyboard = false;
    }

    /// A swipe up shows the soft keyboard, one down hides it.
    pub(super) fn vertical_swipe(&mut self, start: (f64, f64), pos: (f64, f64)) {
        let dy = pos.1 - start.1;
        if dy.abs() < SWIPE_DIST || dy.abs() < (pos.0 - start.0).abs() {
            return;
        }
        self.ui.soft_keyboard = dy < 0.0;
        // Asked for again, as the system may have hidden it meanwhile.
        if MOBILE
            && self.ui.soft_keyboard
            && let Some(window) = self.window.as_ref()
        {
            window.window.set_ime_allowed(true);
        }
        self.redraw();
    }

    /// A finger held still past `SWIPE_TIME` is a long press.
    pub(super) fn check_long_press(&mut self) {
        if let Gesture::Swipe { began, .. } = self.gesture
            && began.elapsed() >= SWIPE_TIME
        {
            self.gesture = Gesture::None;
            if !self.bar_locked() {
                self.toggle_keys();
            }
        }
    }

    pub(super) fn show_disk(&mut self) {
        let text = format!("\u{f09ef} #{}", self.disk + 1);
        self.ui.status_for(&text, Duration::from_millis(1500));
    }

    pub(super) fn bar_button(&mut self, button: Button) {
        match button {
            Button::InputLock => self.ui.touch_input = !self.ui.touch_input,
            Button::Disk => {
                if let Some(core) = self.core.as_mut() {
                    let disks = core.get_number_of_disks();
                    if disks > 1 {
                        self.disk = (self.disk + 1) % disks;
                        core.set_disk(self.disk);
                    }
                    if disks > 0 {
                        self.show_disk();
                    }
                }
            }
            Button::Reset => {
                if let Some(core) = self.core.as_mut() {
                    core.reset();
                }
            }
            Button::Pause => self.toggle_pause(),
            Button::Stop => self.stop(),
            Button::Next => self.skip(1),
            Button::Prev => self.skip(-1),
            Button::Back if self.ui.one_page => self.ui.back(),
            Button::Back => self.ui.open(),
            Button::Csdb => self.open_web(),
            Button::Favorite => self.ui.toggle_favorite(),
            _ => {}
        }
    }

    /// A sideways drag over the picker scrolls to a folder or the emulator.
    pub(super) fn nav_touch(&mut self, t: &Touch) {
        let pos = (t.location.x, t.location.y);
        match t.phase {
            TouchPhase::Started => {
                if matches!(self.gesture, Gesture::Pan { .. }) {
                    return;
                }
                // Whatever the fingers did before the picker opened is over.
                self.cancel_touch();
                self.gesture = Gesture::Nav {
                    id: t.id,
                    start: pos,
                };
            }
            _ if self.gesture.id() != Some(t.id) => {}
            TouchPhase::Moved => match self.gesture {
                Gesture::Nav { id, start } => self.try_pan(id, start, pos),
                Gesture::Pan { id, last_x, y } => self.pan(id, pos.0, last_x, y),
                _ => {}
            },
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let panned = matches!(self.gesture, Gesture::Pan { .. });
                self.quit = panned && t.phase == TouchPhase::Ended && self.ui.quit_armed();
                self.set_gesture(Gesture::None);
            }
        }
    }

    pub(super) fn can_pan(&self) -> bool {
        self.ui.has_list() && !self.ui.has_message() && !self.ui.has_menu()
    }

    /// Turn a finger that has moved far enough into a pan, or out of the way
    /// if it went up or down.
    pub(super) fn try_pan(&mut self, id: u64, start: (f64, f64), pos: (f64, f64)) {
        let scale = self.gfx.as_ref().map_or(1.0, |g| g.scale);
        let (dx, dy) = (pos.0 - start.0, pos.1 - start.1);
        if dx.hypot(dy) < PAN_SLOP * slop() as f64 * scale {
            return;
        }
        let running = self.has_page();
        // The emulator's own screen does not scroll the UI.
        let apart = self.ui.one_page && matches!(self.gesture, Gesture::Swipe { .. });
        if apart || dx.abs() <= dy.abs() || !self.can_pan() || !self.ui.pan_start(dx, running) {
            self.set_gesture(Gesture::None);
            return;
        }
        self.gesture = Gesture::Pan {
            id,
            last_x: pos.0,
            y: pos.1,
        };
        self.redraw();
    }

    pub(super) fn pan(&mut self, id: u64, x: f64, last_x: f64, y: f64) {
        let width = self.gfx.as_ref().map_or(WINDOW_SIZE.0, |g| g.size.0);
        self.ui.pan(x - last_x, width as f64);
        self.gesture = Gesture::Pan { id, last_x: x, y };
        self.redraw();
    }

    /// The left mouse button is a finger on the emulator. Whether `event` was
    /// that finger's.
    pub(super) fn mouse_event(&mut self, event: &WindowEvent) -> bool {
        let (device_id, phase) = match event {
            WindowEvent::CursorMoved {
                device_id,
                position,
            } => {
                self.cursor = (position.x, position.y);
                (*device_id, TouchPhase::Moved)
            }
            WindowEvent::MouseInput {
                device_id,
                state,
                button: MouseButton::Left,
            } => match state {
                ElementState::Pressed => {
                    self.mouse_touch = !self.ui.takes_input();
                    (*device_id, TouchPhase::Started)
                }
                ElementState::Released => (*device_id, TouchPhase::Ended),
            },
            _ => return false,
        };
        if !self.mouse_touch {
            return false;
        }
        self.mouse_touch = phase != TouchPhase::Ended;
        self.touch(Touch {
            device_id,
            phase,
            location: self.cursor.into(),
            force: None,
            id: MOUSE_FINGER,
        });
        // A move still goes on to egui, which has to know where the mouse is.
        phase != TouchPhase::Moved
    }

    pub(super) fn cancel_touch(&mut self) {
        self.touches.clear();
        self.pinch = None;
        self.set_gesture(Gesture::None);
        self.release_mouse();
    }
}
