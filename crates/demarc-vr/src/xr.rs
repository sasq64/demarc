//! The app in VR: a monitor, in the real room or a drawn one, with a hole for
//! the screen, over a layer with the emulator's picture, which the compositor
//! samples at the display's rate. The UI is the same on a phone. See
//! `docs/QUEST.md`.

use glam::{Quat, Vec2, Vec3};

use super::book::{self, Book, Part, Shape};
use super::drop::{Fall, Footprint, OVERHANG, flat};
use super::made::{Kind, Made};
use super::model_keys::unshifted;
use super::note::{self, Click};
use super::objects::{self, Bounds, Hold, Object, Role};
use super::pace::Pace;
use super::pages::{Dialog, PageRequest};
use super::panel::{Grab, Panel, Pose, Ray, in_front, inside};
use super::room::Shapes;
use super::things::{ThingId, Things};
use super::zone::Slot;
use super::*;
use crate::disks::{self, Disk};
use crate::floppies::Batch;
use crate::documents::library::Design;
use crate::documents::{self, Document, Reader};
use crate::places::Place;
use crate::settings::{Keyboard, Location, Monitor, Setup};
use controls::*;
use crt::Crt;
#[cfg(not(target_os = "android"))]
use desktop::{Device, Target};
#[cfg(target_os = "android")]
use device::{Device, Target};
use dialog::FloatingDialog;
use floating::Floating;
use icons::{Icon, Icons};
use input::Input;
use library::Rack;
use render::Renderer;
use room::*;
use session::VrSession;
use void::Void;

mod controls;
mod crt;
#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
mod device;
mod dialog;
mod floating;
mod game_boxes;
mod hands;
#[cfg(target_os = "android")]
mod headset;
mod icons;
mod input;
mod interact;
#[cfg(target_os = "android")]
mod keyboard;
mod library;
mod render;
mod reverb;
mod room;
mod session;
mod sound;
mod void;

#[cfg(not(target_os = "android"))]
pub use desktop::run;
#[cfg(target_os = "android")]
pub(crate) use headset::run;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The picture goes on behind the monitor's frame, or the room shows between.
const OVERSCAN: f32 = 1.02;

const UI_PIXELS: (u32, u32) = (576, 1248);
/// For the distances a finger travels.
const UI_SCALE: f64 = 1.8;
/// For the size of the text.
const UI_POINT: f32 = 1.2;
/// How long the beam is when it points at nothing.
const BEAM_LENGTH: f32 = 1.0;

/// What the stick does to what is held in a second: radians, and how many
/// times further away as a power of e.
const TURN_SPEED: f32 = 1.5;
const PUSH_SPEED: f32 = 1.2;
const DEAD_ZONE: f32 = 0.2;
/// How far a hand may turn, in radians, for the grip to still take the floppy that its stick got to.
const CYCLE_TURN: f32 = 0.05;
/// How bright the desk lamp looks, 1 being as it was baked.
const LAMP_LEVEL: f32 = 0.4;
/// How far the stick is pushed for the joystick to go that way.
const STICK_PUSH: f32 = 0.5;
/// How far the desk may be from who puts something on it.
const PLACE_REACH: f32 = 4.0;
/// How far a fingertip has to come off what it touches to let go.
const LIFT: f32 = 0.005;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    /// On the monitor.
    Emulator,
    /// On the phone.
    Ui,
    /// In the air.
    Window,
    Dialog,
}

impl Screen {
    /// What it is on, if on a thing.
    fn role(self) -> Option<Role> {
        match self {
            Self::Emulator => Some(Role::Screen),
            Self::Ui => Some(Role::Ui),
            Self::Window | Self::Dialog => None,
        }
    }
}

