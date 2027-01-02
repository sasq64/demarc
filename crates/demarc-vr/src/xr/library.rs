//! The bookcase: books, magazine holders and disk boxes on its shelves, and what is in those. Files go
//! where their things are put. `game_boxes` has the boxes of games.

use std::path::Path;
use std::sync::mpsc::Receiver;

use super::game_boxes::{self, Packed};
use super::*;
use crate::documents::library::What;
use crate::documents::{by_number, library};
use crate::places::{self, Place};
use crate::shelf;

/// How near the middle of a magazine has to be to that point over a holder to go in, and how far
/// out it is shown then.
const REACH: f32 = 0.13;
const OPENING: Vec3 = Vec3::new(0.0, 0.33, -0.02);
const LIFTED: f32 = 0.1;

/// How long the lid takes to open, and to shut.
const LID_TIME: f32 = 0.5;
/// How fast the floppies lean over: the larger the faster, and at least so many in a second.
const LEAN_SPEED: f32 = 12.0;
const LEAN_LEAST: f32 = 6.0;
/// How long a magazine takes to come up.
const RISE_TIME: f32 = 0.25;
/// How many floppies or magazines a full push of the stick goes by in a second.
const BROWSE_SPEED: f32 = 12.0;

/// What a magazine holder or a disk box has.
pub(super) struct Rack {
    pub(super) dir: PathBuf,
    /// How many of its files are not there as things yet, or of its floppies.
    pub(super) waiting: usize,
    /// They get ready.
    coming: Option<Receiver<Document>>,
    disks: Option<DiskBox>,
    /// Of the box of a game.
    pub(super) packed: Option<Packed>,
    /// The first floppy that does not lean forward, or the magazine that comes up, and the one to get to.
    at: f32,
    goal: f32,
    /// Its magazine is to be up, until the next frame, and how far it is, of 1.
    rises: bool,
    up: f32,
}

impl Rack {
    pub(super) fn new(dir: PathBuf, waiting: usize, disks: Option<DiskBox>) -> Self {
        Self { dir, waiting, coming: None, disks, packed: None, at: 0.0, goal: 0.0, rises: false, up: 0.0 }
    }
}

/// What only a disk box has.
#[derive(Default)]
pub(super) struct DiskBox {
    /// How far its lid is open, and was when that was last drawn, of 1.
    lid: f32,
    drawn: f32,
    opens: bool,
    /// The floppies that are not there yet.
    disks: Vec<Disk>,
    coming: Option<Receiver<Result<Made>>>,
}

fn over(owner: &Pose, stand: &Pose, lifted: f32) -> Pose {
    owner.put(&Pose { position: stand.position + Vec3::Y * lifted, ..*stand })
}

impl Room {
    /// Put the holders in the bookcase, and have the other documents get ready.
    pub(super) fn add_library(&mut self, xr: &Device) {
        let (book_case, shelf) = (places::book_case(&self.local), places::shelf(&self.local));
        for holder in library::holders(&book_case) {
            if let Err(e) = self.add_holder(xr, &holder) {
                tracing::warn!("{}: {e:#}", holder.dir.display());
            }
        }
        for own in library::holders(&shelf) {
            if let Err(e) = self.add_box(xr, &own) {
                tracing::warn!("{}: {e:#}", own.dir.display());
            }
        }
        let floppies = [&book_case, &shelf].into_iter().flat_map(|dir| disks::all(dir)).map(|disk| disk.image);
        for path in floppies.chain(documents::files(&shelf)) {
            tracing::warn!("{} cannot be there", path.display());
        }
        self.packages = game_boxes::packages(book_case.clone());
        let loose = Place::all().map(|place| place.dir(&self.local));
        let files = loose.chain([book_case]).flat_map(|dir| documents::files(&dir)).collect();
        self.documents = documents::load(&self.local, files, false, book::thickness);
    }

    fn add_holder(&mut self, xr: &Device, holder: &library::Holder) -> Result<ThingId> {
        let name = places::hash(&places::book_case(&self.local), &holder.dir);
        let id = format!("{}-holder-{name:08x}", Object::MADE);
        let waiting = documents::files(&holder.dir).len();
        let rack = Rack::new(holder.dir.clone(), waiting, None);
        self.add_rack(xr, Object::holder(id), &Made::holder(holder)?, shelf::HOLDER, rack)
    }

    fn add_box(&mut self, xr: &Device, own: &library::Holder) -> Result<ThingId> {
        let mut disks = Vec::new();
        let all = disks::all(&own.dir);
        let fitting = |model| all.iter().filter(|disk| Made::fits_box(disk, model)).count();
        let is_big = own.big.unwrap_or(fitting(&shelf::BOX_525) > fitting(&shelf::BOX_35));
        let model = if is_big { &shelf::BOX_525 } else { &shelf::BOX_35 };
        for disk in all {
            if !Made::fits_box(&disk, model) {
                tracing::warn!("{} does not fit in {}", disk.base, own.dir.display());
            } else if disks.len() == model.room {
                tracing::warn!("no room for {} in {}", disk.base, own.dir.display());
            } else {
                disks.push(self.named(disk, &disks));
            }
        }
        let name = places::hash(&places::shelf(&self.local), &own.dir);
        let id = format!("{}-box-{name:08x}", Object::MADE);
        let waiting = disks.len();
        let disks = Some(DiskBox { disks, ..Default::default() });
        let rack = Rack::new(own.dir.clone(), waiting, disks);
        self.add_rack(xr, Object::disk_box(id, model), &Made::disk_box(own, model)?, model.size, rack)
    }

