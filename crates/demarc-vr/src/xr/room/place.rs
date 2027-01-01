//! Where things lie: on each other, in the drawers and on the desktop, and how they fall.

use super::*;

/// How far under the desk's top a floppy is let go to be thrown away.
const THROWN: f32 = 0.3;
/// How far over the mouth of the bin a hand lets go for it to fall in.
const BIN_REACH: f32 = 0.3;
/// Seconds a drawer takes to slide out.
const DRAWER_TIME: f32 = 0.5;

/// A share of a way, slow at both ends.
pub(in crate::xr) fn eased(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

/// How far something may stick out over the edge of the desk or a desktop, and on the desk how
/// much of its half.
const OVERHANG: f32 = 0.05;
const OVERHANG_PART: f32 = 0.8;

/// How far something may be under the floor of a drawer and still not be in the one below.
const SUNK: f32 = 0.03;

/// How far apart the middles of what is in one stack may be.
const STACKED: f32 = 0.005;
/// How far beside a desktop the middle of a monitor may be, and in the real room how far over or
/// under its top, to stand on it.
const TOP_MARGIN: f32 = 0.02;
const TOP_REACH: f32 = 0.15;

/// What things are put down on.
#[derive(Clone, Copy)]
pub(in crate::xr) struct Ground {
    /// Which of `Shapes::drawers`, or the desk or the nightstand.
    pub(in crate::xr) drawer: Option<usize>,
    /// The space in the drawer, or the top. The real room's desk has no end.
    pub(in crate::xr) space: Option<Bounds>,
    pub(in crate::xr) height: f32,
}

impl Ground {
    pub(in crate::xr) const ENDLESS: Self = Self { drawer: None, space: None, height: scene::DESK };

    pub(in crate::xr) fn top(top: Bounds) -> Self {
        Self { drawer: None, space: Some(top), height: top.max.y }
    }
}

impl Room {
    /// Whether it is neither in the bookcase nor in a holder.
    pub(in crate::xr) fn is_loose(&self, thing: ThingId) -> bool {
        self.things[thing].shelf.is_none() && self.holder_of(thing).is_none()
    }

    /// Put the floppies that Create made of the release `id` where they started, but for one in a drive.
    /// Whether that is all of them.
    pub(in crate::xr) fn bring_back(&mut self, id: &str) -> bool {
        let is_own = |thing: &Thing| {
            thing.inside.is_none() && thing.home.is_none() && thing.media.as_ref().is_some_and(|disk| disk.id == id)
        };
        let own: Vec<_> = self.things.ids()
            .filter(|&i| is_own(&self.things[i]))
            .collect();
        for &thing in &own {
            self.things[thing].pose = None;
        }
        self.fill_boxes();
        for thing in own {
            if self.things[thing].inside.is_none() {
                self.move_to_desk(thing);
                self.reset(thing);
            }
        }
        self.save_places();
        let there: Vec<_> = self.disks().filter(|disk| disk.id == id).collect();
        there
            .first()
            .is_some_and(|disk| there.len() >= disk.count as usize)
    }

    /// Whether it lies where others may not, or on a stack.
    pub(in crate::xr) fn is_solid(&self, thing: ThingId) -> bool {
        let Thing {
            object,
            inside,
            carried,
            on,
            ..
        } = &self.things[thing];
        object.rests
            && on.is_none()
            && self.is_there(thing)
            && inside.is_none()
            && !carried
            && !self.on_shelf(thing)
    }

    /// The thing whose latch has let go of `thing`, while that is still at its mouth.
    pub(in crate::xr) fn mouth_of(&self, place: &Pose, thing: ThingId) -> Option<ThingId> {
        let at = self.rest(place, thing);
        let kind = self.things[thing].object.kind;
        self.things.ids()
            .filter(|&owner| self.is_there(owner))
            .find(|&owner| {
                let zone = self.things[owner].object.zone.as_ref();
                zone.filter(|zone| Some(zone.takes) == kind)
                    .is_some_and(|zone| {
                        let owner = self.rest(place, owner);
                        [false, true]
                            .iter()
                            .any(|&flipped| zone.pose(&owner, 0.0, flipped).is_near(&at))
                    })
            })
    }

    /// Let `thing` fall from where it is. Outside the desk it goes back to where it starts, but a
    /// floppy is gone, with `destroy`.
    pub(in crate::xr) fn let_go(&mut self, thing: ThingId, destroy: bool) {
        let Some(place) = self.place else { return };
        let object = self.things[thing].object;
        if !object.rests || (self.mixed && object.role == Role::Screen) {
            return;
        }
        let over = self.is_over_desk(&place, thing);
        if over && self.land(&place, thing) {
            return;
        }
        if !over && destroy && object.is_medium() && self.things[thing].home.is_none() {
            self.destroy(thing);
        } else {
            self.reset(thing);
        }
    }

    fn is_over_desk(&self, place: &Pose, thing: ThingId) -> bool {
        self.is_over(place, thing, &self.rest(place, thing))
    }

    /// Whether `thing` is over the desk when it is at `at`.
    pub(in crate::xr) fn is_over(&self, place: &Pose, thing: ThingId, at: &Pose) -> bool {
        let middle = at.at(self.things[thing].object.bounds().middle());
        self.ground(place.find(middle)).is_some()
    }

    /// How far out a drawer is drawn, from 0 to 1.
    pub(in crate::xr) fn way_out(&self, drawer: usize) -> f32 {
        self.drawers.get(drawer).map_or(0.0, |&(out, _)| eased(out))
    }

    /// Where the space in a drawer is, if it is all the way out.
    pub(in crate::xr) fn drawer_space(&self, drawer: usize) -> Option<Bounds> {
        let own = &self.shapes.drawers[drawer];
        let is_out = !self.mixed && self.drawers.get(drawer) == Some(&(1.0, true));
        is_out.then(|| Bounds { min: own.inside.min + own.slide, max: own.inside.max + own.slide })
    }

    pub(in crate::xr) fn open_drawers(&self) -> impl Iterator<Item = Ground> {
        (0..self.shapes.drawers.len()).filter_map(|i| {
            let space = self.drawer_space(i)?;
            Some(Ground { drawer: Some(i), space: Some(space), height: space.min.y })
        })
    }

    /// What is let go at `at`, as the scene has it, falls on that.
    pub(in crate::xr) fn ground(&self, at: Vec3) -> Option<Ground> {
        if self.mixed {
            return Some(Ground::ENDLESS);
        }
        let top = self.shapes.top_under(at);
        if let Some(top) = top.filter(|top| at.y >= top.min.y) {
            return Some(Ground::top(top));
        }
        let is_over = |own: &Ground| {
            own.space.is_some_and(|space| {
                let (low, high) = (space.min.with_y(own.height - scene::DEEP), space.max.with_y(f32::MAX));
                at.cmpge(low).all() && at.cmple(high).all()
            })
        };
        // The highest one under it, else the lowest that it is in.
        let order = |own: &Ground| {
            let is_under = at.y > own.height - SUNK;
            (is_under, if is_under { own.height } else { -own.height })
        };
        let drawers = self.open_drawers().filter(is_over);
        let drawer = drawers.max_by(|a, b| order(a).partial_cmp(&order(b)).expect("no NaN"));
        drawer.or(top.map(Ground::top))
    }

    pub(in crate::xr) fn ground_under(&self, place: &Pose, thing: ThingId, at: &Pose) -> Ground {
        let middle = at.at(self.things[thing].object.bounds().middle());
        self.ground(place.find(middle)).unwrap_or(Ground::ENDLESS)
    }

    /// Put `thing` where it starts, or beside what is there now, but one with files where those are.
    pub(in crate::xr) fn reset(&mut self, thing: ThingId) {
        self.things[thing].pose = None;
        self.things[thing].drawer = None;
        self.things[thing].on = None;
        self.things[thing].fall = None;
        if let Some(place) = self.place
            && self.start_drawer(thing).is_none()
            && self.is_over_desk(&place, thing)
        {
            self.land(&place, thing);
            self.things[thing].fall = None;
        }
        self.settle(thing);
    }

    /// The drawer that `thing` starts in, if it was not put anywhere.
    pub(in crate::xr) fn start_drawer(&self, thing: ThingId) -> Option<Place> {
        let Thing { object, pose, drawer, .. } = &self.things[thing];
        let is_put = pose.is_some() || drawer.is_some();
        object.drawer.filter(|_| !is_put && self.has_bookcase()).map(Place::Drawer)
    }

    /// Have `thing` go from where it is to `to`, and fall there.
    pub(in crate::xr) fn send(&mut self, place: &Pose, thing: ThingId, to: Pose) {
        let from = self.pose(place, thing);
        self.things[thing].fall = None;
        self.things[thing].on = None;
        self.things[thing].drawer = None;
        self.things[thing].pose = Some(to);
        self.let_go(thing, false);
        self.things[thing].fall = Some(Fall::new(from, &self.rest(place, thing)));
    }

    /// Have `thing` fall on the desk. False if there is no spot for it.
    pub(in crate::xr) fn land(&mut self, place: &Pose, thing: ThingId) -> bool {
        let from = self.rest(place, thing);
        let drawer = self.ground_under(place, thing, &from).drawer;
        let Some((center, at)) = self.spot(place, thing, &from) else {
            return false;
        };
        if self.things[thing].object.is_stacked() {
            self.restack(place, center, drawer, thing, Some(at));
        } else {
            self.move_to(place, thing, &at, drawer);
            let owner = self.desktop_under(place, thing, &at).or_else(|| self.book_under(place, thing, &at, drawer));
            if let Some(owner) = owner {
                self.stand_on(place, owner, thing, &at);
            }
        }
        true
    }

    /// The desktop that `thing` is over at `at`, as the scene has it, if it is a monitor.
    fn desktop_under(&self, place: &Pose, thing: ThingId, at: &Pose) -> Option<ThingId> {
        let object = self.things[thing].object;
        if object.role != Role::Screen || !object.rests {
            return None;
        }
        let center = Footprint::new(at, &object.bounds()).center;
        self.desktops()
            .find(|&i| self.footprint(place, i).grown(TOP_MARGIN).contains(center))
    }

    /// The book or magazine that `thing`, a prop, is over at `at`, as the scene has it: the top of what lies there.
    fn book_under(&self, place: &Pose, thing: ThingId, at: &Pose, drawer: Option<usize>) -> Option<ThingId> {
        let object = self.things[thing].object;
        if object.kind != Some(Kind::Prop) {
            return None;
        }
        let center = Footprint::new(at, &object.bounds()).center;
        let height = |i: &ThingId| self.rest(place, *i).within(place).at(self.things[*i].object.bounds().middle()).y;
        let under = self.things.ids()
            .filter(|&i| i != thing && self.is_solid(i) && self.drawer_of(i) == drawer)
            .filter(|&i| self.footprint(place, i).contains(center));
        let top = under.max_by(|a, b| height(a).total_cmp(&height(b)))?;
        self.things[top].object.is_document().then_some(top)
    }

    /// Where `thing`, over the book `owner` at `at`, stands on that clear of what else does, and its middle.
    fn on_book(&self, place: &Pose, owner: ThingId, thing: ThingId, at: &Pose) -> Option<(Vec2, Pose)> {
        let object = self.things[thing].object;
        let (cover, bounds) = (self.things[owner].object.bounds(), object.bounds());
        let under = self.rest(place, owner).within(place);
        let mut at = Pose { rotation: flat(at.rotation, false), ..*at };
        let others: Vec<_> = self.things.ids()
            .filter(|&i| i != thing && self.things[i].on == Some(owner))
            .map(|i| self.footprint(place, i))
            .collect();
        let center = Footprint::new(&at, &bounds).spot_on(&Footprint::new(&under, &cover), &others)?;
        let middle = at.at(bounds.middle());
        at.position += Vec3::new(center.x - middle.x, 0.0, center.y - middle.z);
        let top = under.at(cover.middle()).y + self.thickness(owner, &under) / 2.0;
        at.position.y += top - at.at(object.foot(at.rotation)).y;
        Some((center, at))
    }

    /// Whether something stands on it.
    fn is_laden(&self, thing: ThingId) -> bool {
        self.things.values().iter().any(|own| own.on == Some(thing))
    }

    /// The props on `thing` fall to what is under it.
    fn shed(&mut self, place: &Pose, thing: ThingId) {
        let is_on = |own: &Thing| own.on == Some(thing) && own.object.kind == Some(Kind::Prop);
        let props: Vec<_> = self.things.ids().filter(|&i| is_on(&self.things[i])).collect();
        let was = std::mem::replace(&mut self.things[thing].carried, true);
        for prop in props {
            let at = self.rest(place, prop);
            let own = &mut self.things[prop];
            (own.on, own.drawer, own.pose) = (None, None, Some(at));
            self.let_go(prop, false);
        }
        self.things[thing].carried = was;
    }

    fn desktops(&self) -> impl Iterator<Item = ThingId> {
        self.things.ids().filter(|&i| self.things[i].object.top.is_some() && self.is_there(i))
    }

    /// Where `thing`, over the desktop `owner` at `at`, stands on that, and its middle.
    fn on_top(&self, place: &Pose, owner: ThingId, thing: ThingId, at: &Pose) -> Option<(Vec2, Pose)> {
        let object = self.things[thing].object;
        let (top, bounds) = (self.things[owner].object.top?, object.bounds());
        let under = self.rest(place, owner).within(place);
        let mut at = Pose { rotation: flat(at.rotation, false), ..*at };
        let center = Footprint::new(&at, &bounds).onto(&Footprint::new(&under, &top), OVERHANG);
        let middle = at.at(bounds.middle());
        at.position += Vec3::new(center.x - middle.x, 0.0, center.y - middle.z);
        at.position.y += under.at(top.max).y - at.at(object.foot(at.rotation)).y;
        Some((center, at))
    }

    /// Have `thing` move with the desktop `owner` from now on, at `at` on it.
    fn stand_on(&mut self, place: &Pose, owner: ThingId, thing: ThingId, at: &Pose) {
        let stand = place.put(at).within(&self.rest(place, owner));
        self.things[thing].stand = stand;
        self.things[thing].on = Some(owner);
    }

    /// In the real room, where nothing falls: a monitor let go close to the top of a desktop stands on it.
    pub(in crate::xr) fn snap_to_desktop(&mut self, thing: ThingId) {
        let Some(place) = self.place.filter(|_| self.mixed) else { return };
        let from = self.pose(&place, thing);
        let at = from.within(&place);
        let owner = self.desktop_under(&place, thing, &at);
        let to = owner.and_then(|owner| Some((owner, self.on_top(&place, owner, thing, &at)?.1)));
        if let Some((owner, to)) = to.filter(|(_, to)| (to.position.y - at.position.y).abs() < TOP_REACH) {
            self.stand_on(&place, owner, thing, &to);
            self.things[thing].fall = Some(Fall::new(from, &place.put(&to)));
        }
    }

    /// In the real room the scene goes with the monitor: have it where that would be without the desktop
    /// under it, whose foot is then at the height of the desk.
    pub(in crate::xr) fn follow_desktop(&mut self) {
        let screen = self.index(Role::Screen);
        let Some(place) = self.place.filter(|_| self.mixed) else { return };
        let Some(owner) = self.things[screen].on else { return };
        let Some(top) = self.things[owner].object.top else { return };
        let at = self.rest(&place, screen);
        let down = self.things[screen].object.start().position + Vec3::Y * top.max.y;
        self.place = Some(Pose { position: at.at(-down), ..at });
    }

    /// Have the monitor on the desktop that is there, unless it was put elsewhere, and off one that is not.
    fn stack_monitor(&mut self, place: &Pose) {
        let screen = self.index(Role::Screen);
        let object = self.things[screen].object;
        if !object.rests {
            self.things[screen].on = None;
            return;
        }
        if let Some(owner) = self.things[screen].on {
            let at = self.rest(place, screen);
            if !self.is_there(owner) {
                self.things[screen].on = None;
                self.things[screen].pose = (!self.mixed).then_some(at);
            } else if let Some((_, at)) = self.on_top(place, owner, screen, &at.within(place)) {
                // It can be another model.
                self.stand_on(place, owner, screen, &at);
            }
            return;
        }
        if self.mixed {
            return self.snap_to_desktop(screen);
        }
        let Some(owner) = self.desktops().next().filter(|_| self.things[screen].pose.is_none()) else { return };
        let Some(top) = self.things[owner].object.top else { return };
        let under = self.rest(place, owner).within(place);
        let position = under.at(top.middle()) - under.rotation * object.bounds().middle() * under.scale;
        if let Some((_, at)) = self.on_top(place, owner, screen, &Pose { position, ..under }) {
            self.stand_on(place, owner, screen, &at);
        }
    }

    /// What the create dialog starts with when a ray gets to `thing`, a floppy with its image or a holder or a
    /// box with its directory, or with none to a free place on the desk or the nightstand.
    pub(in crate::xr) fn create(
        &mut self,
        place: &Pose,
        thing: Option<ThingId>,
        ray: Ray,
    ) -> Option<(Option<PathBuf>, Design)> {
        if self.void.is_some() {
            return None;
        }
        if let Some(disk) = thing.and_then(|thing| self.things[thing].media.as_ref()) {
            return Some((Some(disk.image.clone()), Made::design(disk)));
        }
        if !self.has_bookcase() {
            return None;
        }
        if let Some(thing) = thing {
            let owner = self.holder_of(thing).unwrap_or(thing);
            let (dir, design) = self.design_of(owner)?;
            return Some((Some(dir), design));
        }
        let ray = ray.within(place);
        let (distance, at, ground) = self.aimed_ground(ray)?;
        (ground.drawer.is_none() && distance * place.scale < PLACE_REACH).then(|| {
            self.create_at = at;
            (None, Design::default())
        })
    }

    /// Where on the desk, on the nightstand or in a drawer `thing` lands from `from`, as the scene has it, and the middle of that: on a
    /// stack that takes it if it is over one, turned as that if it must, else on the nearest free spot.
    pub(in crate::xr) fn spot(&self, place: &Pose, thing: ThingId, from: &Pose) -> Option<(Vec2, Pose)> {
        self.spot_near(place, thing, from, None)
    }

    /// The same, where it does not leave the stack at `last` so soon.
    pub(in crate::xr) fn spot_near(
        &self,
        place: &Pose,
        thing: ThingId,
        from: &Pose,
        last: Option<Vec2>,
    ) -> Option<(Vec2, Pose)> {
        let object = self.things[thing].object;
        let (bounds, floppy) = (object.bounds(), object.is_medium());
        let ground = self.ground_under(place, thing, from);
        let mut at = from.within(place);
        let middle = at.at(bounds.middle());
        at.rotation = flat(at.rotation, floppy);
        at.position = middle - at.rotation * bounds.middle() * at.scale;
        at.position.y += ground.height - at.at(object.foot(at.rotation)).y;
        let high = self.thickness(thing, &at);
        let space = ground.space.filter(|_| ground.drawer.is_some());
        let has_room = |low: f32| space.is_none_or(|space| low + high <= space.max.y);
        if !has_room(ground.height) {
            return None;
        }
        if let Some(owner) = self.desktop_under(place, thing, &at) {
            return self.on_top(place, owner, thing, &at);
        }
        if let Some(owner) = self.book_under(place, thing, &at, ground.drawer)
            && let Some(spot) = self.on_book(place, owner, thing, &at)
            && has_room(spot.1.at(object.foot(spot.1.rotation)).y)
        {
            return Some(spot);
        }

        let others: Vec<_> = self.things.ids()
            .filter(|&i| i != thing && self.is_solid(i) && self.drawer_of(i) == ground.drawer)
            .map(|i| (i, self.footprint(place, i)))
            .collect();
        let takes = |i: ThingId| {
            let own = self.things[i].object;
            let at = self.rest(place, i).within(place);
            let top = at.at(own.bounds().middle()).y + self.thickness(i, &at) / 2.0;
            own.carries(object) && !self.is_laden(i) && self.mouth_of(place, i).is_none() && has_room(top)
        };
        let (free, full): (Vec<_>, Vec<_>) = others.into_iter().partition(|&(i, _)| takes(i));
        let is_in = |own: &Footprint, (i, other): &(ThingId, Footprint)| {
            self.things[*i].object.is_stacked() && own.center.distance(other.center) < STACKED
        };
        let mut solid: Vec<_> = full.iter().map(|(_, own)| *own).collect();
        // All of a stack has to take it.
        let (closed, stacked): (Vec<_>, Vec<_>) = free
            .into_iter()
            .map(|(_, own)| own)
            .partition(|own| full.iter().any(|other| is_in(own, other)));
        solid.extend(closed);
        let shapes = self.shapes;
        let size = (bounds.max - bounds.min) * at.scale / 2.0;
        let over = Vec3::splat(OVERHANG.min(size.x.min(size.z) * OVERHANG_PART)).with_y(0.0);
        // Not into a wall.
        let top = ground.space.map(|top| Bounds {
            min: (top.min - over).max(shapes.room.min),
            max: (top.max + over).min(shapes.room.max),
        });
        let table = space.or(top);
        let table = table.as_ref();
        if !self.mixed && ground.drawer.is_none() {
            solid.push(Footprint::new(&Pose::IDENTITY, &shapes.lamp_foot));
        }

        let own = Footprint::new(&at, &bounds);
        let turned = |angle: f32| {
            let rotation = Quat::from_rotation_y(angle) * at.rotation;
            Footprint::new(&Pose { rotation, ..at }, &bounds)
        };
        // The nearest stack under it that it fits on, and how it has to turn for that.
        let stack = |own: Footprint| {
            let is_last =
                |other: &Footprint| last.is_some_and(|last| last.distance(other.center) < STACKED);
            let is_under = |other: &&Footprint| {
                own.overlaps(other) || is_last(other) && own.grown(STICKY).overlaps(other)
            };
            let mut under: Vec<_> = stacked.iter().filter(is_under).collect();
            let away = |other: &Footprint| {
                other.center.distance(own.center) - if is_last(other) { STICKY_BESIDE } else { 0.0 }
            };
            under.sort_by(|a, b| away(a).total_cmp(&away(b)));
            under.into_iter().find_map(|other| {
                let angles = [0.0, own.turn_to(other)];
                let fits = |angle: &f32| turned(*angle).at(other.center).fits(table, &solid);
                Some((other.center, angles.into_iter().find(fits)?))
            })
        };
        let beside = || stack(own.at(own.free_spot(table, &solid)?));
        let all = || {
            Some((
                own.free_spot(table, &[&solid[..], &stacked[..]].concat())?,
                0.0,
            ))
        };
        let (center, angle) = stack(own).or_else(beside).or_else(all)?;
        let height = at.position.y;
        at.rotation = (Quat::from_rotation_y(angle) * at.rotation).normalize();
        at.position = Vec3::new(center.x, 0.0, center.y) - at.rotation * bounds.middle() * at.scale;
        at.position.y = height;
        if object.is_stacked() {
            let under = self.stack(place, center, ground.drawer, thing).into_iter();
            at.position.y += under.map(|(i, at)| self.thickness(i, &at)).sum::<f32>();
        }
        Some((center, at))
    }

    pub(in crate::xr) fn thickness(&self, thing: ThingId, at: &Pose) -> f32 {
        let bounds = self.things[thing].object.bounds();
        (bounds.max.y - bounds.min.y) * at.scale
    }

    pub(in crate::xr) fn footprint(&self, place: &Pose, thing: ThingId) -> Footprint {
        Footprint::new(
            &self.rest(place, thing).within(place),
            &self.things[thing].object.bounds(),
        )
    }

    pub(in crate::xr) fn drawer_of(&self, thing: ThingId) -> Option<usize> {
        self.things[thing].drawer.map(|(drawer, _)| drawer)
    }

    /// What `thing` is on a stack with around `center`, on a top or in `drawer`, from the lowest up.
    pub(in crate::xr) fn stack(&self, place: &Pose, center: Vec2, drawer: Option<usize>, thing: ThingId) -> Vec<(ThingId, Pose)> {
        let mut stack: Vec<_> = self.things.ids()
            .filter(|&i| i != thing && self.is_solid(i) && self.drawer_of(i) == drawer)
            .filter(|&i| self.things[i].object.is_stacked())
            .filter(|&i| self.mouth_of(place, i).is_none())
            .filter(|&i| self.footprint(place, i).center.distance(center) < STACKED)
            .map(|i| (i, self.rest(place, i).within(place)))
            .collect();
        let height = |(i, at): &(ThingId, Pose)| at.at(self.things[*i].object.bounds().middle()).y;
        stack.sort_by(|a, b| height(a).total_cmp(&height(b)));
        stack
    }

    /// Close up the stack around `center` without `thing`, or with that on top `at`.
    fn restack(&mut self, place: &Pose, center: Vec2, drawer: Option<usize>, thing: ThingId, at: Option<Pose>) {
        let mut stack = self.stack(place, center, drawer, thing);
        stack.extend(at.map(|at| (thing, at)));
        let height = || self.ground_under(place, thing, &self.rest(place, thing)).height;
        let mut height = drawer.map_or_else(height, |own| self.shapes.drawers[own].inside.min.y);
        for (i, mut at) in stack {
            let object = self.things[i].object;
            at.position.y += height - at.at(object.foot(at.rotation)).y;
            height += self.thickness(i, &at);
            self.move_to(place, i, &at, drawer);
        }
    }

    /// Have `thing` go to `at`, as the scene has it, on a top or in `drawer`.
    pub(in crate::xr) fn move_to(&mut self, place: &Pose, thing: ThingId, at: &Pose, drawer: Option<usize>) {
        let to = place.put(at);
        if self.rest(place, thing).is_near(&to) && self.drawer_of(thing) == drawer {
            return;
        }
        let from = self.pose(place, thing);
        let shut = drawer.map(|own| {
            let out = self.shapes.drawers[own].slide * self.way_out(own);
            (own, Pose { position: at.position - out, ..*at })
        });
        let own = &mut self.things[thing];
        own.fall = Some(Fall::new(from, &to));
        (own.pose, own.drawer) = (drawer.is_none().then_some(to), shut);
    }

    /// Put right what was left somewhere under other rules, or in another scene.
    pub(in crate::xr) fn tidy(&mut self) {
        let Some(place) = self.place else { return };
        self.stack_monitor(&place);
        self.things.ids().collect::<Vec<_>>().into_iter().for_each(|thing| self.settle(thing));
        if self.mixed {
            // There are no drawers to get them from.
            for thing in [Role::Keys, Role::Mouse, Role::Ui].map(|role| self.index(role)) {
                if self.things[thing].drawer.is_some() {
                    self.reset(thing);
                }
            }
        }
        let things: Vec<_> = self.things.ids()
            .filter(|&i| {
                let Thing { object, pose, .. } = &self.things[i];
                let is_put = pose.is_some() && (!self.mixed || object.is_stacked());
                object.is_medium() || object.is_document() || is_put
            })
            .filter(|&i| self.is_solid(i) && self.mouth_of(&place, i).is_none() && self.drawer_of(i).is_none())
            .collect();
        self.lay(&place, things);
        for thing in self.things.values_mut() {
            thing.fall = None;
        }
    }

    /// Let go of all `things`, those in stacks last and in the order that they may lie in.
    fn lay(&mut self, place: &Pose, things: Vec<ThingId>) {
        let mut things: Vec<_> = things
            .into_iter()
            .map(|i| {
                let object = self.things[i].object;
                let at = self.rest(place, i).at(object.bounds().middle());
                (i, object.layer(), place.find(at).y)
            })
            .collect();
        things.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)));
        // Those still to come are not in the way.
        for &(i, ..) in things.iter().filter(|(_, layer, _)| layer.is_some()) {
            self.things[i].carried = true;
        }
        for (i, ..) in things {
            self.things[i].carried = false;
            self.let_go(i, false);
        }
    }

    /// Have `thing` lie where it was left, under what has come to that place before it.
    pub(in crate::xr) fn slip_in(&mut self, thing: ThingId) {
        let Some(place) = self.place else { return };
        let center = self.footprint(&place, thing).center;
        let stack = self.stack(&place, center, None, thing);
        let things: Vec<_> = stack.into_iter().map(|(i, _)| i).chain([thing]).collect();
        self.lay(&place, things.clone());
        for i in things {
            self.things[i].fall = None;
        }
    }

    /// Take `thing` out of a stack, and what was at its own mouth falls.
    pub(in crate::xr) fn lift(&mut self, place: &Pose, thing: ThingId) {
        if self.is_solid(thing)
            && self.things[thing].object.is_stacked()
            && self.mouth_of(place, thing).is_none()
        {
            let center = self.footprint(place, thing).center;
            self.restack(place, center, self.drawer_of(thing), thing, None);
        }
        let floppies = self.things.ids().filter(|&i| self.is_solid(i));
        let at_mouth: Vec<_> = floppies
            .filter(|&i| self.mouth_of(place, i) == Some(thing))
            .collect();
        for floppy in at_mouth {
            self.let_go(floppy, false);
            self.follow_file(place, floppy);
        }
    }

    /// Free `thing` from where it is, to be moved. That was at the pose returned.
    pub(in crate::xr) fn take_up(&mut self, place: &Pose, thing: ThingId) -> Pose {
        // They do not go along with the monitor.
        for i in self.things.ids().collect::<Vec<_>>() {
            let pose = self.rest(place, i);
            if self.on_shelf(i) || self.holder_of(i).is_some() || self.drawer_of(i).is_some() {
                continue;
            }
            let Thing {
                object, pose: left, ..
            } = &mut self.things[i];
            if object.mixed && object.role != Role::Screen {
                *left = Some(pose);
            }
        }
        let home = self.rest(place, thing);
        self.lift(place, thing);
        self.shed(place, thing);
        self.take_out(place, thing);
        let own = &mut self.things[thing];
        if own.on.take().is_some() | own.drawer.take().is_some() {
            own.pose = Some(home);
        }
        home
    }

    /// Where `held` gets with its `foot`: not through a drawn top or the floor of a drawer.
    pub(in crate::xr) fn keep_above(&self, place: &Pose, held: Pose, foot: Vec3) -> Pose {
        if self.mixed {
            return held;
        }
        let foot = held.at(foot);
        let at = place.find(foot);
        let at = match self.ground(at) {
            Some(own) if own.drawer.is_some() => at.with_y(at.y.max(own.height)),
            _ => self.shapes.keep_above(at),
        };
        let position = held.position + place.at(at) - foot;
        Pose { position, ..held }
    }

    /// Move the drawers on, and say how far out each is drawn.
    pub(in crate::xr) fn advance_drawers(&mut self, seconds: f32) -> Vec<f32> {
        self.drawers
            .resize(self.shapes.drawers.len(), (0.0, false));
        for (out, opens) in &mut self.drawers {
            let step = seconds / DRAWER_TIME;
            *out = (*out + if *opens { step } else { -step }).clamp(0.0, 1.0);
        }
        self.drawers.iter().map(|&(out, _)| eased(out)).collect()
    }

    /// Have `thing` go from the hand to `target`.
    pub(in crate::xr) fn put(&mut self, place: &Pose, thing: ThingId, target: Goal, home: Pose) {
        if let Some(shelf) = target.shelf {
            return self.put_on_shelf(place, thing, shelf, home);
        }
        let Some((owner, flipped)) = target.zone else {
            if !self.move_to_place(place, thing, &target.pose) {
                return self.go_home(place, thing, home);
            }
            self.send(place, thing, target.pose);
            return self.follow_file(place, thing);
        };
        if self.things[owner].rack.is_some() {
            return self.put_in(place, owner, thing, home, false);
        }
        self.things[thing].fall = Some(Fall::new(self.pose(place, thing), &target.pose));
        self.things[thing].pose = Some(target.pose);
        self.insert(owner, thing, flipped);
    }

    /// The hand opens with `thing` in it, which was taken at `home`: over the desk it falls, and
    /// a floppy far under it is gone. From elsewhere, or not in the hand yet, it goes back.
    pub(in crate::xr) fn drop_from_hand(&mut self, place: &Pose, thing: ThingId, home: Pose) {
        let thrown = self.is_thrown(place, thing, &self.rest(place, thing));
        let arrived = self.things[thing].fall.is_none();
        let at = self.rest(place, thing);
        if arrived && thrown {
            self.let_go(thing, true);
        } else if arrived && self.is_over_desk(place, thing) && self.move_to_place(place, thing, &at) {
            self.let_go(thing, false);
            self.follow_file(place, thing);
        } else {
            self.go_home(place, thing, home);
        }
    }

    /// Whether `thing` is gone when it is let go at `held`.
    pub(in crate::xr) fn is_thrown(&self, place: &Pose, thing: ThingId, held: &Pose) -> bool {
        let floppy = self.things[thing].object.is_medium();
        let in_drawer = self.ground_under(place, thing, held).drawer.is_some();
        floppy && self.things[thing].home.is_none() && !in_drawer && place.find(held.position).y < scene::DESK - THROWN
    }

    /// The waste bin, if there is one, as the scene has it.
    fn bin(&self) -> Option<Bounds> {
        let (thing, own) = self.things.iter().find_map(|(i, thing)| Some((i, thing.object.bin?)))?;
        let at = self.things[thing].object.start();
        self.is_there(thing).then(|| Bounds { min: at.at(own.min), max: at.at(own.max) })
    }

    /// Whether it can be thrown away: what was made of files, and is no part of a game's box.
    fn can_bin(&self, thing: ThingId) -> bool {
        let Thing { object, home, .. } = &self.things[thing];
        object.is_made() && home.is_none()
    }

    /// Into the bin, if a ray gets to that before the furniture and anything at `before`.
    pub(in crate::xr) fn bin_goal(
        &self,
        place: &Pose,
        thing: ThingId,
        held: &Pose,
        before: Option<f32>,
        ray: Ray,
    ) -> Option<Goal> {
        let bin = self.bin().filter(|_| self.can_bin(thing))?;
        let inner = ray.within(place);
        let distance = scene::hit_box(bin.min, bin.max, 0.0, inner)?;
        if self.behind_blocks(distance, inner) || before.is_some_and(|before| before < distance * place.scale) {
            return None;
        }
        let mut at = held.within(place);
        let mouth = bin.middle().with_y(bin.max.y);
        at.position = mouth - at.rotation * self.things[thing].object.bounds().middle() * at.scale;
        Some(Goal { pose: place.put(&at), stack: None, zone: None, shelf: None, trash: true })
    }

    /// Whether `thing` goes in the bin when it is let go: it is aimed there, or the hand has it over its mouth.
    pub(in crate::xr) fn is_binned(&self, place: &Pose, thing: ThingId, target: Option<&Goal>) -> bool {
        if let Some(target) = target {
            return target.trash;
        }
        let Some(bin) = self.bin().filter(|_| self.can_bin(thing)) else { return false };
        let middle = self.rest(place, thing).at(self.things[thing].object.bounds().middle());
        let at = place.find(middle);
        let (low, high) = (bin.min, bin.max.with_y(bin.max.y + BIN_REACH));
        at.cmpge(low).all() && at.cmple(high).all()
    }

    /// Move the files of `thing`, and of what is in it, to the trash, and take them out of the room.
    fn bin_files(&mut self, thing: ThingId) -> Result<()> {
        let to = places::trash(&self.local);
        let owned = |other: &Thing| [other.inside, other.home, other.out_of].contains(&Some(thing));
        let inside: Vec<_> = self.things.iter().filter(|(_, other)| owned(other)).map(|(i, _)| i).collect();
        let in_use = inside.iter().chain([&thing]).any(|&i| self.is_in_use(i));
        anyhow::ensure!(!in_use, "It is in use");
        let Thing { rack, media, paper, .. } = &self.things[thing];
        if let Some(rack) = rack {
            let is_in = |&i: &ThingId| self.things[i].inside == Some(thing) && !self.things[i].carried;
            anyhow::ensure!(inside.iter().all(is_in), "Put everything back in it first");
            places::move_dir(&rack.dir, &to)?;
            if let Some(group) = rack.dir.parent() {
                for parent in [places::book_case(&self.local), places::shelf(&self.local)] {
                    places::prune(&parent, group);
                }
            }
        } else if let Some(disk) = media {
            disks::move_to(disk, &to)?;
            let name = disk.name.clone();
            self.moves.retain(|(own, _)| *own != name);
        } else if let Some(paper) = paper {
            places::move_to(&paper.path, &to)?;
        }
        for gone in inside.into_iter().chain([thing]) {
            self.remove(gone);
        }
        Ok(())
    }

    /// Throw `thing` in the bin, or have it go back to `home` when its files cannot be moved.
    pub(in crate::xr) fn throw_away(&mut self, place: &Pose, thing: ThingId, home: Pose) {
        if let Err(e) = self.bin_files(thing) {
            self.failed = Some(format!("{e:#}"));
            self.go_home(place, thing, home);
        }
    }

    /// What was let go in the zone of `owner` slides in, if that locks.
    pub(in crate::xr) fn insert(&mut self, owner: ThingId, thing: ThingId, flipped: bool) {
        let zone = self.things[owner].object.zone.as_ref();
        if zone.is_some_and(|zone| zone.lock.is_some()) {
            // It comes out there.
            if let Some(place) = self.place.filter(|_| self.file_place(thing).is_some()) {
                self.move_to_place(&place, thing, &self.rest(&place, owner));
            }
            self.things[owner].slot.take(thing, flipped);
            self.things[thing].inside = Some(owner);
        }
    }

    pub(in crate::xr) fn advance_falls(&mut self, seconds: f32) {
        for thing in self.things.values_mut() {
            // It shuts where it was let go.
            if thing.paper.as_ref().is_some_and(Paper::is_closing) {
                continue;
            }
            thing.fall.take_if(|fall| !fall.advance(seconds));
        }
    }

    /// Take what does not fit out of the slots of another computer than it was put in.
    pub(in crate::xr) fn empty_slots(&mut self) {
        for owner in self.things.ids().collect::<Vec<_>>() {
            let Thing { object, slot, .. } = &self.things[owner];
            let Some((zone, held)) = object.zone.as_ref().zip(slot.holds()) else { continue };
            if Some(zone.takes) != self.things[held].object.kind {
                self.things[owner].slot = Slot::default();
                self.things[held].inside = None;
                self.things[held].pose = None;
            }
        }
    }

    /// The id of the cartridge in the C64.
    pub(in crate::xr) fn cartridge(&self) -> Option<&'static str> {
        let mut there = self.things.ids().filter(|&i| self.is_there(i));
        there.find_map(|i| {
            let Thing { object, inside, .. } = &self.things[i];
            let is_in = object.kind == Some(Kind::Cartridge) && self.things[(*inside)?].slot.locked().is_some();
            is_in.then_some(object.id.as_str())
        })
    }

    /// The disk image in the emulated machine's first drive, and whether its back is up.
    pub(in crate::xr) fn first_disk(&self) -> Option<(PathBuf, bool)> {
        let mut there = self.things.ids().filter(|&i| self.is_there(i));
        there.find_map(|i| {
            let Thing { object, slot, .. } = &self.things[i];
            object.zone.as_ref().filter(|zone| zone.unit == 0)?;
            Some((self.things[slot.locked()?].media.as_ref()?.image.clone(), slot.flipped))
        })
    }

    /// The disk image in the emulated machine's second drive.
    pub(in crate::xr) fn second_disk(&self) -> Option<&PathBuf> {
        let second = |thing: &&Thing| thing.object.zone.as_ref().is_some_and(|zone| zone.unit == 1);
        let thing = self.things.values().iter().find(second)?.slot.locked()?;
        Some(&self.things[thing].media.as_ref()?.image)
    }

    /// Move what slides and the latches on by `seconds`. The things whose latch has turned, and
    /// the releases that one has just shut on, with the disk image to read and whether its back is up.
    pub(in crate::xr) fn advance_slots(&mut self, seconds: f32) -> (Vec<ThingId>, Vec<(EmuFile, PathBuf, bool)>) {
        let (mut turned, mut loaded) = (Vec::new(), Vec::new());
        for owner in self.things.ids().collect::<Vec<_>>() {
            let shut = self.things[owner].slot.shut;
            let out = self.things[owner].slot.advance(seconds);
            let slot = &self.things[owner].slot;
            if slot.shut != shut {
                turned.push(owner);
                let first = self.things[owner].object.zone.as_ref().is_some_and(|zone| zone.unit == 0);
                loaded.extend(
                    slot.locked()
                        .filter(|_| first)
                        .and_then(|thing| self.inserted(thing))
                        .map(|(file, image)| (file, image, slot.flipped)),
                );
            }
            if let Some(out) = out {
                // It stays at the mouth.
                self.things[out].pose = self.place.map(|place| self.pose(&place, out));
                self.things[out].inside = None;
            }
        }
        (turned, loaded)
    }
}
