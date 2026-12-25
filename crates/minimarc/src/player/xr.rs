//! The app in VR: a monitor, in the real room or a drawn one, with a hole for
//! the screen, over a layer with the emulator's picture, which the compositor
//! samples at the display's rate. The UI is the same on a phone. See
//! `docs/QUEST.md`.

use glam::{Quat, Vec2, Vec3};

use super::pace::Pace;
use super::panel::{Grab, Panel, Pose, in_front, inside};
use super::*;
use crate::settings::{Keyboard, Monitor};
use crt::Crt;
#[cfg(not(target_os = "android"))]
use desktop::{Device, Target};
#[cfg(target_os = "android")]
use device::{Device, Target};
use input::Input;
use render::Renderer;

mod crt;
#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
mod device;
#[cfg(target_os = "android")]
mod headset;
mod hands;
mod input;
#[cfg(target_os = "android")]
mod keyboard;
mod render;
mod sound;

#[cfg(not(target_os = "android"))]
pub use desktop::run;
#[cfg(target_os = "android")]
pub(super) use headset::run;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The picture goes on behind the monitor's frame, or the room shows between.
const OVERSCAN: f32 = 1.02;

const UI_PIXELS: (u32, u32) = (576, 1248);
/// For the distances a finger travels.
const UI_SCALE: f64 = 1.8;
/// For the size of the text.
const UI_POINT: f32 = 1.2;
/// What the monitor's screen counts as for a finger on it.
const TOUCH_PIXELS: (f32, f32) = (1280.0, 960.0);
/// Where the phone starts: beside the monitor, and nearer.
const PHONE_CENTER: Vec3 = Vec3::new(0.21, -0.14, -0.34);

/// What an emulator's mouse counts when the one on the table moves a metre.
const MOUSE_COUNTS: f32 = 3000.0;

/// How long the beam is when it points at nothing.
const BEAM_LENGTH: f32 = 1.0;

/// What the stick does to what is held in a second: radians, and how many
/// times further away as a power of e.
const TURN_SPEED: f32 = 1.5;
const PUSH_SPEED: f32 = 1.2;
const DEAD_ZONE: f32 = 0.2;

/// How far a finger goes before it drags, in the UI's pixels: a pull of the
/// trigger moves the ray.
const SLOP: f64 = 40.0;

/// How far a fingertip has to come off what it touches to let go.
const LIFT: f32 = 0.005;

/// How far a fingertip goes along the phone before it drags, and as far as it is in, up to
/// `SLANT`: nothing stops it at the glass, and it does not go in straight.
const TIP_SLOP: f32 = 0.008;
const SLANT: f32 = 0.015;
/// How far a tap has to come back out before it is over.
const RETREAT: f32 = 0.008;

/// How far beside a thing the grip still takes it.
const GRIP_MARGIN: f32 = 0.03;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    /// On the monitor.
    Emulator,
    /// On the phone.
    Ui,
}

/// What the grip can take.
#[derive(Clone, Copy, PartialEq)]
enum Thing {
    Monitor,
    Keyboard,
    Phone,
    Mouse,
    /// One of those in the drawn room.
    Book(usize),
}

impl Thing {
    const ALL: [Self; 4 + scene::BOOK_COUNT] = [
        Self::Phone,
        Self::Mouse,
        Self::Book(0),
        Self::Book(1),
        Self::Book(2),
        Self::Book(3),
        Self::Keyboard,
        Self::Monitor,
    ];
}

/// What a controller or a tracked hand does now. A hand only has its `tip`.
#[derive(Clone, Copy, Default)]
struct Hand {
    aim: Option<Pose>,
    select: bool,
    grip: bool,
    /// Whether `grip` is known.
    tracked: bool,
    /// A or X, and B or Y: the mouse's buttons, for the hand that has it.
    clicks: [bool; 2],
    stick: Vec2,
    /// Of the index finger.
    tip: Option<Vec3>,
}

/// What the user does in a frame.
#[derive(Default)]
struct Actions {
    hands: [Hand; 2],
    head: Option<Pose>,
    back: bool,
    /// Put the monitor in front of the eyes again, and the rest around it,
    /// all in their real size.
    summon: bool,
    /// How long the frame is.
    seconds: f32,
}

/// What a hand did last time.
#[derive(Default)]
struct Held {
    /// The trigger was down.
    down: bool,
    gripping: bool,
    /// The grip was seen open. A controller that is picked up by its grip
    /// has to let go before that counts as `gripping`.
    open: bool,
}

