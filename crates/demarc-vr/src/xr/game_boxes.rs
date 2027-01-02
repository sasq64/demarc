//! The boxes of games: opening them, and what is in them, which always goes back there. Its files stay where they are.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::*;
use crate::documents::Picture;
use crate::documents::art::{Art, Content, Package, Regions};
use crate::game_box::{GameBox, Item, Slot, UPRIGHT};
use crate::prop::Prop;
use crate::shelf;

/// How far over a box, and beside it, something goes in, and how far out it is shown then.
const OVER: f32 = 0.15;
const BESIDE: f32 = 0.03;
pub(super) const LIFTED: f32 = 0.05;

/// What a magazine holder does not have.
pub(super) struct Packed {
    model: GameBox,
    regions: Regions,
    /// How far it is open, and was when that was last drawn, of 1, and how far it can be.
    pub(super) way: f32,
    drawn: f32,
    most: f32,
    opens: bool,
    /// What is not there yet, but for what is on its way.
    contents: Vec<Content>,
    coming: Option<Receiver<Result<Loaded>>>,
    slots: Vec<(ThingId, Slot)>,
    /// How thick documents are in it, of their own thickness.
    pub(super) squeeze: f32,
}

enum Loaded {
    Document(Document),
    Disk(Made),
    Prop(String, Prop),
}

impl Loaded {
    fn of(content: Content, local: &std::path::Path) -> Result<Self> {
        Ok(match content {
            Content::Document(path) => {
                let name = path.display().to_string();
                let document = documents::load(local, vec![path], false, book::thickness).recv();
                Self::Document(document.with_context(|| format!("{name} cannot be read"))?)
            }
            Content::Disk(disk) => Self::Disk(Made::of(&disk).with_context(|| disk.base.clone())?),
            Content::Prop(path) => {
                let id = format!("{}-prop-{:08x}", Object::MADE, crc32fast::hash(path.as_os_str().as_encoded_bytes()));
                Self::Prop(id, Prop::open(&path).with_context(|| path.display().to_string())?)
            }
        })
    }
}

impl Packed {
    pub(super) fn disks(&self) -> impl Iterator<Item = &Disk> {
        self.contents.iter().filter_map(|content| match content {
            Content::Disk(disk) => Some(&**disk),
            _ => None,
        })
    }

    fn is_loading(&self) -> bool {
        !self.contents.is_empty() || self.coming.is_some()
    }
}

/// The boxes in `dir` with what is printed on them, as they get ready.
pub(super) fn packages(dir: PathBuf) -> Receiver<(Package, Art)> {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        for package in documents::library::packages(&dir) {
            let art = package.art();
            if sender.send((package, art)).is_err() {
                return;
            }
        }
    });
    receiver
}

impl Room {
    pub(super) fn packed(&self, thing: ThingId) -> Option<&Packed> {
        self.things[thing].rack.as_ref()?.packed.as_ref()
    }

    fn packed_mut(&mut self, thing: ThingId) -> Option<&mut Packed> {
        self.things[thing].rack.as_mut()?.packed.as_mut()
    }

    /// Put one that got ready in the bookcase, or where it was left.
    pub(super) fn add_packages(&mut self, xr: &Device) {
        // One in a frame, as the pictures are large.
        if let Ok((package, art)) = self.packages.try_recv()
            && let Err(e) = self.add_package(xr, &package, art)
        {
            tracing::warn!("{}: {e:#}", package.dir.display());
        }
    }