/// What a controller or a tracked hand does now. A hand only has its `tip`.
#[derive(Clone, Copy, Default)]
struct Hand {
    aim: Option<Pose>,
    /// Where what it holds is held.
    palm: Option<Vec3>,
    /// How it is bent, to draw it.
    joints: Option<hands::Joints>,
    select: bool,
    grip: bool,
    /// Whether `grip` is known.
    tracked: bool,
    /// A or X, and B or Y: the mouse's buttons, for the hand that has it. The first is also the
    /// joystick's.
    clicks: [bool; 2],
    stick: Vec2,
    /// Steps up or down with a mouse wheel, which `stick` has too.
    notches: f32,
    /// Of the index finger.
    tip: Option<Vec3>,
    /// There is no controller in it.
    away: bool,
    /// Where it is then, if the headset sees it.
    bare: Option<Vec3>,
}

/// What the user does in a frame.
#[derive(Clone, Copy, Default)]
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

/// Where a hand points.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Pointer {
    from: Vec3,
    to: Vec3,
    /// Where a dot shows it, and what it lies on.
    on: Option<(Vec3, Quat)>,
    /// What is there in place of the dot.
    icon: Option<Icon>,
}

impl VrApp {
    /// Step the core if the display frame after the one at `time` is to show
    /// a new one. False when that is to be black, see `Settings::black_frames`.
    fn advance(&mut self, pace: &mut Pace, time: i64, period: i64) -> bool {
        let next = time + period;
        let lit = pace.lit(period, self.player.frame_time, crate::settings::get().black_frames);
        match pace.step(next, period, self.player.frame_time) {
            Some(true) => {
                self.player.next_frame = Instant::now() + self.player.frame_time;
                self.step();
            }
            Some(false) => {}
            None => {
                self.tick();
            }
        }
        lit
    }

    /// Do what the UI asked for.
    fn room_request(&mut self, room: &mut Room, request: UiRequest) {
        match request {
            UiRequest::Create(file) => {
                if !room.bring_back(&disks::id(&file)) {
                    self.floppies.create(file);
                }
            }
            request => self.player.ui_request(request),
        }
    }

