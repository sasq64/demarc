//! The room: its things, and what it shows of them.

use super::*;
use crate::documents::art::{Art, Package};

mod books;
mod control;
mod hit;
mod place;
mod save;

pub(super) use books::*;
pub(super) use control::*;
pub(super) use hit::*;
pub(super) use place::*;
pub(super) use save::*;

/// What the monitor's screen counts as for a finger on it.
const TOUCH_PIXELS: (f32, f32) = (1280.0, 960.0);

/// The eyes of someone at the desk of the drawn room, whose edge is at -0.48: the chin is just over it.
pub(super) const DESK_EYES: Vec3 = Vec3::new(0.0, 0.0, -0.2);
/// One of the things in the room.
pub(super) struct Thing {
    pub(super) object: &'static Object,
    /// Where it was left, once it or something else has been moved. For what is in a slot, where
    /// the scene would be for it to start there.
    pub(super) pose: Option<Pose>,
    /// The drawer it is in, one of `Shapes::drawers`, and where the scene has it with that shut. It then has no `pose`.
    pub(super) drawer: Option<(usize, Pose)>,
    /// It is still on its way there.
    pub(super) fall: Option<Fall>,
    /// What its zone has in it.
    pub(super) slot: Slot,
    /// Which of the things it is in the zone of.
    pub(super) inside: Option<ThingId>,
    /// It is in a hand.
    pub(super) carried: bool,
    pub(super) media: Option<Disk>,
    pub(super) paper: Option<Paper>,
    /// Its place on the shelves of `Location::Room`, see `Room::shelf_place`. It is there while it has no `pose`.
    pub(super) shelf: Option<Pose>,
    /// Of a magazine holder or a disk box.
    pub(super) rack: Option<Rack>,
    /// Where it stands in the holder it is in, or on the desktop, as that has it.
    pub(super) stand: Pose,
    /// Of a monitor: the desktop that it stands on, and moves with.
    pub(super) on: Option<ThingId>,
    /// The holder it was taken from, until it is put somewhere.
    pub(super) out_of: Option<ThingId>,
    /// The game's box that it belongs to for good. Its files stay in that.
    pub(super) home: Option<ThingId>,
    /// Its place among the floppies of its box; those with the same go by name.
    pub(super) order: usize,
}

impl Thing {
    pub(super) fn new(object: &'static Object) -> Self {
        Self {
            object,
            pose: None,
            drawer: None,
            fall: None,
            slot: Slot::default(),
            inside: None,
            carried: false,
            media: None,
            paper: None,
            shelf: None,
            rack: None,
            stand: Pose::IDENTITY,
            on: None,
            out_of: None,
            home: None,
            order: 0,
        }
    }
}

pub(super) struct Room {
    /// The real room shows around the monitor.
    pub(super) mixed: bool,
    /// The desk lamp of the drawn room is on.
    pub(super) lamp: bool,
    /// And the street's light, the wall lamp and the night light.
    pub(super) lights: [bool; 3],
    /// How far out each of `Shapes::drawers` is, from 0 to 1, and whether it is on its way out.
    pub(super) drawers: Vec<(f32, bool)>,
    /// One sits where one reads, not at the desk.
    pub(super) seated: bool,
    /// Which of `Shapes::seats` that is, or was last.
    pub(super) sit: usize,
    /// Where the scene is, once the head has been found. In the real room it
    /// goes with the monitor.
    pub(super) place: Option<Pose>,
    pub(super) things: Things<Thing>,
    /// Where the monitor was left, if it stays there.
    pub(super) place_file: Option<PathBuf>,
    /// The setting as last drawn.
    pub(super) brightness: i32,
    pub(super) monitor_model: Monitor,
    pub(super) keyboard_model: Keyboard,
    pub(super) location: Location,
    pub(super) shapes: &'static Shapes,
    /// Why a file could not be moved.
    pub(super) failed: Option<String>,
    /// The Local folder.
    pub(super) local: PathBuf,
    /// The release that runs, and where sets of floppies are to be once they do not.
    pub(super) running: Option<EmuFile>,
    pub(super) moves: Vec<(String, PathBuf)>,
    /// The documents that get ready.
    pub(super) documents: std::sync::mpsc::Receiver<Document>,
    /// And the boxes of games.
    pub(super) packages: std::sync::mpsc::Receiver<(Package, Art)>,
    /// The part of the screen with the picture on it.
    pub(super) emulator: Panel,
    pub(super) ui: Panel,
    pub(super) floating: Option<Floating>,
    pub(super) dialog: Option<FloatingDialog>,
    /// What the next one opens over.
    pub(super) dialog_at: Vec3,
    /// The setup picker is open.
    pub(super) void: Option<Void>,
    /// Where on the desk the create dialog was asked for, as the scene has it.
    pub(super) create_at: Vec3,
    /// Where it was last.
    pub(super) head: Option<Pose>,
    pub(super) icons: Icons,
    pub(super) emulator_target: Target,
    pub(super) ui_target: Target,
    /// `ui_target` has been drawn: a layer without an image is an error.
    pub(super) ui_drawn: bool,
    /// `emulator_target` has a picture.
    pub(super) picture: bool,
    /// The finest level of it that is seen, and that was last drawn.
    pub(super) level: u32,
    pub(super) drawn_level: u32,
    /// How much of the target it takes up.
    pub(super) picture_size: (u32, u32),
    /// How wide and high it is on each monitor, of what fits.
    pub(super) sizes: std::collections::BTreeMap<String, (f32, f32)>,
    pub(super) renderer: Renderer,
}