/// A fingertip on the phone.
struct Finger {
    /// Which of `Actions::hands`.
    hand: usize,
    /// In the UI's pixels.
    pos: (f64, f64),
    /// Where it went through the glass, as `Panel::find` has it.
    start: Vec2,
    /// How far in it has been.
    deepest: f32,
    /// Once it drags, how far it had come by then: the drag starts at `start`.
    offset: Option<Vec2>,
}

#[derive(Default)]
struct Controls {
    hands: [Held; 2],
    /// Which of `hands` points: the one whose trigger or grip was last
    /// pulled.
    active: usize,
    /// The panel the trigger was pulled on, until it is let go.
    held: Option<Screen>,
    /// The keyboard's key that each hand has down.
    keys: [Option<usize>; 2],
    /// What is in the active hand.
    grab: Option<(Thing, Grab)>,
    /// The active hand slides the mouse with the trigger.
    slide: Option<Grab>,
    /// Where that finger is, in the UI's pixels.
    pos: (f64, f64),
    /// It has moved from where it came down.
    dragging: bool,
    finger: Option<Finger>,
    /// Where the fingertips were last time.
    tips: [Option<Vec3>; 2],
    /// Where a dot shows them.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    dots: [Option<Vec3>; 2],
}

impl Controls {
    /// The active hand slides the mouse, or carries it.
    fn has_mouse(&self) -> bool {
        self.slide.is_some() || matches!(self.grab, Some((Thing::Mouse, _)))
    }
}

/// Where the active hand points.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Pointer {
    from: Vec3,
    to: Vec3,
    /// Where a dot shows it, and what it lies on.
    on: Option<(Vec3, Quat)>,
}

struct Room {
    /// The real room shows around the monitor.
    mixed: bool,
    /// The desk lamp of the drawn room is on.
    lamp: bool,
    /// Where the scene is, once the head has been found. In the real room it
    /// goes with the monitor.
    place: Option<Pose>,
    /// And the phone, once anything has been moved.
    phone: Option<Pose>,
    mouse: Option<Pose>,
    /// Those that have been moved.
    books: [Option<Pose>; scene::BOOK_COUNT],
    /// Where the scene would be for the keyboard to start where it is.
    keyboard: Option<Pose>,
    /// The same for the monitor, in the drawn room.
    monitor: Option<Pose>,
    /// Where the monitor was left, if it stays there.
    place_file: Option<PathBuf>,
    /// The setting as last drawn.
    brightness: i32,
    monitor_model: Monitor,
    keyboard_model: Keyboard,
    /// The part of the screen with the picture on it.
    emulator: Panel,
    ui: Panel,
    emulator_target: Target,
    ui_target: Target,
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

/// What a file has for where something was left.
fn written_place(pose: Option<Pose>) -> String {
    serde_json::json!({ "pose": pose.map(Pose::to_saved) }).to_string()
}

fn read_place(file: &[u8], head: Vec3) -> Option<Pose> {
    let saved: serde_json::Value = serde_json::from_slice(file).ok()?;
    // Bare lists are older, with a size for when everything was larger.
    let old = saved.is_array();
    let pose = if old { &saved } else { &saved["pose"] };
    let pose: Vec<f32> = serde_json::from_value(pose.clone()).ok()?;
    let pose = Pose::from_saved(&pose, head)?;
    let scale = if old { 1.0 } else { pose.scale };
    Some(Pose { scale, ..pose })
}

impl Room {
    fn new(xr: &Device) -> Result<Self> {
        let emulator_target = Target::with_levels(xr, crt::PIXELS, crt::LEVELS)?;
        if let Err(e) = emulator_target.set_trilinear(xr) {
            tracing::warn!("{e}");
        }
        let mixed = Self::wants_mixed(xr);
        let crate::settings::Settings {
            monitor, keyboard, ..
        } = crate::settings::get();
        Ok(Self {
            mixed,
            lamp: true,
            place: None,
            phone: None,
            mouse: None,
            books: [None; scene::BOOK_COUNT],
            keyboard: None,
            monitor: None,
            place_file: None,
            brightness: crate::settings::get().room_brightness,
            monitor_model: monitor,
            keyboard_model: keyboard,
            emulator: Panel {
                center: scene::SCREEN_CENTER,
                rotation: Quat::IDENTITY,
                size: scene::SCREEN_SIZE,
            },
            ui: Panel {
                center: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                size: scene::PHONE_SCREEN,
            },
            emulator_target,
            ui_target: Target::new(xr, UI_PIXELS)?,
            ui_drawn: false,
            picture: false,
            level: 0,
            drawn_level: 0,
            picture_size: crt::PIXELS,
            renderer: Renderer::new(xr, mixed, monitor, keyboard)?,
        })
    }