    /// Draw the UI and the emulator, each on its own target.
    fn draw_room(&mut self, xr: &Device, room: &mut Room, crt: &Crt, input: &mut Input) -> Result<()> {
        let Some(gfx) = self.player.gfx.as_ref() else {
            return Ok(());
        };
        self.player.ui.ctx.set_pixels_per_point(UI_POINT);
        let raw = input.take(&self.player.ui.ctx, gfx);
        let Some((frame, _, requests)) = self.player.run_ui(raw, &mut self.pages) else {
            return Ok(());
        };
        let Some(gfx) = self.player.gfx.as_mut() else {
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
                let stretch = room.picture_stretch();
                let size = Crt::size(gfx, stretch);
                let (rect, crop) = crt::place(gfx, size, stretch);
                crt.draw(gfx, &mut room.emulator_target, room.level, rect, crop)?;
                room.drawn_level = room.level;
                room.picture_size = size;
                let part = Vec2::new(rect.2 / size.0 as f32, rect.3 / size.1 as f32);
                room.emulator.size = scene::SCREEN_SIZE * OVERSCAN * part;
                room.picture = true;
                if let Some(colors) = &self.colors {
                    patches = colors.patches(size, rect, crop);
                }
            }
            let level = if room.mixed {
                // Squared, for steps that look even.
                (room.brightness as f32 / 100.0).powi(2)
            } else if room.shapes.is_hall() {
                1.0
            } else {
                room.lamp as u32 as f32 * LAMP_LEVEL.powi(2)
            };
            room.renderer.set_light(&patches, level);
            room.renderer.lights = room.lights;
            room.renderer.seated = room.reads();
            Ok(())
        })?;
        if let Some(perf) = self.player.perf.as_mut() {
            perf.render.add(drawn.elapsed());
        }
        for request in requests {
            self.room_request(room, request);
        }
        self.draw_dialog(xr, room, input)?;
        for request in std::mem::take(&mut self.pages.requests) {
            match request {
                PageRequest::Ssh(request) => self.ssh_request(request),
                PageRequest::EmptyTrash => {
                    if let Err(e) = crate::places::empty_trash(&room.local) {
                        self.player.ui.error(&format!("{e:#}"));
                    }
                }
                PageRequest::Design(dir, design) => {
                    if let Err(e) = room.design(xr, dir, &design, room.create_at) {
                        self.player.ui.error(&format!("{e:#}"));
                    }
                }
            }
        }
        self.sync();
        Ok(())
    }

    /// Go to the setup picker's place or back, or have it show another thing.
    fn update_void(&mut self, xr: &Device, room: &mut Room, controls: &mut Controls) -> Result<()> {
        let last = room.void.as_ref().map(|void| (void.place, void.shown));
        if self.player.ui.setup == last.map(|(_, shown)| shown) {
            return Ok(());
        }
        room.void = None;
        self.player.redraw();
        let Some(setup) = self.player.ui.setup else {
            room.renderer.clear_shown();
            return Ok(());
        };
        if last.is_none() {
            self.release_keys(room, controls);
            controls.put_back(room);
            room.save_places();
            controls.slide = None;
            controls.plays = false;
            self.pages.stop_typing(&mut self.player.ui);
        }
        let place = last.map(|(place, _)| place).or(room.head).or(room.place);
        let void = Void::new(place.unwrap_or(Pose::IDENTITY), setup);
        room.renderer.show(xr, void.objects())?;
        room.void = Some(void);
        Ok(())
    }

    /// Get the floppies that the BBS asked for.
    fn serve_cartridge(&mut self, xr: &Device, room: &mut Room) {
        if let Some(file) = self.take_order() {
            if room.bring_back(&disks::id(&file)) {
                self.answer_order(Ok("The floppies are there already".into()));
            } else {
                self.order(file);
            }
        }
        self.finish_orders(|disks| room.add_disks(xr, disks));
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
            self.release_keys(room, controls);
            if self.player.booted {
                self.player.power_off();
                self.sync();
            }
        }
        self.update_void(xr, room, controls)?;
        if std::mem::take(&mut self.player.imported) {
            self.floppies.import();
        }
        while let Some(made) = self.floppies.poll() {
            self.player.redraw();
            let made = made.unwrap_or_else(|e| {
                tracing::error!("{e:#}");
                self.player.ui.error(&format!("{e:#}"));
                Batch::default()
            });
            if let Some(message) = made.message {
                self.player.ui.reload_local();
                self.player.ui.message(message);
            }
            for id in made.there {
                room.bring_back(&id);
            }
            if let Err(e) = room.add_disks(xr, &made.disks) {
                self.player.ui.error(&format!("{e:#}"));
            }
        }
        self.serve_cartridge(xr, room);
        if let Ok(document) = room.documents.try_recv() {
            let path = document.path.clone();
            if let Err(e) = room.add_document(xr, document) {
                tracing::warn!("{}: {e:#}", path.display());
            }
        }
        room.running = self.player.ui.playing.clone();
        room.update_library(xr);
        room.update_books(xr);
        if let Some(error) = room.failed.take() {
            self.player.ui.error(&error);
        }
        self.update_window(xr, room)?;
        let seat = room.seat();
        if room.update_scene(xr)? {
            room.summon_window();
            room.seated = false;
            if room.seat() != seat {
                controls.seat = Some(room.seat());
                room.move_dialog(&seat.within(&room.seat()));
            }
            controls.put_back(room);
            room.tidy();
            controls.slide = None;
            controls.plays = false;
            self.player.redraw();
        }
        room.renderer.update_quality(xr)?;
        let brightness = crate::settings::get().room_brightness;
        if brightness != room.brightness {
            room.brightness = brightness;
            self.player.redraw();
        }
        if std::mem::take(&mut self.player.redraw) {
            self.draw_room(xr, room, crt, input)?;
        }
        Ok(())
    }
}