impl Room {
    pub(super) fn new(xr: &Device) -> Result<Self> {
        let icons = Icons::new(xr)?;
        let emulator_target = Target::with_levels(xr, crt::PIXELS, crt::LEVELS)?;
        if let Err(e) = emulator_target.set_trilinear(xr) {
            tracing::warn!("{e}");
        }
        let mixed = Self::wants_mixed(xr);
        let crate::settings::Settings {
            monitor, keyboard, ..
        } = crate::settings::get();
        let location = Self::wanted_location(mixed);
        let objects = objects::chosen_at(location, monitor, keyboard);
        let things = objects.iter().map(|object| Thing::new(object));
        let mut room = Self {
            mixed,
            lamp: true,
            lights: [true, false, true],
            drawers: Vec::new(),
            seated: false,
            sit: 0,
            place: None,
            things: things.collect(),
            place_file: None,
            brightness: crate::settings::get().room_brightness,
            monitor_model: monitor,
            keyboard_model: keyboard,
            location,
            shapes: crate::room::shapes(location),
            failed: None,
            local: crate::paths::local_dir(),
            running: None,
            moves: Vec::new(),
            documents: std::sync::mpsc::channel().1,
            packages: std::sync::mpsc::channel().1,
            emulator: Panel {
                center: scene::SCREEN_CENTER,
                rotation: Quat::IDENTITY,
                size: scene::SCREEN_SIZE,
            },
            ui: Panel {
                center: Vec3::ZERO,
                rotation: render::SCREEN_UP,
                size: scene::PHONE_SCREEN,
            },
            floating: None,
            dialog: None,
            dialog_at: Vec3::ZERO,
            void: None,
            create_at: Vec3::ZERO,
            head: None,
            icons,
            emulator_target,
            ui_target: Target::new(xr, UI_PIXELS)?,
            ui_drawn: false,
            picture: false,
            level: 0,
            drawn_level: 0,
            picture_size: crt::PIXELS,
            sizes: Default::default(),
            renderer: Renderer::new(xr, location, mixed, objects)?,
        };
        room.add_note(xr, "Settings", Some(Click::Settings))?;
        room.add_note(xr, "Import", Some(Click::Import))?;
        room.add_library(xr);
        let floppies: Vec<_> = Place::all().flat_map(|place| disks::all(&place.dir(&room.local))).collect();
        for disk in floppies {
            if let Err(e) = room.add_disk(xr, &disk) {
                tracing::warn!("{}: {e:#}", disk.base);
            }
        }
        Ok(room)
    }

    fn wants_mixed(xr: &Device) -> bool {
        xr.has_passthrough() && crate::settings::get().mixed_reality
    }

    /// The real room is one's own.
    fn wanted_location(mixed: bool) -> Location {
        if mixed {
            Location::Room
        } else {
            crate::settings::get().location
        }
    }