    fn wants_mixed(xr: &Device) -> bool {
        xr.has_passthrough() && crate::settings::get().mixed_reality
    }

    /// Follow the settings. Whether they had changed.
    fn update_scene(&mut self, xr: &Device) -> Result<bool> {
        let mixed = Self::wants_mixed(xr);
        let crate::settings::Settings {
            monitor, keyboard, ..
        } = crate::settings::get();
        if mixed == self.mixed && monitor == self.monitor_model && keyboard == self.keyboard_model {
            return Ok(false);
        }
        self.monitor_model = monitor;
        self.keyboard_model = keyboard;
        self.renderer.set_scene(xr, mixed, monitor, keyboard)?;
        self.mixed = mixed;
        Ok(true)
    }

    /// The file beside `place_file` for something else.
    fn file(&self, name: &str) -> Option<PathBuf> {
        Some(self.place_file.as_ref()?.with_file_name(name))
    }

    /// Put the monitor where it was left, else in front of the head, and the
    /// rest where that was.
    fn first_place(&mut self, head: Pose) {
        let saved = |file: Option<PathBuf>| read_place(&std::fs::read(file?).ok()?, head.position);
        self.place = saved(self.place_file.clone()).or(Some(head.upright()));
        self.phone = saved(self.file("phone.json"));
        self.mouse = saved(self.file("mouse.json"));
        self.books = std::array::from_fn(|i| saved(self.file(&format!("book{i}.json"))));
        self.keyboard = saved(self.file("keyboard.json"));
    }

    fn save_places(&self) {
        let files = [
            (self.place_file.clone(), self.place),
            (self.file("phone.json"), self.phone),
            (self.file("mouse.json"), self.mouse),
            (self.file("keyboard.json"), self.keyboard),
        ];
        let books = self.books.iter().enumerate();
        let books = books.map(|(i, book)| (self.file(&format!("book{i}.json")), *book));
        for (file, pose) in files.into_iter().chain(books) {
            let Some(file) = file else { continue };
            let saved = written_place(pose);
            if let Err(e) = std::fs::write(&file, saved) {
                tracing::warn!("{}: {e}", file.display());
            }
        }
    }

    /// Where the phone is, with the scene at `place`.
    fn phone(&self, place: &Pose) -> Pose {
        self.phone.unwrap_or_else(|| {
            let start = place.panel(&Panel::facing_eyes(PHONE_CENTER, Vec2::ONE));
            Pose {
                position: start.center,
                rotation: start.rotation,
                scale: place.scale,
            }
        })
    }

    /// Where the mouse is, with the scene at `place`.
    fn mouse(&self, place: &Pose) -> Pose {
        self.mouse.unwrap_or_else(|| Pose {
            position: place.at(scene::MOUSE_AT),
            ..*place
        })
    }

    /// Where a book is, with the scene at `place`.
    fn book(&self, place: &Pose, book: usize) -> Pose {
        let start = scene::book_start(book);
        self.books[book].unwrap_or(Pose {
            position: place.at(start.position),
            rotation: place.rotation * start.rotation,
            scale: place.scale,
        })
    }

    fn books(&self, place: &Pose) -> [Pose; scene::BOOK_COUNT] {
        std::array::from_fn(|i| self.book(place, i))
    }

    /// Everything goes back to where it starts.
    fn forget_places(&mut self) {
        self.phone = None;
        self.mouse = None;
        self.books = [None; scene::BOOK_COUNT];
        self.keyboard = None;
        self.monitor = None;
    }

    /// `Room::keyboard`, with the scene at `place`.
    fn keyboard(&self, place: &Pose) -> Pose {
        self.keyboard.unwrap_or(*place)
    }

    /// `Room::monitor`, with the scene at `place`.
    fn monitor(&self, place: &Pose) -> Pose {
        self.monitor.unwrap_or(*place)
    }

    /// What the renderer needs besides `place`.
    fn loose(&self, place: &Pose) -> [Pose; 4] {
        [
            self.phone(place),
            self.mouse(place),
            self.keyboard(place),
            self.monitor(place),
        ]
    }

    /// Where `held` gets with its `foot`, when that is near something to stand on.
    fn put_down(&self, place: &Pose, held: Pose, foot: Vec3) -> Pose {
        let foot = held.at(foot);
        let at = scene::put_down(place.find(foot), self.mixed);
        let position = held.position + place.at(at) - foot;
        Pose { position, ..held }
    }

