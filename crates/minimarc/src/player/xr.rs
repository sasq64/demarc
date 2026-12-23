//! The app in VR: a monitor, in the real room or a drawn one, with a hole for
//! the screen, over a layer with the emulator's picture, which the compositor
//! samples at the display's rate. The UI is the same on a tablet. See
//! `docs/QUEST.md`.

use glam::{Quat, Vec2, Vec3};

use super::pace::Pace;
use super::panel::{Grab, Panel, Pose, in_front, inside};
use super::*;
use crate::settings::Monitor;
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
mod input;
#[cfg(target_os = "android")]
mod keyboard;
mod render;

#[cfg(not(target_os = "android"))]
pub use desktop::run;
#[cfg(target_os = "android")]
pub(super) use headset::run;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The picture goes on behind the monitor's frame, or the room shows between.
const OVERSCAN: f32 = 1.02;

const UI_PIXELS: (u32, u32) = (1536, 960);
const UI_SCALE: f64 = 1.5;
/// Where the tablet starts: beside the monitor, and nearer.
const TABLET_CENTER: Vec3 = Vec3::new(0.35, -0.17, -0.45);

/// How long the beam is when it points at nothing.
const BEAM_LENGTH: f32 = 1.0;

/// What the stick does to what is held in a second: radians, and how many
/// times further away as a power of e.
const TURN_SPEED: f32 = 1.5;
const PUSH_SPEED: f32 = 1.2;
const DEAD_ZONE: f32 = 0.2;

/// How far a finger goes before it drags, in the UI's pixels: a pinch moves
/// the ray.
const SLOP: f64 = 30.0;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    /// On the monitor.
    Emulator,
    /// On the tablet.
    Ui,
}

/// What a controller or a hand does now.
#[derive(Clone, Copy, Default)]
struct Hand {
    aim: Option<Pose>,
    select: bool,
    grip: bool,
    /// Whether `grip` is known.
    tracked: bool,
    stick: Vec2,
}

/// What the user does in a frame.
#[derive(Default)]
struct Actions {
    hands: [Hand; 2],
    head: Option<Pose>,
    back: bool,
    /// Put the monitor in front of the eyes again, and the tablet beside it.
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
    /// The grip was seen open. A hand that comes into view as a
    /// fist has to open before that counts as `gripping`.
    open: bool,
}

#[derive(Default)]
struct Controls {
    hands: [Held; 2],
    /// Which of `hands` points: the one whose trigger or grip was last
    /// pulled.
    active: usize,
    /// The panel the trigger was pulled on, until it is let go.
    held: Option<Screen>,
    /// The monitor or the tablet, in the active hand.
    grab: Option<(Screen, Grab)>,
    /// Where that finger is, in the UI's pixels.
    pos: (f64, f64),
    /// It has moved from where it came down.
    dragging: bool,
}

/// Where the active hand points.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Pointer {
    from: Vec3,
    to: Vec3,
    on: Option<(Screen, Vec2)>,
}

struct Room {
    /// The real room shows around the monitor, which can be moved. The tablet
    /// always can.
    mixed: bool,
    /// Where the scene is, once the head has been found.
    place: Option<Pose>,
    /// And the tablet, once it or the monitor has been moved.
    tablet: Option<Pose>,
    /// Where the monitor was left, if it stays there.
    place_file: Option<PathBuf>,
    /// The setting as last drawn.
    brightness: i32,
    monitor: Monitor,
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

impl Room {
    fn new(xr: &Device) -> Result<Self> {
        let emulator_target = Target::with_levels(xr, crt::PIXELS, crt::LEVELS)?;
        if let Err(e) = emulator_target.set_trilinear(xr) {
            tracing::warn!("{e}");
        }
        let mixed = Self::wants_mixed(xr);
        let monitor = crate::settings::get().monitor;
        Ok(Self {
            mixed,
            place: None,
            tablet: None,
            place_file: None,
            brightness: crate::settings::get().room_brightness,
            monitor,
            emulator: Panel {
                center: scene::SCREEN_CENTER,
                rotation: Quat::IDENTITY,
                size: scene::SCREEN_SIZE,
            },
            ui: Panel {
                center: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                size: scene::TABLET_SCREEN,
            },
            emulator_target,
            ui_target: Target::new(xr, UI_PIXELS)?,
            ui_drawn: false,
            picture: false,
            level: 0,
            drawn_level: 0,
            picture_size: crt::PIXELS,
            renderer: Renderer::new(xr, mixed, monitor)?,
        })
    }

    fn wants_mixed(xr: &Device) -> bool {
        xr.has_passthrough() && crate::settings::get().mixed_reality
    }

    /// Follow the settings. Whether they had changed.
    fn update_scene(&mut self, xr: &Device) -> Result<bool> {
        let mixed = Self::wants_mixed(xr);
        let monitor = crate::settings::get().monitor;
        if mixed == self.mixed && monitor == self.monitor {
            return Ok(false);
        }
        self.monitor = monitor;
        self.renderer.set_scene(xr, mixed, monitor)?;
        self.mixed = mixed;
        Ok(true)
    }

    fn tablet_file(&self) -> Option<PathBuf> {
        Some(self.place_file.as_ref()?.with_file_name("tablet.json"))
    }