    /// Follow the settings. Whether they had changed.
    pub(super) fn update_scene(&mut self, xr: &Device) -> Result<bool> {
        let mixed = Self::wants_mixed(xr);
        let crate::settings::Settings {
            monitor, keyboard, ..
        } = crate::settings::get();
        let location = Self::wanted_location(mixed);
        if mixed == self.mixed
            && monitor == self.monitor_model
            && keyboard == self.keyboard_model
            && location == self.location
        {
            return Ok(false);
        }
        self.monitor_model = monitor;
        self.keyboard_model = keyboard;
        if location != self.location {
            // The bedroom and the rec room share the desk and the bookcase. The others have neither.
            if self.mixed || mixed || !location.has_desk() || !self.location.has_desk() {
                self.forget_places();
            }
            self.location = location;
            self.shapes = crate::room::shapes(location);
        }
        let objects = objects::chosen_at(location, monitor, keyboard);
        for (thing, object) in self.things.values_mut().iter_mut().zip(&objects) {
            if !std::ptr::eq(thing.object, *object) {
                // Another one may not fit.
                thing.drawer = None;
            }
            thing.object = object;
        }
        self.empty_slots();
        self.mixed = mixed;
        let there: Vec<_> = self.things.ids().map(|i| self.is_there(i)).collect();
        self.renderer.set_scene(xr, location, mixed, objects, &there)?;
        Ok(true)
    }

    /// Put what was made in the room, where it starts.
    pub(super) fn add(&mut self, xr: &Device, made: &Made) -> Result<ThingId> {
        let is_same =
            |thing: &&Thing| thing.object.is_made() && thing.object.kind == Some(made.kind);
        let object = made.object(self.things.values().iter().filter(is_same).count());
        let there = object.is_there(self.location, self.mixed, self.keyboard_model.id());
        let thing = self.things.new_id();
        self.renderer.add(xr, thing, object, made, there)?;
        let own = Thing {
            media: made.medium.clone(),
            ..Thing::new(object)
        };
        self.things.insert(thing, own);
        Ok(thing)
    }

    /// Put a note with `text` on the notice board, at its first free place.
    pub(super) fn add_note(&mut self, xr: &Device, text: &str, click: Option<Click>) -> Result<ThingId> {
        let board = self.things.find(|thing| thing.object.notes.is_some()).context("no notice board")?;
        let board = self.things[board].object;
        let cork = board.notes.context("no cork")?;
        let id = |n: usize| format!("note{n}");
        let n = (0..).find(|&n| self.things.find(|thing| thing.object.id == id(n)).is_none()).expect("endless");
        let at = board.start().put(&note::place(&cork, n).context("no room on the notice board")?);
        let picture = note::picture(text)?;
        let object: &'static Object = Box::leak(Box::new(Object::note(id(n), at, click)));
        let there = object.is_there(self.location, self.mixed, self.keyboard_model.id());
        let thing = self.things.new_id();
        self.renderer.add_note(xr, thing, object, &note::shape(), &picture, there)?;
        self.things.insert(thing, Thing::new(object));
        Ok(thing)
    }

    /// Put a floppy in the room, where it starts.
    pub(super) fn add_disk(&mut self, xr: &Device, disk: &Disk) -> Result<()> {
        anyhow::ensure!(self.renderer.spare() > 0, "No room for more floppies");
        let made = Made::of(&self.named(disk.clone(), &[]))?;
        let thing = self.add(xr, &made)?;
        self.reset(thing);
        Ok(())
    }

    /// The same for each of `disks`. Those there is no room for are gone.
    pub(super) fn add_disks(&mut self, xr: &Device, disks: &[Disk]) -> Result<()> {
        let mut added = Ok(());
        for disk in disks {
            if let Err(e) = self.add_disk(xr, disk) {
                disks::remove(disk);
                added = Err(e);
            }
        }
        added
    }

    /// Whether it is drawn: what is in a drive only with that.
    pub(super) fn is_there(&self, thing: ThingId) -> bool {
        let Thing {
            object,
            inside,
            fall,
            drawer,
            ..
        } = &self.things[thing];
        let shows = |owner: ThingId| {
            self.things[owner].object.zone.is_some() || self.is_near(owner) && self.is_filled(owner) && !self.is_shut(owner)
        };
        object.is_there(self.location, self.mixed, self.keyboard_model.id())
            && (!self.on_shelf(thing) || self.has_bookcase())
            && !self.is_elsewhere(thing)
            && drawer.is_none_or(|(drawer, _)| self.has_bookcase() && self.way_out(drawer) > 0.0)
            && inside.is_none_or(|owner| (shows(owner) || fall.is_some()) && self.is_there(owner))
    }

    /// Take `thing` out of the room.
    pub(super) fn remove(&mut self, thing: ThingId) -> Thing {
        if let Some(file) = self.thing_file(&self.things[thing]) {
            let _ = std::fs::remove_file(file);
        }
        self.renderer.remove(thing);
        self.things.remove(thing)
    }