    fn pose(&self, place: &Pose, thing: Thing) -> Pose {
        match thing {
            Thing::Monitor => self.monitor(place),
            Thing::Phone => self.phone(place),
            Thing::Mouse => self.mouse(place),
            Thing::Book(book) => self.book(place, book),
            Thing::Keyboard => self.keyboard(place),
        }
    }

    fn panel(&self, place: &Pose, screen: Screen) -> Panel {
        match screen {
            Screen::Emulator => self.monitor(place).panel(&self.emulator),
            Screen::Ui => self.phone(place).panel(&self.ui),
        }
    }

    /// How far along a ray a thing is, with `margin` around it.
    fn hit(&self, place: &Pose, thing: Thing, margin: f32, from: Vec3, dir: Vec3) -> Option<f32> {
        let pose = self.pose(place, thing);
        let (from, dir) = (pose.find(from), pose.rotation.inverse() * dir);
        let distance = match thing {
            Thing::Monitor => scene::hit_monitor(self.monitor_model, margin, from, dir),
            Thing::Keyboard => scene::hit_keyboard(self.keyboard_model, margin, from, dir),
            Thing::Phone => scene::hit_phone(margin, from, dir),
            Thing::Mouse => scene::hit_mouse(margin, from, dir),
            Thing::Book(_) if self.mixed => None,
            Thing::Book(book) => scene::hit_book(book, margin, from, dir),
        };
        Some(distance? * pose.scale)
    }

    /// The keyboard's key that a ray gets to, and how far that is.
    fn hit_key(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        let others = Thing::ALL.into_iter().filter(|thing| *thing != Thing::Keyboard);
        let others: Vec<_> = others
            .map(|thing| self.hit(place, thing, 0.0, from, dir))
            .collect();
        let keyboard = self.keyboard(place);
        let (from, dir) = (keyboard.find(from), keyboard.rotation.inverse() * dir);
        let (key, distance) = self.renderer.hit_key(from, dir)?;
        let distance = distance * keyboard.scale;
        let hidden = others.into_iter().flatten().any(|d| d < distance);
        (!hidden).then_some((key, distance))
    }

    /// How far along a ray the desk lamp is, if nothing is before it.
    fn hit_lamp(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<f32> {
        if self.mixed {
            return None;
        }
        let (at, turned) = (place.find(from), place.rotation.inverse() * dir);
        let distance = scene::hit_lamp(at, turned)? * place.scale;
        let mut others = Thing::ALL
            .into_iter()
            .filter_map(|thing| self.hit(place, thing, 0.0, from, dir));
        others.all(|other| other > distance).then_some(distance)
    }

    /// Whether a ray gets to the mouse before anything else.
    fn hits_mouse(&self, place: &Pose, from: Vec3, dir: Vec3) -> bool {
        let hit = |thing| self.hit(place, thing, 0.0, from, dir);
        let Some(distance) = hit(Thing::Mouse) else {
            return false;
        };
        let mut others = Thing::ALL.into_iter().filter(|thing| *thing != Thing::Mouse);
        others.all(|thing| hit(thing).is_none_or(|other| other > distance))
            && self.hit_key(place, from, dir).is_none()
    }

    /// The layers that show through the holes in the scene, the nearest last.
    /// The picture's is there for black frames too, behind a closed hole: the
    /// compositor tears when its layers come and go.
    fn screens(&self, place: &Pose) -> Vec<(Screen, Panel)> {
        let ui = self.panel(place, Screen::Ui);
        let mut screens = Vec::new();
        if self.picture {
            screens.push((Screen::Emulator, self.whole_screen(place)));
        }
        if self.ui_drawn {
            let over = screens.first().is_none_or(|(_, p)| in_front(&ui, p));
            screens.insert(if over { screens.len() } else { 0 }, (Screen::Ui, ui));
        }
        screens
    }

    /// With the black bars of a picture that does not fill it.
    fn whole_screen(&self, place: &Pose) -> Panel {
        self.monitor(place).panel(&Panel {
            size: scene::SCREEN_SIZE * OVERSCAN,
            ..self.emulator
        })
    }

    /// Where the monitor's speakers are for a `head`.
    fn heard(&self, head: Option<Pose>) -> Option<[sound::Heard; 2]> {
        let monitor = self.monitor(&self.place?);
        Some(sound::speakers(&head?, &monitor, scene::SCREEN_CENTER))
    }

    /// Choose the level of the picture for a `head`. Whether one that was not
    /// drawn is seen.
    fn pick_level(&mut self, head: &Pose) -> bool {
        let Some(place) = &self.place else {
            return false;
        };
        let panel = self.whole_screen(place);
        let level = panel.halvings(head.position, self.picture_size.0);
        self.level = level.clamp(0.0, (crt::LEVELS - 1) as f32) as u32;
        self.picture && self.level < self.drawn_level
    }
}

impl App {
    /// Step the core if the display frame after the one at `time` is to show
    /// a new one. False when that is to be black, see `Settings::black_frames`.
    fn advance(&mut self, pace: &mut Pace, time: i64, period: i64) -> bool {
        let next = time + period;
        let lit = pace.lit(period, self.frame_time, crate::settings::get().black_frames);
        match pace.step(next, period, self.frame_time) {
            Some(true) => {
                self.next_frame = Instant::now() + self.frame_time;
                self.step();
            }
            Some(false) => {}
            None => {
                self.tick();
            }
        }
        lit
    }