    /// Put the monitor where it was left, else in front of the head, and the
    /// tablet where that was.
    fn first_place(&mut self, head: Pose) {
        let saved = |file: Option<PathBuf>| {
            let saved: Vec<f32> = serde_json::from_slice(&std::fs::read(file?).ok()?).ok()?;
            Pose::from_saved(&saved, head.position)
        };
        self.place = saved(self.place_file.clone()).or(Some(head.upright()));
        self.tablet = saved(self.tablet_file());
    }

    fn save_places(&self) {
        let files = [
            (self.place_file.clone(), self.place),
            (self.tablet_file(), self.tablet),
        ];
        for (file, pose) in files {
            let Some(file) = file else { continue };
            let saved = serde_json::json!(pose.map(Pose::to_saved)).to_string();
            if let Err(e) = std::fs::write(&file, saved) {
                tracing::warn!("{}: {e}", file.display());
            }
        }
    }

    /// Where the tablet is, with the scene at `place`.
    fn tablet(&self, place: &Pose) -> Pose {
        self.tablet.unwrap_or_else(|| {
            let start = place.panel(&Panel::facing_eyes(TABLET_CENTER, Vec2::ONE));
            Pose {
                position: start.center,
                rotation: start.rotation,
                scale: place.scale,
            }
        })
    }

    fn panel(&self, place: &Pose, screen: Screen) -> Panel {
        match screen {
            Screen::Emulator => place.panel(&self.emulator),
            Screen::Ui => self.tablet(place).panel(&self.ui),
        }
    }

    /// How far along a ray the monitor or the tablet is.
    fn hit(&self, place: &Pose, screen: Screen, from: Vec3, dir: Vec3) -> Option<f32> {
        let pose = match screen {
            Screen::Emulator => *place,
            Screen::Ui => self.tablet(place),
        };
        let (from, dir) = (pose.find(from), pose.rotation.inverse() * dir);
        let distance = match screen {
            Screen::Emulator => scene::hit_monitor(self.monitor, from, dir),
            Screen::Ui => scene::hit_tablet(from, dir),
        };
        Some(distance? * pose.scale)
    }

    /// The layers that show through the holes in the scene, the nearest last.
    fn screens(&self, place: &Pose, picture: bool) -> Vec<(Screen, Panel)> {
        let ui = self.panel(place, Screen::Ui);
        let mut screens = Vec::new();
        if picture {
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
        place.panel(&Panel {
            size: scene::SCREEN_SIZE * OVERSCAN,
            ..self.emulator
        })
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
            // Squared, for steps that look even.
            let level = (room.brightness as f32 / 100.0).powi(2);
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
        room: &mut Room,
        controls: &mut Controls,
        input: &mut Input,
        actions: &Actions,
    ) -> Option<Pointer> {
        if actions.back {
            self.xr_back();
        }
        if controls.grab.is_none()
            && actions.summon
            && let Some(head) = actions.head
        {
            if room.mixed {
                let scale = room.place.map_or(1.0, |place| place.scale);
                room.place = Some(Pose {
                    scale,
                    ..head.upright()
                });
            }
            room.tablet = None;
            room.save_places();
        }
        let place = room.place?;
        let mut pulled = false;
        let mut gripped = false;
        for (i, (hand, now)) in controls.hands.iter_mut().zip(&actions.hands).enumerate() {
            let down = now.select;
            let gripping = now.grip && (hand.open || hand.gripping);
            if controls.held.is_none() && controls.grab.is_none() && !pulled && !gripped {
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
        let hand = &controls.hands[controls.active];
        if !hand.gripping && controls.grab.take().is_some() {
            room.save_places();
        }
        let now = &actions.hands[controls.active];
        let Some(aim) = now.aim else {
            if controls.held.take().is_some() {
                self.xr_touch(input, TouchPhase::Cancelled, controls.pos);
            }
            return None;
        };
        let from = aim.position;
        let dir = aim.rotation * Vec3::NEG_Z;
        // In the drawn room only the tablet comes off its place.
        let nearest = [Screen::Ui, Screen::Emulator]
            .into_iter()
            .filter(|screen| *screen == Screen::Ui || room.mixed)
            .filter_map(|screen| Some((screen, room.hit(&place, screen, from, dir)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if gripped && let Some((screen, _)) = nearest {
            let tablet = room.tablet(&place);
            // It does not go along with the monitor.
            room.tablet = Some(tablet);
            let grab = match screen {
                Screen::Emulator => Grab::new(&aim, &place, scene::SCREEN_CENTER),
                Screen::Ui => Grab::new(&aim, &tablet, Vec3::ZERO).free(),
            };
            controls.grab = Some((screen, grab));
        }
        if let Some((screen, grab)) = &mut controls.grab {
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
            let to = match screen {
                Screen::Emulator => {
                    room.place = Some(held);
                    held.at(scene::SCREEN_CENTER)
                }
                Screen::Ui => {
                    room.tablet = Some(held);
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
            .filter(|(_, _, uv)| inside(*uv))
            .filter(|&(screen, distance, _)| {
                let other = match screen {
                    Screen::Emulator => Screen::Ui,
                    Screen::Ui => Screen::Emulator,
                };
                let other = room.hit(&place, other, from, dir);
                other.is_none_or(|other| other > distance)
            })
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
            .or(nearest.map(|(_, distance)| distance));
        Some(Pointer {
            from,
            to: from + dir * distance.unwrap_or(BEAM_LENGTH),
            on: on.map(|(screen, _, uv)| (screen, uv)),
        })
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
        if room.update_scene(xr)? {
            controls.grab = None;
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