    /// A floppy is gone for good, and its set with the last one.
    pub(super) fn destroy(&mut self, thing: ThingId) {
        let gone = self.remove(thing);
        let Some(media) = gone.media else { return };
        disks::remove(&media);
    }

    /// Which of `things` does that.
    pub(super) fn index(&self, role: Role) -> ThingId {
        let index = self.things.find(|thing| thing.object.role == role);
        index.expect("one of each")
    }

    /// Where a thing is, with the scene at `place`.
    pub(super) fn pose(&self, place: &Pose, thing: ThingId) -> Pose {
        let rest = self.rest(place, thing);
        self.things[thing]
            .fall
            .map_or(rest, |fall| fall.pose(&rest))
    }

    /// The same once it has fallen.
    pub(super) fn rest(&self, place: &Pose, thing: ThingId) -> Pose {
        let Thing {
            object,
            pose,
            inside,
            shelf,
            stand,
            on,
            drawer,
            ..
        } = &self.things[thing];
        if let Some(owner) = self.holder_of(thing).or(*on) {
            return self.pose(place, owner).put(stand);
        }
        if let Some(owner) = *inside
            && let Some(zone) = &self.things[owner].object.zone
        {
            return zone.held(&self.pose(place, owner), &self.things[owner].slot);
        }
        if let Some((drawer, shut)) = drawer {
            let out = self.shapes.drawers.get(*drawer).map_or(Vec3::ZERO, |own| own.slide);
            let position = shut.position + out * self.way_out(*drawer);
            return place.put(&Pose { position, ..*shut });
        }
        pose.unwrap_or_else(|| place.put(&shelf.map_or_else(|| object.start(), |shelf| self.shelf_place(&shelf))))
    }

    pub(super) fn poses(&self, place: &Pose) -> Vec<Pose> {
        self.things.ids()
            .map(|i| self.pose(place, i))
            .collect()
    }

    pub(super) fn pose_of(&self, place: &Pose, role: Role) -> Pose {
        self.pose(place, self.index(role))
    }

    pub(super) fn panel(&self, place: &Pose, screen: Screen) -> Panel {
        if screen == Screen::Ui
            && let Some(void) = &self.void
        {
            return void.buttons();
        }
        if screen == Screen::Dialog
            && let Some(dialog) = self.dialog()
        {
            return dialog;
        }
        let (panel, role) = match screen {
            Screen::Emulator => (&self.emulator, Role::Screen),
            _ => (&self.ui, Role::Ui),
        };
        self.pose_of(place, role).panel(panel)
    }

    /// The part of `ui_target` that is seen, from the top left.
    pub(super) fn ui_size(&self) -> (u32, u32) {
        if self.void.is_some() {
            void::PIXELS
        } else {
            UI_PIXELS
        }
    }

    /// Where a point on `screen` is, in pixels. The emulator's are left of
    /// the UI, off its key bar.
    pub(super) fn pixel(&self, screen: Screen, uv: Vec2) -> (f64, f64) {
        let ui = match &self.dialog {
            Some(dialog) if screen == Screen::Dialog => dialog.size,
            _ => self.ui_size(),
        };
        let (x, y) = match screen {
            Screen::Ui | Screen::Window | Screen::Dialog => (uv.x * ui.0 as f32, uv.y * ui.1 as f32),
            Screen::Emulator => ((uv.x - 2.0) * TOUCH_PIXELS.0, uv.y * TOUCH_PIXELS.1),
        };
        (x as f64, y as f64)
    }

    /// Draw what `eyes` see from the scene at `place`, or of the setup picker, with the hands
    /// at `joints`. The picture is `lit`, see `Settings::black_frames`.
    pub(super) fn draw(
        &mut self,
        xr: &Device,
        eyes: &[render::View],
        place: &Pose,
        joints: [Option<hands::Joints>; 2],
        lit: bool,
    ) -> Result<()> {
        if let Some(void) = &self.void {
            self.renderer.move_hands(&xr.queue, &void.place, joints);
            return self.renderer.draw_void(xr, eyes, void);
        }
        let poses = self.poses(place);
        self.renderer.panes = self.window().into_iter().chain(self.dialog()).collect();
        for thing in self.things.ids().collect::<Vec<_>>() {
            let is_stored = self.holder_of(thing).is_some() || self.on_shelf(thing);
            self.renderer.set_use(thing, self.things[thing].carried, is_stored);
        }
        self.renderer.move_hands(&xr.queue, place, joints);
        self.renderer
            .draw(xr, eyes, place, &poses, self.picture && lit, !self.picture)
    }