    /// Draw the UI and the emulator, each on its own target.
    fn draw_room(&mut self, room: &mut Room, crt: &Crt, input: &mut Input) -> Result<()> {
        let Some(gfx) = self.gfx.as_ref() else {
            return Ok(());
        };
        self.ui.ctx.set_pixels_per_point(UI_POINT);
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
                    let mut pass = begin_pass(&mut encoder, view, wgpu::Color::BLACK);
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
            let level = if room.mixed {
                // Squared, for steps that look even.
                (room.brightness as f32 / 100.0).powi(2)
            } else {
                room.lamp as u32 as f32
            };
            room.renderer.set_light(&gfx.queue, &patches, level);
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
        self.ui.emulator_keys = false;
        let escape = PhysicalKey::Code(KeyCode::Escape);
        self.ui_key(escape, &Key::Named(NamedKey::Escape), true, false);
        self.redraw();
    }

    fn xr_touch(&mut self, input: &mut Input, screen: Screen, phase: TouchPhase, pos: (f64, f64)) {
        let touch = Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: pos.into(),
            force: None,
            id: 0,
        };
        // The keyboard follows the last click, but not one on the key bar.
        if phase == TouchPhase::Started && self.ui.key_at(pos.0, pos.1).is_none() {
            self.ui.emulator_keys = screen == Screen::Emulator;
        }
        let for_ui = match screen {
            Screen::Ui => self.ui_touch(&touch),
            Screen::Emulator => None,
        };
        match for_ui {
            Some(touch) => input.touch(&self.ui.ctx, &touch),
            None => self.touch(touch),
        }
        self.redraw();
    }

    /// Where a point on `screen` is, in pixels. The emulator's are left of
    /// the UI, off its key bar.
    fn xr_pos(screen: Screen, uv: Vec2) -> (f64, f64) {
        let (x, y) = match screen {
            Screen::Ui => (uv.x * UI_PIXELS.0 as f32, uv.y * UI_PIXELS.1 as f32),
            Screen::Emulator => ((uv.x - 2.0) * TOUCH_PIXELS.0, uv.y * TOUCH_PIXELS.1),
        };
        (x as f64, y as f64)
    }

    /// Press a key of the keyboard, or let it go.
    fn xr_key(&mut self, room: &Room, key: usize, down: bool) {
        let Some(key) = room.renderer.keys().get(key) else {
            return;
        };
        if down {
            self.ui.emulator_keys = true;
        }
        if self.core.is_some() {
            self.press(key.code, down, self.mods());
        }
    }

    /// Show which of the keyboard's keys are down, whoever pressed them.
    fn move_keys(&self, room: &mut Room, controls: &Controls, seconds: f32) {
        let Some(gfx) = self.gfx.as_ref() else {
            return;
        };
        let keys = room.renderer.keys();
        let own = |code| {
            if keys.iter().any(|key| key.code == code) {
                code
            } else {
                unshifted(code)
            }
        };
        let typed: Vec<_> = self.keys_down.keys().map(|key| own(*key)).collect();
        room.renderer.move_keys(&gfx.queue, seconds, |i, key| {
            if controls.keys.contains(&Some(i)) || typed.contains(&key.code) {
                scene::Key::TRAVEL
            } else if key.code == libretro::RETROK_CAPSLOCK && self.shift_lock {
                scene::Key::TRAVEL / 2.0
            } else {
                0.0
            }
        });
    }