    fn add_package(&mut self, xr: &Device, package: &Package, art: Art) -> Result<()> {
        let model = GameBox::new(package.kind, package.size, package.margins);
        let at = self.free_place(&shelf::BOXES, shelf::standing(model.size())).context("no room in the bookcase")?;
        let at = model.standing(&shelf::book(at, model.size()));
        let name = crate::places::hash(&crate::places::book_case(&self.local), &package.dir);
        let id = format!("{}-game-{name:08x}", Object::MADE);
        let object: &'static Object = Box::leak(Box::new(Object::game_box(id, model.bounds())));
        let Art { picture, regions } = art;
        let mut disks: Vec<Disk> = Vec::new();
        let contents = package.contents().into_iter().map(|content| match content {
            Content::Disk(disk) => {
                let disk = self.named(*disk, &disks);
                disks.push(disk.clone());
                Content::Disk(Box::new(disk))
            }
            other => other,
        });
        let contents: Vec<_> = contents.collect();
        let shape = model.shape(0.0, &regions);
        let thing = self.things.new_id();
        self.renderer.add_shape(xr, thing, object, &shape, &picture, false)?;
        let waiting = contents.len();
        let packed = Packed {
            model,
            regions,
            way: 0.0,
            drawn: 0.0,
            most: 1.0,
            opens: false,
            contents,
            coming: None,
            slots: Vec::new(),
            squeeze: 1.0,
        };
        let mut rack = Rack::new(package.dir.clone(), waiting, None);
        rack.packed = Some(packed);
        self.things.insert(thing, Thing { shelf: Some(at), rack: Some(rack), ..Thing::new(object) });
        // Else `first_place` does it.
        if let Some(head) = self.head.filter(|_| self.place.is_some())
            && let Some(file) = self.thing_file(&self.things[thing])
            && let Some(saved) = std::fs::read(file).ok().and_then(|file| read_place(&file, head.position))
        {
            self.restore(thing, Some(saved));
            if self.things[thing].drawer.is_none() {
                self.slip_in(thing);
            }
            self.things[thing].fall = None;
        }
        Ok(())
    }

    /// Whether nothing in it is seen.
    pub(super) fn is_shut(&self, owner: ThingId) -> bool {
        self.packed(owner).is_some_and(|own| own.way == 0.0)
    }

    /// Whether it is as far open as it gets.
    pub(super) fn is_unpacked(&self, owner: ThingId) -> bool {
        self.packed(owner).is_some_and(|own| own.opens && own.way == own.most)
    }

    pub(super) fn opens(&self, owner: ThingId) -> bool {
        self.packed(owner).is_some_and(|own| own.opens)
    }

    /// The box that a click on `thing` opens or shuts: itself, or the game's that it is in.
    pub(super) fn opened_by(&self, thing: ThingId) -> Option<ThingId> {
        let is_one = |i: &ThingId| self.packed(*i).is_some();
        let owner = self.holder_of(thing).filter(is_one);
        owner.or(Some(thing).filter(|i| self.is_box(*i) || is_one(i))).filter(|&i| !self.on_shelf(i) && !self.is_covered(i))
    }

    pub(super) fn turn_cover(&mut self, owner: ThingId) {
        if let Some(own) = self.packed_mut(owner) {
            own.opens ^= true;
        }
    }

    /// Less than 1 for a cover that something is in the way of.
    fn most_open(&self, owner: ThingId) -> f32 {
        let beside = self.packed(owner).and_then(|own| own.model.beside());
        let Some((beside, place)) = beside.zip(self.place).filter(|_| !self.things[owner].carried) else { return 1.0 };
        let drawer = self.drawer_of(owner);
        let own = self.footprint(&place, owner);
        let beside = Footprint::new(&self.rest(&place, owner).within(&place), &beside);
        let mut others = self.things.ids().filter(|&i| i != owner && self.is_solid(i) && self.drawer_of(i) == drawer);
        let is_lamp = !self.mixed && beside.overlaps(&Footprint::new(&Pose::IDENTITY, &self.shapes.lamp_foot));
        let is_on = !self.stack(&place, own.center, drawer, owner).is_empty();
        let is_blocked = drawer.is_some() || is_on || is_lamp || others.any(|i| beside.overlaps(&self.footprint(&place, i)));
        if is_blocked { UPRIGHT } else { 1.0 }
    }

    /// How far along a ray, in its own frame, a box is.
    pub(super) fn hit_packed(&self, owner: ThingId, ray: Ray) -> Option<f32> {
        let own = self.packed(owner)?;
        own.model.hit(own.way, ray)
    }

    /// Whether what has its middle at `at`, in the frame of the box, goes in.
    pub(super) fn is_over_packed(&self, owner: ThingId, at: Vec3) -> bool {
        let Bounds { min, max } = self.things[owner].object.bounds();
        at.cmpge(min - BESIDE).all() && at.cmple(max + Vec3::new(BESIDE, OVER, BESIDE)).all()
    }

    /// Where `thing` is in its box now.
    pub(super) fn stand_packed(&self, owner: ThingId, thing: ThingId) -> Option<Pose> {
        let own = self.packed(owner)?;
        let (_, slot) = own.slots.iter().find(|(i, _)| *i == thing)?;
        Some(own.model.held(slot, own.way))
    }