    /// `update_scene` does the rest.
    pub(super) fn go_through_door(&self) {
        let mut settings = crate::settings::get();
        settings.location = match self.location {
            Location::Room => Location::RecRoom,
            Location::Tower | Location::Floor | Location::RecRoom => Location::Room,
        };
        crate::settings::set(settings);
    }

    /// Sit down in the other seat, with the wall lamp on where one reads. Where the space is then, as it sees the
    /// one that has the scene's origin at its own.
    pub(super) fn change_seat(&mut self, to: Option<usize>) -> Pose {
        self.seated = to.is_some();
        self.sit = to.unwrap_or(self.sit);
        self.lights[1] |= self.reads();
        self.seat()
    }

    /// One sits where the lamp beside it is what one reads by.
    pub(super) fn reads(&self) -> bool {
        self.seated && self.shapes.seats().nth(self.sit).is_some_and(|seat| seat.lamp)
    }

    /// Where the space is for the seat one is in, also after a view reset.
    pub(super) fn seat(&self) -> Pose {
        match self.shapes.seats().nth(self.sit) {
            Some(reading) if self.seated => {
                let rotation = Quat::from_rotation_y(reading.turn.to_radians());
                Pose::IDENTITY.within(&Pose {
                    position: reading.eyes,
                    rotation,
                    scale: 1.0,
                })
            }
            _ if !self.mixed && self.location.has_desk() => Pose::IDENTITY.within(&Pose {
                position: DESK_EYES,
                ..Pose::IDENTITY
            }),
            _ => Pose::IDENTITY,
        }
    }

    /// The layers that show through the holes in the scene, the nearest last.
    /// The picture's is there for black frames too, behind a closed hole: the
    /// compositor tears when its layers come and go.
    pub(super) fn screens(&self, place: &Pose) -> Vec<(Screen, Panel)> {
        let ui = self.panel(place, Screen::Ui);
        let mut screens = Vec::new();
        if self.picture && self.void.is_none() {
            // A television in the room has it too, behind everything else.
            if let Some(tv) = self.shapes.tv.as_ref().filter(|_| !self.mixed) {
                let size = scene::SCREEN_SIZE * OVERSCAN;
                screens.push((Screen::Emulator, tv.pose(place).panel(&Panel { size, ..self.emulator })));
            }
            screens.push((Screen::Emulator, self.whole_screen(place)));
        }
        if self.ui_drawn {
            let over = screens.first().is_none_or(|(_, p)| in_front(&ui, p));
            screens.insert(if over { screens.len() } else { 0 }, (Screen::Ui, ui));
        }
        if let Some(window) = self.window() {
            let behind = screens.iter().position(|(_, p)| !in_front(&window, p));
            screens.insert(behind.unwrap_or(screens.len()), (Screen::Window, window));
        }
        if let Some(dialog) = self.dialog() {
            let before = screens.iter().position(|(_, p)| in_front(p, &dialog));
            screens.insert(before.unwrap_or(screens.len()), (Screen::Dialog, dialog));
        }
        screens
    }

    /// With the black bars of a picture that does not fill it.
    pub(super) fn whole_screen(&self, place: &Pose) -> Panel {
        self.pose_of(place, Role::Screen).panel(&Panel {
            size: scene::SCREEN_SIZE * OVERSCAN,
            ..self.emulator
        })
    }

    /// Where the monitor's speakers are for a `head`.
    pub(super) fn heard(&self, head: Option<Pose>) -> Option<[sound::Heard; 2]> {
        let monitor = self.pose_of(&self.place?, Role::Screen);
        Some(sound::speakers(&head?, &monitor, scene::SCREEN_CENTER))
    }

    /// Choose the level of the picture for a `head`. Whether one that was not
    /// drawn is seen.
    pub(super) fn pick_level(&mut self, head: &Pose) -> bool {
        let Some(place) = &self.place else {
            return false;
        };
        let panel = self.whole_screen(place);
        let level = panel.halvings(head.position, self.picture_size.0);
        self.level = level.clamp(0.0, (crt::LEVELS - 1) as f32) as u32;
        self.picture && self.level < self.drawn_level
    }
}