    /// Turn what the controllers or hands do into touches and keys.
    fn controls(
        &mut self,
        room: &mut Room,
        controls: &mut Controls,
        input: &mut Input,
        actions: &Actions,
    ) -> Option<Pointer> {
        let pointer = self.point(room, controls, input, actions);
        self.touch_things(room, controls, input, actions);
        let clicks = if controls.has_mouse() {
            actions.hands[controls.active].clicks
        } else {
            [false; 2]
        };
        if clicks != self.clicks {
            self.clicks = clicks;
            self.update_mouse_buttons();
        }
        room.renderer.press_mouse(clicks);
        self.move_keys(room, controls, actions.seconds);
        pointer
    }

    fn point(
        &mut self,
        room: &mut Room,
        controls: &mut Controls,
        input: &mut Input,
        actions: &Actions,
    ) -> Option<Pointer> {
        // B and Y are also the mouse's right button.
        if actions.back && !controls.has_mouse() {
            self.xr_back();
        }
        if controls.grab.is_none()
            && controls.slide.is_none()
            && actions.summon
            && let Some(head) = actions.head
        {
            if room.mixed {
                room.place = Some(head.upright());
            }
            room.forget_places();
            room.save_places();
        }
        for (held, now) in controls.keys.iter_mut().zip(&actions.hands) {
            if now.tip.is_none()
                && (!now.select || now.aim.is_none())
                && let Some(key) = held.take()
            {
                self.xr_key(room, key, false);
            }
        }
        let place = room.place?;
        for i in 0..2 {
            let now = &actions.hands[i];
            if now.select
                && !controls.hands[i].down
                && controls.grab.is_none()
                && let Some(aim) = now.aim
                && let Some((key, _)) =
                    room.hit_key(&place, aim.position, aim.rotation * Vec3::NEG_Z)
            {
                controls.keys[i] = Some(key);
                self.xr_key(room, key, true);
            }
        }
        let mut pulled = false;
        let mut gripped = false;
        for (i, (hand, now)) in controls.hands.iter_mut().zip(&actions.hands).enumerate() {
            let down = now.select;
            let gripping = now.grip && (hand.open || hand.gripping);
            let busy =
                controls.held.is_some() || controls.grab.is_some() || controls.slide.is_some();
            if !busy && !pulled && !gripped {
                pulled = down && !hand.down;
                gripped = gripping && !hand.gripping && !pulled;
                if pulled || gripped {
                    controls.active = i;
                }
            }
            hand.down = down;
            hand.gripping = gripping;
            hand.open = now.tracked && !now.grip;
        }
        pulled &= controls.keys[controls.active].is_none();
        let hand = &controls.hands[controls.active];
        if !hand.gripping && controls.grab.take().is_some() {
            room.save_places();
        }
        let now = &actions.hands[controls.active];
        if (!hand.down || now.aim.is_none()) && controls.slide.take().is_some() {
            room.save_places();
        }
        let Some(aim) = now.aim else {
            if let Some(screen) = controls.held.take() {
                self.xr_touch(input, screen, TouchPhase::Cancelled, controls.pos);
            }
            return None;
        };
        let from = aim.position;
        let dir = aim.rotation * Vec3::NEG_Z;
        let lamp = room.hit_lamp(&place, from, dir);
        if pulled && lamp.is_some() {
            room.lamp ^= true;
            self.redraw();
            pulled = false;
        }
        if pulled && room.hits_mouse(&place, from, dir) {
            controls.slide = Some(Grab::new(&aim, &room.mouse(&place), Vec3::ZERO));
        }
        if let Some(slide) = &controls.slide {
            let to = self.slide_mouse(room, &place, slide.follow(&aim).position);
            return Some(Pointer { from, to, on: None });
        }
        let nearest = Thing::ALL
            .into_iter()
            .filter_map(|thing| Some((thing, room.hit(&place, thing, GRIP_MARGIN, from, dir)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if gripped && let Some((thing, _)) = nearest {
            let phone = room.phone(&place);
            // They do not go along with the monitor.
            room.phone = Some(phone);
            room.mouse = Some(room.mouse(&place));
            let keyboard = room.keyboard(&place);
            room.keyboard = Some(keyboard);
            let grab = match thing {
                Thing::Monitor => Grab::new(&aim, &room.monitor(&place), scene::SCREEN_CENTER),
                Thing::Keyboard => Grab::new(&aim, &keyboard, scene::KEYBOARD_FOOT),
                Thing::Phone => Grab::new(&aim, &phone, Vec3::ZERO).free(),
                Thing::Mouse => Grab::new(&aim, &room.mouse(&place), Vec3::ZERO),
                Thing::Book(book) => Grab::new(&aim, &room.book(&place, book), Vec3::ZERO).free(),
            };
            controls.grab = Some((thing, grab));
        }
        if let Some((thing, grab)) = &mut controls.grab {
            let push = |v: f32| {
                if v.abs() < DEAD_ZONE {
                    0.0
                } else {
                    v * actions.seconds
                }
            };
            grab.adjust(
                push(now.stick.x) * TURN_SPEED,
                (push(now.stick.y) * PUSH_SPEED).exp(),
            );
            let other = 1 - controls.active;
            let gripping = controls.hands[other].gripping;
            let other = actions.hands[other].aim.filter(|_| gripping);
            grab.stretch(other.map(|other| other.position.distance(from)));
            let held = grab.follow(&aim);
            let to = match thing {
                Thing::Monitor if room.mixed => {
                    room.place = Some(held);
                    held.at(scene::SCREEN_CENTER)
                }
                Thing::Monitor => {
                    let held = room.put_down(&place, held, scene::MONITOR_FOOT);
                    room.monitor = Some(held);
                    held.at(scene::SCREEN_CENTER)
                }
                Thing::Phone => {
                    room.phone = Some(held);
                    held.position
                }
                Thing::Keyboard => {
                    let held = room.put_down(&place, held, scene::KEYBOARD_FOOT);
                    room.keyboard = Some(held);
                    held.at(scene::KEYBOARD_FOOT)
                }
                Thing::Mouse => {
                    let held = room.put_down(&place, held, Vec3::ZERO);
                    room.mouse = Some(held);
                    held.position
                }
                Thing::Book(book) => {
                    let turned = place.rotation.inverse() * held.rotation;
                    let held = room.put_down(&place, held, scene::book_foot(*book, turned));
                    room.books[*book] = Some(held);
                    held.position
                }
            };
            return Some(Pointer { from, to, on: None });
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
            .filter(|(_, _, uv)| lamp.is_none() && inside(*uv))
            .filter(|&(screen, distance, _)| {
                let own = match screen {
                    Screen::Emulator => Thing::Monitor,
                    Screen::Ui => Thing::Phone,
                };
                let mut others = Thing::ALL
                    .into_iter()
                    .filter(|thing| *thing != own)
                    .filter_map(|thing| room.hit(&place, thing, 0.0, from, dir));
                let key = room
                    .hit_key(&place, from, dir)
                    .map(|(_, distance)| distance);
                others.all(|other| other > distance) && key.is_none_or(|key| key > distance)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1)),
        };
        let mut pos = on.map_or(controls.pos, |(screen, _, uv)| Self::xr_pos(screen, uv));
        if controls.held.is_some() && !controls.dragging {
            let (x, y) = (pos.0 - controls.pos.0, pos.1 - controls.pos.1);
            controls.dragging = x.hypot(y) > SLOP;
            if !controls.dragging {
                pos = controls.pos;
            }
        }
        if let Some(screen) = controls.held {
            if !hand.down {
                controls.held = None;
                self.xr_touch(input, screen, TouchPhase::Ended, pos);
            } else if pos != controls.pos {
                self.xr_touch(input, screen, TouchPhase::Moved, pos);
            }
        } else if let Some((screen, _, _)) = on
            && pulled
            && controls.finger.is_none()
        {
            controls.held = Some(screen);
            controls.dragging = false;
            self.xr_touch(input, screen, TouchPhase::Started, pos);
        }
        controls.pos = pos;
        let on = match on {
            Some((screen, distance, _)) => Some((distance, room.panel(&place, screen).rotation)),
            None if lamp.is_some() => lamp.map(|distance| {
                let towards = Quat::from_rotation_arc(Vec3::Z, -dir);
                (distance, towards)
            }),
            None => room.hit_key(&place, from, dir).map(|(key, distance)| {
                let key = room.renderer.keys()[key].pose.rotation;
                let up = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                (distance, room.keyboard(&place).rotation * key * up)
            }),
        };
        let distance = on
            .map(|(distance, _)| distance)
            .or(nearest.map(|(_, distance)| distance));
        let to = from + dir * distance.unwrap_or(BEAM_LENGTH);
        Some(Pointer {
            from,
            to,
            on: on.map(|(_, rotation)| (to, rotation)),
        })
    }

    /// What the fingertips do to the phone and the keyboard. They have to
    /// come from above: one that is behind or beside a thing does not touch it.
    fn touch_things(
        &mut self,
        room: &Room,
        controls: &mut Controls,
        input: &mut Input,
        actions: &Actions,
    ) {
        let Some(place) = room.place else {
            return;
        };
        let phone = room.panel(&place, Screen::Ui);
        let keyboard = room.keyboard(&place);
        for (i, now) in actions.hands.iter().enumerate() {
            let last = std::mem::replace(&mut controls.tips[i], now.tip);
            controls.dots[i] = now.tip;
            let Some(tip) = now.tip else {
                if let Some(finger) = controls.finger.take_if(|finger| finger.hand == i) {
                    self.xr_touch(input, Screen::Ui, TouchPhase::Cancelled, finger.pos);
                }
                continue;
            };

            let (uv, height) = phone.find(tip);
            if let Some(mut finger) = controls.finger.take_if(|finger| finger.hand == i) {
                finger.deepest = finger.deepest.max(-height);
                let along = ((uv - finger.start) * phone.size).length();
                if finger.offset.is_none() && along > TIP_SLOP + finger.deepest.min(SLANT) {
                    finger.offset = Some(uv - finger.start);
                }
                let back = finger.offset.is_none() && height > RETREAT - finger.deepest;
                if height > LIFT || back || !inside(uv) {
                    self.xr_touch(input, Screen::Ui, TouchPhase::Ended, finger.pos);
                } else {
                    if let Some(offset) = finger.offset {
                        let pos = Self::xr_pos(Screen::Ui, uv - offset);
                        if pos != finger.pos {
                            finger.pos = pos;
                            self.xr_touch(input, Screen::Ui, TouchPhase::Moved, pos);
                        }
                    }
                    controls.finger = Some(finger);
                }
            } else if height <= 0.0
                && let Some((from, above)) = last.map(|last| phone.find(last))
                && above > 0.0
                && let start = from.lerp(uv, above / (above - height))
                && inside(start)
                && controls.finger.is_none()
                && controls.held.is_none()
                && controls.keys[i].is_none()
            {
                let pos = Self::xr_pos(Screen::Ui, start);
                controls.finger = Some(Finger {
                    hand: i,
                    pos,
                    start,
                    deepest: -height,
                    offset: None,
                });
                self.xr_touch(input, Screen::Ui, TouchPhase::Started, pos);
            }
            if let Some(finger) = controls.finger.as_ref().filter(|f| f.hand == i) {
                let at = finger.offset.map_or(finger.start, |_| uv);
                controls.dots[i] = Some(phone.at(at));
                continue;
            }

            let tip = keyboard.find(tip);
            let keys = room.renderer.keys();
            if let Some(key) = controls.keys[i] {
                let on = keys
                    .get(key)
                    .is_some_and(|key| key.is_at(tip) && key.height(tip) <= LIFT);
                if !on {
                    controls.keys[i] = None;
                    self.xr_key(room, key, false);
                }
            } else if let Some(last) = last.map(|last| keyboard.find(last))
                && let Some(key) = keys.iter().position(|key| {
                    key.is_at(tip) && key.height(tip) <= 0.0 && key.height(last) > 0.0
                })
            {
                controls.keys[i] = Some(key);
                self.xr_key(room, key, true);
            }
        }
    }

    /// Slide the mouse towards `to` on what it is on, and the emulator's with
    /// it. Where it got.
    fn slide_mouse(&mut self, room: &mut Room, place: &Pose, to: Vec3) -> Vec3 {
        let mouse = room.mouse(place);
        let at = scene::slide(place.find(mouse.position), place.find(to), room.mixed);
        let position = place.at(at);
        let moved = mouse.find(position) * MOUSE_COUNTS;
        self.move_mouse(moved.x as f64, moved.z as f64);
        room.mouse = Some(Pose { position, ..mouse });
        position
    }

    /// Follow the settings, and draw what is out of date.
    fn refresh_room(
        &mut self,
        xr: &Device,
        room: &mut Room,
        controls: &mut Controls,
        crt: &Crt,
        input: &mut Input,
    ) -> Result<()> {
        if crate::settings::get().keyboard != room.keyboard_model {
            for held in &mut controls.keys {
                if let Some(key) = held.take() {
                    self.xr_key(room, key, false);
                }
            }
        }
        if room.update_scene(xr)? {
            controls.grab = None;
            controls.slide = None;
            self.redraw();
        }
        let brightness = crate::settings::get().room_brightness;
        if brightness != room.brightness {
            room.brightness = brightness;
            self.redraw();
        }
        if std::mem::take(&mut self.redraw) {
            self.draw_room(room, crt, input)?;
        }
        Ok(())
    }
}