    /// Open or shut it further. It is shut where it `has_to` be.
    pub(super) fn advance_packed(&mut self, owner: ThingId, seconds: f32, has_to: bool, at_once: bool) {
        let most = self.most_open(owner);
        let Some(own) = self.packed_mut(owner) else { return };
        own.most = most;
        own.opens &= !has_to;
        let goal = if own.opens && !own.is_loading() { own.most } else { 0.0 };
        let step = seconds / own.model.time();
        let was = own.way;
        own.way = if at_once { 0.0 } else { was + (goal - was).clamp(-step, step) };
        if own.way != was {
            self.stand_all(owner);
        }
    }

    fn stand_all(&mut self, owner: ThingId) {
        for i in self.things.ids().collect::<Vec<_>>() {
            if self.things[i].inside == Some(owner)
                && let Some(stand) = self.stand_packed(owner, i)
            {
                self.things[i].stand = stand;
            }
        }
    }

    /// Get what is in a box that was taken from the bookcase, and have it drawn as it is.
    pub(super) fn update_packed(&mut self, xr: &Device, owner: ThingId) {
        let near = self.is_near(owner) && self.is_there(owner);
        let local = self.local.clone();
        let Some(own) = self.packed_mut(owner) else { return };
        if near && !own.contents.is_empty() && own.coming.is_none() {
            let (sender, coming) = channel();
            let contents = own.contents.clone();
            std::thread::spawn(move || {
                contents.into_iter().try_for_each(|content| sender.send(Loaded::of(content, &local)))
            });
            own.coming = Some(coming);
        }
        match own.coming.as_ref().map(|coming| coming.try_recv()) {
            Some(Ok(loaded)) => {
                own.contents.remove(0);
                let waiting = own.contents.len();
                if let Err(e) = loaded.and_then(|loaded| self.add_content(xr, owner, loaded)) {
                    tracing::warn!("{e:#}");
                }
                if let Some(rack) = &mut self.things[owner].rack {
                    rack.waiting = waiting;
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                own.coming = None;
                own.contents.clear();
                self.pack(owner);
            }
            _ => {}
        }
        if let Some(own) = self.things[owner].rack.as_mut().and_then(|rack| rack.packed.as_mut())
            && own.drawn != own.way
        {
            own.drawn = own.way;
            self.renderer.reshape(&xr.queue, owner, &own.model.shape(own.way, &own.regions));
        }
    }

    fn add_content(&mut self, xr: &Device, owner: ThingId, loaded: Loaded) -> Result<()> {
        let thing = match loaded {
            Loaded::Document(document) => {
                self.add_document(xr, document)?;
                self.things.ids().next_back().context("just added")?
            }
            Loaded::Disk(made) => self.add(xr, &made)?,
            Loaded::Prop(id, prop) => self.add_prop(xr, id, &prop)?,
        };
        let own = &mut self.things[thing];
        (own.inside, own.home, own.pose, own.fall) = (Some(owner), Some(owner), None, None);
        if let Some(own) = self.packed_mut(owner) {
            own.slots.push((thing, Slot::default()));
        }
        Ok(())
    }

    fn add_prop(&mut self, xr: &Device, id: String, Prop { shape, picture, bounds }: &Prop) -> Result<ThingId> {
        let Bounds { min, max } = *bounds;
        let object: &'static Object =
            Box::leak(Box::new(Object::made(id, Kind::Prop, DOCUMENTS, Quat::IDENTITY, min, max)));
        let thing = self.things.new_id();
        let picture: &Picture = picture;
        self.renderer.add_shape(xr, thing, object, shape, picture, false)?;
        self.things.insert(thing, Thing::new(object));
        Ok(thing)
    }

    /// Give all that is there its place in the box.
    fn pack(&mut self, owner: ThingId) {
        let Some(own) = self.packed(owner) else { return };
        let all: Vec<_> = own.slots.iter().map(|(thing, _)| *thing).collect();
        let items = all.iter().map(|&i| {
            let object = self.things[i].object;
            Item { bounds: object.bounds(), turn: object.start().rotation }
        });
        let (slots, squeeze) = own.model.slots(&items.collect::<Vec<_>>());
        if let Some(own) = self.packed_mut(owner) {
            (own.slots, own.squeeze) = (all.into_iter().zip(slots).collect(), squeeze);
        }
        self.close_up(owner);
        self.stand_all(owner);
    }
}