    fn add_rack(&mut self, xr: &Device, object: Object, made: &Made, size: Vec3, rack: Rack) -> Result<ThingId> {
        let on_wall = rack.disks.as_ref().and_then(|_| {
            shelf::on_wall(crate::room::shapes(Location::Room), &object.bounds(), &self.shelved())
        });
        let order = if rack.disks.is_some() { &shelf::BOXES } else { &shelf::HOLDERS };
        let in_case = || Some(shelf::holder(self.free_place(order, Vec3::new(size.z, size.y, size.x))?, size));
        let at = on_wall.or_else(in_case).context("no room on the shelves")?;
        let object: &'static Object = Box::leak(Box::new(object));
        let thing = self.things.new_id();
        self.renderer.add(xr, thing, object, made, false)?;
        self.things.insert(thing, Thing { shelf: Some(at), rack: Some(rack), ..Thing::new(object) });
        Ok(thing)
    }

    /// What the create dialog has for a holder or a box, and its directory.
    pub(super) fn design_of(&self, thing: ThingId) -> Option<(PathBuf, Design)> {
        if self.packed(thing).is_some() {
            return None;
        }
        let rack = self.things[thing].rack.as_ref()?;
        let own = library::holder(rack.dir.clone());
        let (what, color) = match self.box_model(thing) {
            Some(model) if model.kind == Kind::DiskBox525 => (What::Box525, own.color),
            Some(_) => (What::Box35, own.color),
            None => (What::Holder, Some(crate::made::holder_color(&own))),
        };
        let design = Design {
            what,
            label_type: own.label_type,
            text_direction: own.text_direction,
            text: own.label,
            font: own.font,
            ..Design::default()
        };
        let design = Design {
            color: color.unwrap_or(design.color),
            label_color: own.label_color.unwrap_or(design.label_color),
            ..design
        };
        Some((rack.dir.clone(), design))
    }

    /// Have the floppy `image` as `design` has it.
    fn design_disk(&mut self, xr: &Device, image: &Path, design: &Design) -> Result<()> {
        let is_it = |own: &Thing| own.media.as_ref().is_some_and(|disk| disk.image == image);
        let thing = self.things.find(is_it).context("it is gone")?;
        let disk = self.things[thing].media.as_ref().context("no floppy")?;
        let disk = disks::restyle(disk, &Made::design(disk), design)?;
        self.renderer.restyle(xr, thing, &Made::of(&disk)?);
        self.things[thing].media = Some(disk);
        Ok(())
    }

    /// Have the holder or the box of the directory `path`, or the floppy with that image, as `design` has it, or
    /// with none make one, on the desk at `at`.
    pub(super) fn design(&mut self, xr: &Device, path: Option<PathBuf>, design: &Design, at: Vec3) -> Result<()> {
        if let Some(dir) = path {
            if matches!(design.what, What::Medium(_)) {
                return self.design_disk(xr, &dir, design);
            }
            let is_own = |own: &Thing| own.rack.as_ref().is_some_and(|rack| rack.dir == dir);
            let thing = self.things.find(is_own).context("it is gone")?;
            library::write(&dir, design)?;
            let own = library::holder(dir);
            let made = match self.box_model(thing) {
                Some(model) => Made::disk_box(&own, model)?,
                None => Made::holder(&own)?,
            };
            self.renderer.restyle(xr, thing, &made);
            return Ok(());
        }
        let is_box = design.what != What::Holder;
        let parent = if is_box { places::shelf(&self.local) } else { places::book_case(&self.local) };
        let own = library::holder(library::create(&parent, design)?);
        let added = if is_box { self.add_box(xr, &own) } else { self.add_holder(xr, &own) };
        let thing = added.inspect_err(|_| {
            let _ = std::fs::remove_file(own.dir.join(crate::files::CONTAINER));
            let _ = std::fs::remove_dir(&own.dir);
        })?;
        let Some(place) = self.place else { return Ok(()) };
        let object = self.things[thing].object;
        let position = at - object.bounds().middle();
        let from = place.put(&Pose { position, ..Pose::IDENTITY });
        if let Some((_, spot)) = self.spot(&place, thing, &from) {
            self.things[thing].pose = Some(place.put(&spot));
            self.save_places();
        }
        Ok(())
    }

    fn disk_box(&self, owner: ThingId) -> Option<&DiskBox> {
        self.things[owner].rack.as_ref()?.disks.as_ref()
    }

    fn disk_box_mut(&mut self, owner: ThingId) -> Option<&mut DiskBox> {
        self.things[owner].rack.as_mut()?.disks.as_mut()
    }

    fn box_model(&self, owner: ThingId) -> Option<&'static shelf::BoxModel> {
        self.things[owner].object.box_model()
    }

    pub(super) fn is_box(&self, thing: ThingId) -> bool {
        self.disk_box(thing).is_some()
    }

    /// Whether it is a disk box with its lid all the way up.
    pub(super) fn is_open_box(&self, thing: ThingId) -> bool {
        self.disk_box(thing).is_some_and(|own| own.lid == 1.0 && own.opens)
    }

    /// How far along a ray a disk box is, in its own frame, and whether that is its lid.
    pub(super) fn hit_box(&self, owner: ThingId, ray: Ray) -> Option<(f32, bool)> {
        let (tray, lid) = self.box_model(owner)?.hits(self.disk_box(owner)?.lid);
        let all = tray.iter().map(|b| (b, false)).chain(lid.iter().map(|b| (b, true)));
        all.filter_map(|(b, is_lid)| Some((scene::hit_box(b.min, b.max, 0.0, ray)?, is_lid)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Whether a click there opens or shuts a box. One of a game does that anywhere.
    pub(super) fn hits_lid(&self, place: &Pose, owner: ThingId, ray: Ray) -> bool {
        if self.packed(owner).is_some() {
            return true;
        }
        let pose = self.pose(place, owner);
        let hit = self.hit_box(owner, ray.within(&pose));
        hit.is_some_and(|(_, is_lid)| is_lid)
    }

    /// Whether the lid of a box is up, or on its way there.
    pub(super) fn lid_opens(&self, owner: ThingId) -> bool {
        self.disk_box(owner).is_some_and(|own| own.opens) || self.opens(owner)
    }

    /// Whether it is no box that is open, or on its way.
    pub(super) fn is_lid_shut(&self, owner: ThingId) -> bool {
        let is_down = self.disk_box(owner).is_none_or(|own| own.lid == 0.0) && self.packed(owner).is_none_or(|own| own.way == 0.0);
        is_down && !self.lid_opens(owner)
    }

    /// Open a box, or shut it.
    pub(super) fn turn_lid(&mut self, owner: ThingId) {
        self.turn_cover(owner);
        if let Some(own) = self.disk_box_mut(owner) {
            own.opens ^= true;
            if !own.opens
                && let Some(rack) = &mut self.things[owner].rack
            {
                rack.goal = 0.0;
            }
        }
    }

    /// Whether one can go through what is in it: an open disk box, or a magazine holder that is not on its shelf.
    pub(super) fn can_browse(&self, owner: ThingId) -> bool {
        let is_holder = self.things[owner].object.is_holder();
        self.is_open_box(owner) || is_holder && self.is_near(owner) && !self.on_shelf(owner)
    }

    /// Have the magazine that a holder shows come up, for this frame.
    pub(super) fn raise(&mut self, owner: ThingId) {
        if let Some(rack) = &mut self.things[owner].rack {
            rack.rises = rack.disks.is_none();
        }
    }

    /// Have a box or a holder show `thing`, which is in it.
    pub(super) fn show_in_box(&mut self, owner: ThingId, thing: ThingId) {
        let at = self.inside(owner, None).iter().position(|&i| i == thing);
        if let Some((at, own)) = at.zip(self.things[owner].rack.as_mut()) {
            own.goal = at as f32;
        }
    }

    /// Go on through a box or a holder as the stick is `pushed`, up being to the back, for a time,
    /// or by the `notches` of a wheel.
    pub(super) fn browse(&mut self, owner: ThingId, pushed: f32, notches: f32, seconds: f32) {
        let last = self.inside(owner, None).len().saturating_sub(1) as f32;
        let Some(own) = &mut self.things[owner].rack else { return };
        if notches != 0.0 {
            own.goal = (own.goal.round() + notches).clamp(0.0, last);
        } else if pushed.abs() < DEAD_ZONE {
            own.goal = own.goal.round().min(last);
        } else {
            let part = (pushed.abs() - DEAD_ZONE) / (1.0 - DEAD_ZONE);
            own.goal = (own.goal + pushed.signum() * part * part * BROWSE_SPEED * seconds).clamp(0.0, last);
        }
    }

    /// The floppy or the magazine that a box or a holder shows.
    pub(super) fn shown_in_box(&self, owner: ThingId) -> Option<ThingId> {
        let at = self.things[owner].rack.as_ref()?.goal.round() as usize;
        self.inside(owner, None).get(at).copied()
    }

    /// Move the lids of the boxes on, and what is in those and in the holders.
    pub(super) fn advance_racks(&mut self, seconds: f32) {
        for owner in self.things.ids().collect::<Vec<_>>() {
            let on_shelf = self.on_shelf(owner);
            let has_landed = self.things[owner].fall.is_none();
            let shuts = self.things[owner].drawer.is_some_and(|(drawer, _)| !self.drawers.get(drawer).is_some_and(|own| own.1));
            if self.packed(owner).is_some() {
                self.advance_packed(owner, seconds, on_shelf || shuts, on_shelf && has_landed);
                continue;
            }
            let Some(own) = &mut self.things[owner].rack else { continue };
            let was = (own.at, own.up);
            if on_shelf || shuts {
                own.goal = 0.0;
            }
            if let Some(disks) = &mut own.disks {
                disks.opens &= !(on_shelf || shuts);
                let step = seconds / LID_TIME;
                disks.lid = (disks.lid + if disks.opens { step } else { -step }).clamp(0.0, 1.0);
                if on_shelf && has_landed {
                    disks.lid = 0.0;
                }
            }
            if own.up == 0.0 && own.disks.is_none() {
                own.at = own.goal;
            }
            let away = own.goal - own.at;
            let step = (away * (1.0 - (-seconds * LEAN_SPEED).exp())).abs().max(LEAN_LEAST * seconds);
            own.at = if away.abs() <= step { own.goal } else { own.at + step * away.signum() };
            let step = seconds / RISE_TIME;
            own.up = (own.up + if std::mem::take(&mut own.rises) { step } else { -step }).clamp(0.0, 1.0);
            if on_shelf && has_landed {
                (own.at, own.up) = (0.0, 0.0);
            }
            if (own.at, own.up) != was {
                let all = self.inside(owner, None);
                let stands = self.stands(owner, &all).0;
                for (i, stand) in all.into_iter().zip(stands) {
                    self.things[i].stand = stand;
                }
            }
        }
    }

    /// See `shelf::free`. What is taken from its place keeps that until it is put elsewhere.
    pub(super) fn free_place(&self, order: &[usize], size: Vec3) -> Option<Vec3> {
        shelf::free(crate::room::shapes(Location::Room), order, size, &self.shelved())
    }

    /// The boxes around what has a place on a shelf.
    fn shelved(&self) -> Vec<Bounds> {
        let own = |thing: &Thing| Some(shelf::around(&thing.shelf?, &thing.object.bounds()));
        self.things.values().iter().filter_map(own).collect()
    }

    /// A place on a shelf for a document.
    fn book_place(&self, thing: ThingId) -> Option<Pose> {
        if let Some(own) = self.things[thing].shelf {
            return Some(own);
        }
        let bounds = self.things[thing].object.bounds();
        let size = bounds.max - bounds.min;
        Some(shelf::book(self.free_place(&shelf::BOOKS, shelf::standing(size))?, size))
    }

    /// Whether it stands in the bookcase, or is on its way there.
    pub(super) fn on_shelf(&self, thing: ThingId) -> bool {
        let Thing { shelf, pose, drawer, inside, carried, .. } = &self.things[thing];
        shelf.is_some() && pose.is_none() && drawer.is_none() && inside.is_none() && !carried
    }

    /// The bookcase is there.
    pub(super) fn has_bookcase(&self) -> bool {
        !self.mixed && self.location.has_desk()
    }

    /// Where a `Thing::shelf` is in the room one is in.
    pub(super) fn shelf_place(&self, at: &Pose) -> Pose {
        shelf::moved(crate::room::shapes(Location::Room), self.shapes, at)
    }

    /// Whether a `Thing::shelf` is on the shelf over the desk, which only the bedroom has.
    fn has_no_shelf(&self, at: &Pose) -> bool {
        self.location == Location::RecRoom && shelf::is_on_wall(crate::room::shapes(Location::Room), at)
    }

    /// Whether it stayed in the bedroom, on the nightstand or on the shelf over the desk.
    pub(super) fn is_elsewhere(&self, thing: ThingId) -> bool {
        let Thing { object, shelf, pose, drawer, inside, carried, home, .. } = &self.things[thing];
        if self.location != Location::RecRoom || !object.is_made() || inside.is_some() || *carried {
            return false;
        }
        if self.on_shelf(thing) {
            return shelf.is_some_and(|at| self.has_no_shelf(&at));
        }
        if let Some(dir) = self.file_dir(thing).filter(|_| home.is_none()) {
            return dir.strip_prefix(&self.local).is_ok_and(|dir| dir.starts_with(places::NIGHT_STAND));
        }
        let night = crate::room::shapes(Location::Room).nightstand;
        let is_over = |at: Vec3| night.is_some_and(|top| at.clamp(top.min, top.max).with_y(at.y) == at);
        let at = pose.zip(self.place).map(|(pose, place)| place.find(pose.at(object.bounds().middle())));
        drawer.is_some_and(|(drawer, _)| drawer >= self.shapes.drawers.len()) || at.is_some_and(is_over)
    }

    /// The holder that a magazine is in, or the box of a floppy.
    pub(super) fn holder_of(&self, thing: ThingId) -> Option<ThingId> {
        self.things[thing].inside.filter(|&owner| self.things[owner].rack.is_some())
    }

    /// Whether what is in the holder is drawn as it is: not in the bookcase, where that is hidden.
    pub(super) fn is_near(&self, owner: ThingId) -> bool {
        self.things[owner].rack.is_some() && (!self.on_shelf(owner) || self.things[owner].fall.is_some())
    }

    /// The box that a floppy is from, also while it is in a drive or in a hand.
    fn box_of(&self, thing: ThingId) -> Option<ThingId> {
        self.holder_of(thing).or(self.things[thing].out_of).filter(|&owner| self.is_box(owner))
    }

    /// All floppies, also those in boxes that were not opened yet.
    pub(super) fn disks(&self) -> impl Iterator<Item = &Disk> {
        let waiting = self.things.ids().filter_map(|i| self.disk_box(i)).flat_map(|own| &own.disks);
        let packed = self.things.ids().filter_map(|i| self.packed(i)).flat_map(Packed::disks);
        self.things.values().iter().filter_map(|thing| thing.media.as_ref()).chain(waiting).chain(packed)
    }

    /// `disk` with a name that neither one in the room nor one of `more` has.
    pub(super) fn named(&self, mut disk: Disk, more: &[Disk]) -> Disk {
        while self.disks().chain(more).any(|other| other.name == disk.name) {
            disk.name.push('-');
        }
        disk
    }

    /// What an emulator gets for the floppy `thing`, with the other disks of its game, and the disk image to read.
    pub(super) fn inserted(&self, thing: ThingId) -> Option<(EmuFile, PathBuf)> {
        let disk = self.things[thing].media.as_ref()?;
        let images = disks::game_images(disk, self.disks());
        Some((disks::with_images(&disk.file, &images), disk.image.clone()))
    }

    /// Whether a thing goes into a holder or a box as that is now.
    fn takes_in(&self, owner: ThingId, thing: ThingId) -> bool {
        let Thing { object, paper, media, home, .. } = &self.things[thing];
        if home.is_some() || self.packed(owner).is_some() {
            return *home == Some(owner) && self.is_unpacked(owner);
        }
        let Some(rack) = &self.things[owner].rack else { return false };
        let Some(model) = self.box_model(owner) else { return paper.is_some() };
        let fits = media.is_some() && object.kind == Some(model.takes);
        let others = self.things.ids().filter(|&i| i != thing && self.box_of(i) == Some(owner)).count();
        fits && self.is_open_box(owner) && rack.waiting == 0 && others < model.room
    }

    fn name(&self, thing: ThingId) -> Option<(String, String)> {
        if let Some(disk) = &self.things[thing].media {
            let number = disk.number.unwrap_or(0);
            return Some(by_number(&format!("{} {number} {}", disk.file.game_info.title, disk.name)));
        }
        let name = self.things[thing].paper.as_ref()?.path.file_name()?;
        Some(by_number(&name.to_string_lossy()))
    }

    fn size(&self, thing: ThingId) -> Vec3 {
        let bounds = self.things[thing].object.bounds();
        bounds.max - bounds.min
    }

    /// The magazines or floppies in a holder, and `more`, by name but for floppies that were added.
    fn inside(&self, owner: ThingId, more: Option<ThingId>) -> Vec<ThingId> {
        let is_in = |&i: &ThingId| self.things[i].inside == Some(owner) || more == Some(i);
        let mut all: Vec<_> = self.things.ids().filter(is_in).collect();
        self.sort(&mut all);
        all
    }

    fn sort(&self, all: &mut [ThingId]) {
        all.sort_by_cached_key(|&i| (self.things[i].order, self.name(i)));
    }

    /// Have `thing` come right before the floppy that a box shows.
    fn move_to_gap(&mut self, owner: ThingId, thing: ThingId) {
        let shown = self.shown_in_box(owner);
        let is_own = |&i: &ThingId| i != thing && self.box_of(i) == Some(owner);
        let mut all: Vec<_> = self.things.ids().filter(is_own).collect();
        self.sort(&mut all);
        let at = all.iter().position(|&i| Some(i) == shown).unwrap_or(all.len());
        all.insert(at, thing);
        for (n, i) in all.into_iter().enumerate() {
            self.things[i].order = n;
        }
    }

    /// Where these magazines stand in a holder, and how thick each is of its own thickness.
    fn stands(&self, owner: ThingId, magazines: &[ThingId]) -> (Vec<Pose>, f32) {
        if let Some(own) = self.packed(owner) {
            let stand = |&i: &ThingId| self.stand_packed(owner, i).unwrap_or(Pose::IDENTITY);
            return (magazines.iter().map(stand).collect(), own.squeeze);
        }
        let Some(rack) = &self.things[owner].rack else { return (Vec::new(), 1.0) };
        if let Some(model) = self.box_model(owner) {
            let count = magazines.len();
            let slot = |i: usize| model.slot(i, count, (rack.at - i as f32).clamp(0.0, 1.0));
            return ((0..count).map(slot).collect(), 1.0);
        }
        let sizes: Vec<_> = magazines.iter().map(|&i| self.size(i)).collect();
        // The stand-ins for the others are beside them.
        let own = if rack.waiting > 0 { magazines.len() as f32 * shelf::STANDIN } else { shelf::ROOM };
        let (mut stands, squeeze) = shelf::stand(&sizes, own.min(shelf::ROOM));
        for (i, (stand, size)) in stands.iter_mut().zip(&sizes).enumerate() {
            let part = (1.0 - (rack.at - i as f32).abs()).max(0.0);
            stand.position.y += eased(rack.up) * part * size.z / 2.0;
        }
        (stands, squeeze)
    }

    /// Where `thing` would stand in a holder, or in a box before the floppy that it shows.
    fn stand_added(&self, owner: ThingId, thing: ThingId) -> Option<Pose> {
        if !self.is_box(owner) {
            return self.stand_in(owner, thing);
        }
        let mut all = self.inside(owner, None);
        let at = (self.things[owner].rack.as_ref()?.goal.round() as usize).min(all.len());
        all.insert(at, thing);
        Some(self.stands(owner, &all).0[at])
    }

    /// Where `thing` would stand in a holder at its own place.
    fn stand_in(&self, owner: ThingId, thing: ThingId) -> Option<Pose> {
        if self.packed(owner).is_some() {
            return self.stand_packed(owner, thing);
        }
        let all = self.inside(owner, Some(thing));
        let at = all.iter().position(|&i| i == thing)?;
        Some(self.stands(owner, &all).0[at])
    }

    /// Have the magazines in a holder close up, or make room.
    pub(super) fn close_up(&mut self, owner: ThingId) {
        let all = self.inside(owner, None);
        let (stands, squeeze) = self.stands(owner, &all);
        for (i, stand) in all.into_iter().zip(stands) {
            self.squeeze(i, squeeze);
            if !self.things[i].stand.is_near(&stand) {
                let from = self.place.map(|place| self.pose(&place, i));
                self.things[i].stand = stand;
                let to = self.place.map(|place| self.rest(&place, i));
                let near = self.is_near(owner);
                self.things[i].fall = from.zip(to).filter(|_| near).map(|(from, to)| Fall::new(from, &to));
            }
        }
    }

    /// Have a document `part` as thick as it is.
    fn squeeze(&mut self, thing: ThingId, part: f32) {
        if let Some(paper) = &mut self.things[thing].paper {
            paper.moved |= paper.squeeze != part;
            paper.squeeze = part;
        }
    }

    /// The holder that `thing` goes into when it is let go at `held`, and where it is shown then.
    pub(super) fn near_holder(&self, place: &Pose, thing: ThingId, held: &Pose) -> Option<(ThingId, Pose)> {
        let middle = held.at(self.things[thing].object.bounds().middle());
        let owners = self.things.ids().filter(|&i| self.is_near(i) && self.is_there(i));
        let is_over = |i: ThingId, owner: &Pose| {
            if self.packed(i).is_some() {
                return self.is_over_packed(i, owner.find(middle));
            }
            let Some(model) = self.box_model(i) else {
                return owner.at(OPENING).distance(middle) < REACH;
            };
            let (at, end) = (owner.find(middle), model.opening);
            at.distance(end.with_z(at.z.clamp(-end.z, end.z))) < model.reach
        };
        owners
            .map(|i| (i, self.pose(place, i)))
            .filter(|(i, owner)| is_over(*i, owner) && self.takes_in(*i, thing))
            .find_map(|(i, owner)| {
                let lifted = if self.packed(i).is_some() { game_boxes::LIFTED } else { LIFTED };
                let lifted = self.box_model(i).map_or(lifted, |model| model.lifted);
                Some((i, over(&owner, &self.stand_added(i, thing)?, lifted)))
            })
    }

    pub(super) fn holder_goal(&self, place: &Pose, thing: ThingId, owner: ThingId) -> Option<Goal> {
        if !self.takes_in(owner, thing) {
            return None;
        }
        let pose = self.pose(place, owner).put(&self.stand_added(owner, thing)?);
        Some(Goal { pose, stack: None, zone: Some((owner, false)), shelf: None, trash: false })
    }

    /// Where `thing` goes when a ray that aims it gets to a holder, or to the bookcase before `other`.
    pub(super) fn library_target(
        &self,
        place: &Pose,
        thing: ThingId,
        hit: Option<(ThingId, f32)>,
        desk: Option<f32>,
        ray: Ray,
    ) -> Option<Goal> {
        let hit = hit.filter(|&(_, distance)| desk.is_none_or(|desk| distance < desk));
        let holder = hit.and_then(|(i, _)| {
            let owner = if self.things[i].rack.is_some() { Some(i) } else { self.holder_of(i) };
            owner.filter(|&owner| self.takes_in(owner, thing))
        });
        if let Some(owner) = holder {
            return self.holder_goal(place, thing, owner);
        }
        let Thing { paper, rack, home, .. } = &self.things[thing];
        if !self.has_bookcase() || home.is_some() || (paper.is_none() && rack.is_none()) {
            return None;
        }
        let own = self.things[thing].shelf;
        if own.is_some_and(|at| self.has_no_shelf(&at)) {
            return None;
        }
        let case = shelf::target(self.shapes, own.as_ref())?;
        let inner = ray.within(place);
        let distance = scene::hit_box(case.min, case.max, 0.0, inner)? * place.scale;
        // What stands on the shelves is behind its front.
        let hidden = hit.is_some_and(|(i, hit)| hit < distance && !self.on_shelf(i));
        if hidden || desk.is_some_and(|desk| desk < distance) || distance > PLACE_REACH {
            return None;
        }
        let shelf = self.book_place(thing)?;
        Some(Goal { pose: place.put(&self.shelf_place(&shelf)), stack: None, zone: None, shelf: Some(shelf), trash: false })
    }

    /// Take a magazine out of its holder, to where it is now.
    pub(super) fn take_out(&mut self, place: &Pose, thing: ThingId) {
        let Some(owner) = self.holder_of(thing) else { return };
        self.things[thing].pose = Some(self.pose(place, thing));
        self.things[thing].inside = None;
        self.things[thing].out_of = Some(owner);
        self.squeeze(thing, 1.0);
        if let Some(rack) = &mut self.things[owner].rack {
            rack.up = 0.0;
        }
        self.close_up(owner);
    }

    /// Whether a floppy is in a drive or the emulator has it: that has the files by their paths.
    pub(super) fn is_in_use(&self, thing: ThingId) -> bool {
        let Thing { inside, media, .. } = &self.things[thing];
        let running = self.running.as_ref().map(disks::images).unwrap_or_default();
        let runs = media.as_ref().is_some_and(|disk| running.contains(&disk.image));
        runs || inside.is_some() && self.holder_of(thing).is_none()
    }

    /// Have the files of a floppy in `dir`, once it is not in use.
    fn move_disk(&mut self, thing: ThingId, dir: &Path) -> Result<()> {
        let disk = self.things[thing].media.as_ref().context("no floppy")?;
        self.moves.retain(|(name, _)| *name != disk.name);
        if self.is_in_use(thing) {
            self.moves.push((disk.name.clone(), dir.to_owned()));
        } else {
            self.things[thing].media = Some(disks::move_to(disk, dir)?);
        }
        Ok(())
    }

    /// Move the floppies that are no longer in use.
    fn move_waiting(&mut self) {
        for (name, dir) in self.moves.clone() {
            let is_it = |thing: &Thing| thing.media.as_ref().is_some_and(|disk| disk.name == name);
            let Some(thing) = self.things.find(is_it) else {
                self.moves.retain(|(own, _)| *own != name);
                continue;
            };
            if !self.is_in_use(thing)
                && let Err(e) = self.move_disk(thing, &dir)
            {
                self.failed = Some(format!("{e:#}"));
            }
        }
    }

    /// Have the file of `thing` in `dir`, if it has one.
    fn move_file(&mut self, thing: ThingId, dir: &Path) -> bool {
        if self.things[thing].home.is_some() {
            return true;
        }
        if self.things[thing].media.is_some() {
            let moved = self.move_disk(thing, dir);
            self.failed = moved.as_ref().err().map(|e| format!("{e:#}")).or(self.failed.take());
            return moved.is_ok();
        }
        let Some(paper) = &mut self.things[thing].paper else { return true };
        match places::move_to(&paper.path, dir) {
            Ok(path) => {
                paper.path = path;
                true
            }
            Err(e) => {
                self.failed = Some(format!("{e:#}"));
                false
            }
        }
    }

    /// Have the floppies that are from a box, but lie elsewhere, in that again.
    pub(super) fn fill_boxes(&mut self) {
        for i in self.things.ids().collect::<Vec<_>>() {
            let Thing { inside: None, carried: false, .. } = self.things[i] else { continue };
            if let Some(owner) = self.box_of(i).or(self.things[i].home) {
                let own = &mut self.things[i];
                (own.inside, own.out_of, own.pose, own.drawer) = (Some(owner), None, None, None);
                self.close_up(owner);
                self.things[i].fall = None;
            }
        }
    }

    /// Put a document or a floppy that was carried into a holder, or back when that fails. A floppy that
    /// `returns` gets its own place in the box.
    pub(super) fn put_in(&mut self, place: &Pose, owner: ThingId, thing: ThingId, home: Pose, returns: bool) {
        let Some(dir) = self.things[owner].rack.as_ref().map(|rack| rack.dir.clone()) else { return };
        let is_back = self.things[thing].out_of == Some(owner);
        if !is_back && !self.move_file(thing, &dir) {
            return self.go_home(place, thing, home);
        }
        if self.is_box(owner) && !returns {
            self.move_to_gap(owner, thing);
        }
        let from = self.pose(place, thing);
        let own = &mut self.things[thing];
        (own.inside, own.out_of, own.shelf, own.pose) = (Some(owner), None, None, None);
        self.close_up(owner);
        self.show_in_box(owner, thing);
        self.things[thing].fall = Some(Fall::new(from, &self.rest(place, thing)));
    }

    /// Put a document or a holder at its place in the bookcase, `at`, or back when that fails.
    pub(super) fn put_on_shelf(&mut self, place: &Pose, thing: ThingId, at: Pose, home: Pose) {
        if !self.move_file(thing, &places::book_case(&self.local)) {
            return self.go_home(place, thing, home);
        }
        let from = self.pose(place, thing);
        let own = &mut self.things[thing];
        (own.shelf, own.out_of, own.pose) = (Some(at), None, None);
        self.things[thing].fall = Some(Fall::new(from, &self.rest(place, thing)));
    }

    /// Where the files of `thing` are, or will be, if it lies by itself.
    pub(super) fn file_place(&self, thing: ThingId) -> Option<Place> {
        Place::of(&self.local, self.file_dir(thing)?)
    }

    fn file_dir(&self, thing: ThingId) -> Option<&Path> {
        let Thing { media, paper, .. } = &self.things[thing];
        let waiting = media.as_ref().and_then(|disk| self.moves.iter().find(|(name, _)| *name == disk.name));
        let file = media.as_ref().map(|disk| &disk.image).or(paper.as_ref().map(|paper| &paper.path))?;
        waiting.map(|(_, dir)| dir.as_path()).or(file.parent())
    }

    /// The place that `thing` lies on, or would at `at`.
    pub(super) fn place_at(&self, place: &Pose, thing: ThingId, at: &Pose) -> Place {
        let ground = self.ground_under(place, thing, at);
        let night = self.shapes.nightstand;
        let is_night = night.zip(ground.space).is_some_and(|(night, space)| night.min == space.min);
        match ground.drawer {
            Some(drawer) => Place::Drawer(drawer),
            None if is_night => Place::NightStand,
            None => Place::Desk,
        }
    }

    /// Have the files of `thing` where it is to lie at `at`. False if they cannot go there.
    pub(super) fn move_to_place(&mut self, place: &Pose, thing: ThingId, at: &Pose) -> bool {
        let own = &self.things[thing];
        if own.home.is_some() || own.media.is_none() && own.paper.is_none() {
            return true;
        }
        // Elsewhere there is only the desk.
        if !self.has_bookcase() && self.file_place(thing).is_some() {
            return true;
        }
        let dir = self.place_at(place, thing, at).dir(&self.local);
        let moved = self.move_file(thing, &dir);
        if moved {
            (self.things[thing].shelf, self.things[thing].out_of) = (None, None);
        }
        moved
    }

    /// Have the files of what has landed where it lies now.
    pub(super) fn follow_file(&mut self, place: &Pose, thing: ThingId) {
        if self.file_place(thing).is_some() {
            self.move_to_place(place, thing, &self.rest(place, thing));
        }
    }

    /// Have the files of `thing` on the desk.
    pub(super) fn move_to_desk(&mut self, thing: ThingId) {
        self.move_file(thing, &Place::Desk.dir(&self.local));
    }

    /// Have `thing`, if it lies by itself, on the place where its files are, or in the drawer it starts in.
    pub(super) fn settle(&mut self, thing: ThingId) {
        let has_start = self.start_drawer(thing).is_some();
        let own = self.file_place(thing).or_else(|| self.start_drawer(thing));
        let Some((place, own)) = self.place.zip(own).filter(|_| self.has_bookcase()) else { return };
        let Thing { inside, carried, object, .. } = &self.things[thing];
        let start = object.start();
        if inside.is_some() || *carried || !self.is_loose(thing) || self.is_elsewhere(thing) {
            return;
        }
        let lies = match self.drawer_of(thing) {
            Some(drawer) => Place::Drawer(drawer),
            None => self.place_at(&place, thing, &self.rest(&place, thing)),
        };
        if lies == own {
            return;
        }
        let bounds = object.bounds();
        let shapes = self.shapes;
        // Others are found only in a drawer that is out.
        let mut drawers = vec![(0.0, false); shapes.drawers.len()];
        let space = match own {
            Place::Desk => None,
            Place::NightStand => shapes.nightstand.map(|top| Bounds { min: top.min.with_y(top.max.y), ..top }),
            Place::Drawer(i) => shapes.drawers.get(i).map(|own| {
                drawers[i] = (1.0, true);
                Bounds { min: own.inside.min + own.slide, max: own.inside.max + own.slide }
            }),
        };
        self.things[thing].drawer = None;
        let has_landed = space.is_some_and(|space| {
            let half = (bounds.max - bounds.min) / 2.0;
            let mut middle = space.middle().with_y(space.min.y + half.y);
            if has_start {
                // In the front corner, with room for a document beside it.
                (middle.x, middle.z) = (space.min.x + half.x, space.max.z - half.z);
            }
            let position = middle - start.rotation * bounds.middle();
            self.things[thing].pose = Some(place.put(&Pose { position, ..start }));
            let was = std::mem::replace(&mut self.drawers, drawers);
            let has_landed = self.land(&place, thing);
            self.drawers = was;
            has_landed
        });
        if !has_landed {
            if own != Place::Desk {
                tracing::warn!("no room for {} in {own:?}", self.things[thing].object.id);
            }
            self.things[thing].pose = None;
            self.land(&place, thing);
        }
        self.things[thing].fall = None;
    }

    /// Have what was carried go back to where it was taken, at `home`, but a holder to its shelf.
    pub(super) fn go_home(&mut self, place: &Pose, thing: ThingId, home: Pose) {
        if let Some(owner) = self.things[thing].out_of {
            self.put_in(place, owner, thing, home, true);
        } else if self.things[thing].shelf.is_some_and(|at| !self.has_no_shelf(&at)) {
            let from = self.pose(place, thing);
            self.things[thing].pose = None;
            self.things[thing].fall = Some(Fall::new(from, &self.rest(place, thing)));
        } else {
            self.send(place, thing, home);
        }
    }

    /// Where what is moved, but no document, gets when it is let go at `held` to go back to `home`.
    /// `None` for a floppy that is thrown away there.
    pub(super) fn home_goal(&self, place: &Pose, thing: ThingId, held: &Pose, home: &Pose) -> Option<Pose> {
        if self.is_thrown(place, thing, held) {
            return None;
        }
        let own = &self.things[thing];
        if let Some(owner) = own.out_of {
            return Some(self.pose(place, owner).put(&self.stand_in(owner, thing)?));
        }
        if let Some(shelf) = own.shelf.filter(|at| !self.has_no_shelf(at)) {
            return Some(place.put(&self.shelf_place(&shelf)));
        }
        let start = place.put(&own.object.start());
        let spot = |from: &Pose| {
            let over = self.is_over(place, thing, from);
            let (_, at) = over.then(|| self.spot(place, thing, from)).flatten()?;
            Some(place.put(&at))
        };
        spot(home).or_else(|| spot(&start)).or(Some(start))
    }

    /// Where a document that got ready is: in its holder, on a shelf or on the desk.
    pub(super) fn find_place(&mut self, thing: ThingId) -> Result<()> {
        let Some(paper) = &self.things[thing].paper else { return Ok(()) };
        let dir = paper.path.parent().map(Path::to_owned);
        let is_own = |own: &Thing| own.rack.as_ref().is_some_and(|rack| Some(&rack.dir) == dir.as_ref());
        if let Some(owner) = self.things.find(is_own) {
            self.things[thing].inside = Some(owner);
            self.close_up(owner);
            self.things[thing].fall = None;
        } else if dir == Some(places::book_case(&self.local)) {
            self.things[thing].shelf = Some(self.book_place(thing).context("no room in the bookcase")?);
        }
        Ok(())
    }

    /// Open the magazines of the holders that were taken from the bookcase, and have all drawn as they are.
    pub(super) fn update_library(&mut self, xr: &Device) {
        self.move_waiting();
        self.add_packages(xr);
        for owner in self.things.ids().collect::<Vec<_>>() {
            if self.is_box(owner) {
                self.update_box(xr, owner);
                continue;
            }
            if self.packed(owner).is_some() {
                self.update_packed(xr, owner);
                continue;
            }
            let near = self.is_near(owner) && self.is_there(owner);
            let Some(rack) = &mut self.things[owner].rack else { continue };
            if near && rack.waiting > 0 && rack.coming.is_none() {
                let mut files = documents::files(&rack.dir);
                let there: Vec<_> = self.things.values().iter().filter_map(|thing| thing.paper.as_ref()).collect();
                files.retain(|file| there.iter().all(|paper| paper.path != *file));
                let waiting = files.len();
                let coming = Some(documents::load(&self.local, files, true, book::thickness));
                let rack = self.things[owner].rack.as_mut().expect("as above");
                (rack.waiting, rack.coming) = (waiting, coming);
            }
            let rack = self.things[owner].rack.as_mut().expect("as above");
            match rack.coming.as_ref().map(|coming| coming.try_recv()) {
                Some(Ok(document)) => {
                    rack.waiting = rack.waiting.saturating_sub(1);
                    let path = document.path.clone();
                    if let Err(e) = self.add_document(xr, document) {
                        tracing::warn!("{}: {e:#}", path.display());
                    }
                }
                Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                    // Those that are left could not be opened.
                    (rack.waiting, rack.coming) = (0, None);
                    self.close_up(owner);
                }
                _ => {}
            }
            let waiting = self.things[owner].rack.as_ref().map_or(0, |rack| rack.waiting);
            let mut there = self.inside(owner, None);
            there.retain(|&i| near || self.things[i].fall.is_none());
            let there = there.len();
            let drawn = if near { there..there + waiting } else { 0..there + waiting };
            self.renderer.set_rack(owner, near, drawn);
        }
        for thing in self.things.ids().collect::<Vec<_>>() {
            self.renderer.set_there(thing, self.is_there(thing));
        }
    }

    /// Whether the floppies in a box are drawn themselves, all of them being there.
    pub(super) fn is_filled(&self, owner: ThingId) -> bool {
        self.disk_box(owner).is_none_or(|own| own.disks.is_empty())
    }

    /// Make the floppies of a box that was taken from the bookcase, and have it drawn as it is.
    fn update_box(&mut self, xr: &Device, owner: ThingId) {
        let near = self.is_near(owner) && self.is_there(owner);
        let Some(own) = self.disk_box_mut(owner) else { return };
        if near && !own.disks.is_empty() && own.coming.is_none() {
            let (sender, coming) = std::sync::mpsc::channel();
            let disks = own.disks.clone();
            std::thread::spawn(move || disks.iter().try_for_each(|disk| sender.send(Made::of(disk))));
            own.coming = Some(coming);
        }
        let made = own.coming.as_ref().map(|coming| coming.try_recv());
        if let Some(Ok(made)) = made {
            let disk = own.disks.remove(0);
            if let Err(e) = made.and_then(|made| self.add_to_box(xr, owner, &made)) {
                tracing::warn!("{}: {e:#}", disk.base);
            }
        } else if let Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) = made {
            (own.disks, own.coming) = (Vec::new(), None);
        }
        if let Some(rack) = &mut self.things[owner].rack {
            rack.waiting = rack.disks.as_ref().map_or(0, |own| own.disks.len());
        }
        let all = self.inside(owner, None).len() + self.things[owner].rack.as_ref().map_or(0, |rack| rack.waiting);
        self.renderer.set_rack(owner, near, 0..if near && self.is_filled(owner) { 0 } else { all });
        if let Some(own) = self.disk_box_mut(owner).filter(|own| own.drawn != own.lid) {
            own.drawn = own.lid;
            let turn = shelf::lid(own.lid);
            for node in ["Lid", "Lid_Clear", "Label"] {
                self.renderer.turn_part(&xr.queue, owner, node, turn);
            }
        }
    }

    fn add_to_box(&mut self, xr: &Device, owner: ThingId, made: &Made) -> Result<()> {
        let thing = self.add(xr, made)?;
        self.things[thing].inside = Some(owner);
        self.close_up(owner);
        self.things[thing].fall = None;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn waiting(&self, owner: ThingId) -> usize {
        self.things[owner].rack.as_ref().map_or(0, |rack| rack.waiting)
    }
}
