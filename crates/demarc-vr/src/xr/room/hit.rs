//! What a ray or a hand is on.

use super::*;

/// A click this close to a key is not one on the case.
const KEY_GAP: f32 = 0.005;
/// How far beside a stack, a drive or a holder one has to point to leave it, and for another of them.
pub(in crate::xr) const STICKY: f32 = 0.04;
pub(in crate::xr) const STICKY_BESIDE: f32 = 0.01;
/// How far beside a thing the grip still takes it.
pub(in crate::xr) const GRIP_MARGIN: f32 = 0.03;
/// How near a hand takes what is in the other one, without pointing at it.
const HAND_REACH: f32 = 0.08;

/// What the beam is on.
#[derive(Clone, Copy)]
pub(in crate::xr) enum Hit {
    Key(usize),
    Lamp,
    /// By its switch, of `Shapes::lights`.
    Light(usize),
    Drawer(usize),
    Latch(ThingId),
    /// The switch of a computer.
    Power,
    /// Of an open book, and whether a click turns to the next one.
    Page(ThingId, bool),
    Seat,
    Door,
    /// With where on it, 0 to 1.
    Screen(Screen, Vec2),
    /// Any other thing, see `Room::nearest`.
    Thing,
}

impl Room {
    /// What the beam is on, and how far away. A page only if `pages`.
    pub(in crate::xr) fn pick(&self, place: &Pose, ray: Ray, pages: bool) -> Option<(Hit, f32)> {
        let key = || self.hit_key(place, ray).map(|(key, distance)| (Hit::Key(key), distance));
        let lamp = || Some((Hit::Lamp, self.hit_lamp(place, ray)?));
        let light = || self.hit_switch(place, ray).map(|(light, distance)| (Hit::Light(light), distance));
        let drawer = || self.hit_drawer(place, ray).map(|(drawer, distance)| (Hit::Drawer(drawer), distance));
        let latch = || self.hit_latch(place, ray).map(|(owner, distance)| (Hit::Latch(owner), distance));
        let power = || Some((Hit::Power, self.hit_power(place, ray)?));
        let page = || {
            let (thing, right, distance) = self.hit_page(place, ray).filter(|_| pages)?;
            Some((Hit::Page(thing, right), distance))
        };
        let seat = || Some((Hit::Seat, self.hit_seat(place, ray)?));
        let door = || Some((Hit::Door, self.hit_door(place, ray)?));
        let thing = || Some((Hit::Thing, self.nearest(place, None, 0.0, ray)?.1));
        key()
            .or_else(lamp)
            .or_else(light)
            .or_else(drawer)
            .or_else(latch)
            .or_else(power)
            .or_else(page)
            .or_else(seat)
            .or_else(door)
            .or_else(|| self.hit_screen(place, ray))
            .or_else(thing)
    }

    fn hit_screen(&self, place: &Pose, ray: Ray) -> Option<(Hit, f32)> {
        let hit = |screen: Screen| {
            let (distance, uv) = self.panel(place, screen).hit(ray)?;
            let is_seen = inside(uv) && !self.hidden(place, screen.role(), distance, ray);
            is_seen.then_some((Hit::Screen(screen, uv), distance))
        };
        let emulator = hit(Screen::Emulator).filter(|_| self.picture && self.void.is_none());
        hit(Screen::Ui).into_iter().chain(emulator).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The first of the desk, the nightstand and the open drawers that a ray gets to, how far that is and where, as
    /// the scene has it.
    pub(in crate::xr) fn aimed_ground(&self, ray: Ray) -> Option<(f32, Vec3, Ground)> {
        let all: Vec<_> = if self.mixed {
            vec![Ground::ENDLESS]
        } else {
            self.shapes.tops().map(Ground::top).chain(self.open_drawers()).collect()
        };
        let hits = all.into_iter().filter_map(|own| {
            let distance = (ray.from.y - own.height) / -ray.dir.y;
            let mut at = ray.at(distance);
            if let Some(space) = own.space {
                let end = at.clamp(space.min, space.max);
                let is_in = own.drawer.is_some() && scene::hit_box(space.min, space.max, 0.0, ray).is_some();
                if !is_in && (at.x, at.z) != (end.x, end.z) {
                    return None;
                }
                at = end;
            }
            (ray.dir.y < 0.0 && distance > 0.0).then_some((distance, at, own))
        });
        hits.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Whether the front or the floor of a drawer that is out hides what a ray gets to at `distance`, as the scene has it.
    fn behind_drawer(&self, distance: f32, ray: Ray) -> bool {
        let drawers = self.shapes.drawers.iter().enumerate();
        let mut out = drawers.map(|(i, own)| (own, own.slide * self.way_out(i))).filter(|(_, out)| *out != Vec3::ZERO);
        out.any(|(own, out)| {
            let before = |min: Vec3, max: Vec3| {
                scene::hit_box(min + out, max + out, 0.0, ray).is_some_and(|own| own < distance - 0.001)
            };
            let floor = own.inside.min.y;
            before(own.hit.min, own.hit.max) || before(own.inside.min.with_y(floor - 0.005), own.inside.max.with_y(floor))
        })
    }

    /// How far along a ray a thing is, with `margin` around it.
    pub(in crate::xr) fn hit(&self, place: &Pose, thing: ThingId, margin: f32, ray: Ray) -> Option<f32> {
        let owner = self.holder_of(thing);
        if owner.is_some_and(|owner| self.is_box(owner) && !self.is_open_box(owner)) {
            return None;
        }
        let racked = owner.is_some();
        if self.void.is_some()
            || !self.is_there(thing)
            || (self.things[thing].inside.is_some() && !racked)
        {
            return None;
        }
        // They stand close to each other.
        let in_drawer = self.drawer_of(owner.unwrap_or(thing)).is_some();
        let margin = if in_drawer || racked || self.is_near(thing) || self.on_shelf(thing) {
            0.0
        } else {
            margin
        };
        let distance = self.hit_whole(place, thing, margin, ray)?;
        let inner = ray.within(place);
        let hidden = in_drawer && self.behind_drawer(distance / place.scale, inner);
        (!hidden).then_some(distance)
    }

    /// The same, whatever is before it.
    fn hit_whole(&self, place: &Pose, thing: ThingId, margin: f32, ray: Ray) -> Option<f32> {
        let object = self.things[thing].object;
        let pose = self.pose(place, thing);
        let ray = ray.within(&pose);
        if self.is_box(thing) {
            return Some(self.hit_box(thing, ray)?.0 * pose.scale);
        }
        if let Some(paper) = self.things[thing]
            .paper
            .as_ref()
            .filter(|paper| paper.book.is_open)
        {
            return Some(paper.shape.hit(ray)?.0 * pose.scale);
        }
        // As far along it when both are squeezed the other way.
        let part = self.things[thing].paper.as_ref().map_or(1.0, Paper::part);
        let thick = Vec3::new(1.0, 1.0 / part, 1.0);
        Some(object.hit(margin, Ray::new(ray.from * thick, ray.dir * thick))? * pose.scale)
    }

    /// Whether a ray gets to a box or a holder, or to what is in it, also between those.
    pub(in crate::xr) fn points_in(&self, place: &Pose, owner: ThingId, ray: Ray) -> bool {
        let pose = self.pose(place, owner);
        let around = self.things[owner].object.bounds();
        let inner = ray.within(&pose);
        scene::hit_box(around.min, around.max, 0.0, inner).is_some()
            || self.things.ids()
                .filter(|&i| i == owner || self.holder_of(i) == Some(owner))
                .any(|i| self.hit(place, i, 0.0, ray).is_some())
    }

    /// The first thing along a ray but for `skip`, and how far that is. With none, the first that the
    /// ray passes by no more than `margin`.
    pub(in crate::xr) fn nearest(
        &self,
        place: &Pose,
        skip: Option<Role>,
        margin: f32,
        ray: Ray,
    ) -> Option<(ThingId, f32)> {
        let first = |margin: f32| {
            let things = self.things.iter();
            let things = things.filter(|(_, thing)| Some(thing.object.role) != skip);
            things
                .filter_map(|(i, _)| Some((i, self.hit(place, i, margin, ray)?)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        first(0.0).or_else(|| first(margin).filter(|_| margin > 0.0))
    }

    /// Whether a thing but for `skip`, or the window, is in front of what a ray gets to at `distance`.
    pub(in crate::xr) fn hidden(
        &self,
        place: &Pose,
        skip: Option<Role>,
        distance: f32,
        ray: Ray,
    ) -> bool {
        let nearest = self.nearest(place, skip, 0.0, ray);
        nearest.is_some_and(|(_, other)| other <= distance)
            || self
                .ray_to_window(ray)
                .is_some_and(|(window, _)| window < distance)
    }

    /// The keyboard's key that a ray gets to, and how far that is.
    pub(in crate::xr) fn hit_key(&self, place: &Pose, ray: Ray) -> Option<(usize, f32)> {
        if self.void.is_some() {
            return None;
        }
        let keyboard = self.pose_of(place, Role::Keys);
        let inner = ray.within(&keyboard);
        let (key, distance) = self.renderer.hit_key(inner)?;
        let distance = distance * keyboard.scale;
        let hidden = self.hidden(place, Some(Role::Keys), distance, ray);
        (!hidden).then_some((key, distance))
    }

    /// How far along a ray the desk lamp is, if nothing is before it.
    pub(in crate::xr) fn hit_lamp(&self, place: &Pose, ray: Ray) -> Option<f32> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let inner = ray.within(place);
        let distance = self.shapes.hit_lamp(inner)? * place.scale;
        (!self.hidden(place, None, distance, ray)).then_some(distance)
    }

    /// How far along a ray the other seat is: the spot to read at, or from there the desk.
    pub(in crate::xr) fn hit_seat(&self, place: &Pose, ray: Ray) -> Option<f32> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let reading = self.shapes.reading.as_ref()?;
        let hit = if self.seated {
            reading.desk
        } else {
            reading.hit
        };
        let inner = ray.within(place);
        let distance = scene::hit_box(hit.min, hit.max, 0.0, inner)? * place.scale;
        (!self.hidden(place, None, distance, ray)).then_some(distance)
    }

    /// How far along a ray a door is: to the party, or from there an exit.
    pub(in crate::xr) fn hit_door(&self, place: &Pose, ray: Ray) -> Option<f32> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let shapes = self.shapes;
        let inner = ray.within(place);
        let hit = |min, max| scene::hit_box(min, max, 0.0, inner);
        let doors = shapes.doors.iter().filter_map(|door| hit(door.min, door.max));
        let distance = doors.min_by(f32::total_cmp)?;
        let mut blocks = shapes.blocks.iter().filter_map(|block| hit(block.min, block.max));
        let is_behind = blocks.any(|other| other < distance);
        let distance = distance * place.scale;
        (!is_behind && !self.hidden(place, None, distance, ray)).then_some(distance)
    }

    /// The light of `Shapes::lights` whose switch a ray gets to, and how far that is.
    pub(in crate::xr) fn hit_switch(&self, place: &Pose, ray: Ray) -> Option<(usize, f32)> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let inner = ray.within(place);
        let lights = self.shapes.lights.iter().enumerate();
        let hits = lights.filter_map(|(i, light)| {
            let hit = light.hit?;
            Some((
                i,
                scene::hit_box(hit.min, hit.max, 0.0, inner)? * place.scale,
            ))
        });
        let (light, distance) = hits.min_by(|a, b| a.1.total_cmp(&b.1))?;
        (!self.hidden(place, None, distance, ray)).then_some((light, distance))
    }

    /// The drawer of the room whose front a ray gets to, and how far that is.
    pub(in crate::xr) fn hit_drawer(&self, place: &Pose, ray: Ray) -> Option<(usize, f32)> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let inner = ray.within(place);
        let shapes = self.shapes;
        let hits = shapes.drawers.iter().enumerate().filter_map(|(i, drawer)| {
            let out = drawer.slide * self.way_out(i);
            let (min, max) = (drawer.hit.min + out, drawer.hit.max + out);
            Some((i, scene::hit_box(min, max, 0.0, inner)?))
        });
        let (drawer, distance) = hits.min_by(|a, b| a.1.total_cmp(&b.1))?;
        let blocks = shapes.blocks.iter();
        let behind = blocks.filter_map(|block| scene::hit_box(block.min, block.max, 0.0, inner));
        let is_behind = behind.fold(f32::MAX, f32::min) < distance - 0.001;
        let distance = distance * place.scale;
        (!is_behind && !self.hidden(place, None, distance, ray)).then_some((drawer, distance))
    }

    /// The thing with an open zone that takes `thing` when it is carried to `held`, whether
    /// with its back up, and where it is then.
    pub(in crate::xr) fn drop_zone(&self, place: &Pose, thing: ThingId, held: &Pose) -> Option<(ThingId, bool, Pose)> {
        if let Some((owner, pose)) = self.near_holder(place, thing, held) {
            return Some((owner, false, pose));
        }
        let kind = self.things[thing].object.kind;
        let owners = self.things.iter().filter(|(i, _)| *i != thing);
        owners
            .filter(|(i, _)| self.is_there(*i))
            .filter(|(_, owner)| owner.slot.is_open() && owner.inside.is_none())
            .find_map(|(i, owner)| {
                let zone = owner
                    .object
                    .zone
                    .as_ref()
                    .filter(|zone| Some(zone.takes) == kind)?;
                let owner = self.pose(place, i);
                let flipped = zone.flipped(&owner, held.rotation);
                let pose = zone.pose(&owner, 0.0, flipped);
                let near = pose.position.distance(held.position) < zone.reach * pose.scale;
                near.then_some((i, flipped, pose))
            })
    }

    /// Whether `hand` takes `thing` out of the other one: it points at it, or is there.
    pub(in crate::xr) fn takes(&self, place: &Pose, thing: ThingId, hand: &Hand) -> bool {
        let Some(aim) = hand.aim else { return false };
        let nearest = self.nearest(place, None, GRIP_MARGIN, aim.ray());
        // A magazine of the holder in the other one.
        if nearest.is_some_and(|(i, _)| self.holder_of(i) == Some(thing)) {
            return false;
        }
        let bounds = self.things[thing].object.bounds();
        let pose = self.pose(place, thing);
        let at = pose.find(hand.palm.unwrap_or(aim.position));
        let away = (at - at.clamp(bounds.min, bounds.max)).length() * pose.scale;
        nearest.is_some_and(|(i, _)| i == thing) || away < HAND_REACH
    }

    /// It is used with the stick in the hand, not only moved.
    pub(in crate::xr) fn uses_stick(&self, thing: ThingId) -> bool {
        let Thing { object, paper, .. } = &self.things[thing];
        object.role == Role::Joystick || paper.is_some()
    }

    /// The stick moves it closer or away, as it stays in the air.
    pub(in crate::xr) fn slides(&self, thing: ThingId) -> bool {
        let object = self.things[thing].object;
        !object.rests || (self.mixed && object.role == Role::Screen)
    }

    /// As `aimed`, but it takes more to leave `last` when that is a stack, a drive, a holder or the bookcase.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::xr) fn target(
        &self,
        place: &Pose,
        thing: ThingId,
        held: &Pose,
        turn: f32,
        ray: Ray,
        last: Option<Goal>,
    ) -> Option<Goal> {
        let stack = last.and_then(|last| last.stack);
        let goal = self.aimed(place, thing, held, turn, ray, stack);
        let Some(last) = last.filter(|last| last.zone.is_some() || last.shelf.is_some()) else {
            return goal;
        };
        let owner = |goal: &Goal| goal.zone.map(|(owner, _)| owner);
        if goal.is_some_and(|goal| {
            owner(&goal) == owner(&last) && goal.shelf.is_some() == last.shelf.is_some()
        }) {
            return goal;
        }
        let is_fixed =
            |goal: Goal| goal.stack.is_some() || goal.zone.is_some() || goal.shelf.is_some();
        let margin = if goal.is_some_and(is_fixed) {
            STICKY_BESIDE
        } else {
            STICKY
        };
        self.stays(place, thing, held, &last, margin, ray)
            .or(goal)
    }

    /// `last`, in a drive, a holder or the bookcase, if a ray passes that by no more than `margin`.
    #[allow(clippy::too_many_arguments)]
    fn stays(
        &self,
        place: &Pose,
        thing: ThingId,
        held: &Pose,
        last: &Goal,
        margin: f32,
        ray: Ray,
    ) -> Option<Goal> {
        let Some((owner, _)) = last.zone else {
            let own = self.things[thing].shelf.as_ref();
            let case =
                super::shelf::target(self.shapes, own).filter(|_| self.has_bookcase())?;
            let ray = ray.within(place);
            return scene::hit_box(case.min, case.max, margin, ray).map(|_| *last);
        };
        let own = self
            .things
            .get(owner)
            .filter(|_| owner != thing && self.is_there(owner))?;
        let at = self.pose(place, owner);
        own.object.hit(
            margin / at.scale,
            ray.within(&at))?;
        if own.rack.is_some() {
            self.holder_goal(place, thing, owner)
        } else {
            self.drive_goal(place, thing, owner, held)
        }
    }

    /// Into the drive `owner`, if that is one for `thing`, open and empty.
    pub(in crate::xr) fn drive_goal(&self, place: &Pose, thing: ThingId, owner: ThingId, held: &Pose) -> Option<Goal> {
        let Thing { object, slot, .. } = &self.things[owner];
        let zone = object
            .zone
            .as_ref()
            .filter(|zone| Some(zone.takes) == self.things[thing].object.kind)?;
        let mut others = self.things.ids().filter(|&i| i != thing && self.is_solid(i));
        if !slot.is_open() || others.any(|i| self.mouth_of(place, i) == Some(owner)) {
            return None;
        }
        let at = self.pose(place, owner);
        let flipped = zone.flipped(&at, held.rotation);
        Some(Goal {
            pose: zone.pose(&at, 0.0, flipped),
            stack: None,
            zone: Some((owner, flipped)),
            shelf: None,
        })
    }

    /// Where `thing`, that the hand has at `held`, goes when a ray aims it: into an open drive, or
    /// onto the desk or the nightstand or into a drawer turned by `turn`. For `last` see `spot_near`.
    #[allow(clippy::too_many_arguments)]
    fn aimed(
        &self,
        place: &Pose,
        thing: ThingId,
        held: &Pose,
        turn: f32,
        ray: Ray,
        last: Option<Vec2>,
    ) -> Option<Goal> {
        let object = self.things[thing].object;
        let is_other =
            |i: ThingId| i != thing && self.holder_of(i) != Some(thing) && self.things[i].on != Some(thing);
        let others = self.things.ids().filter(|&i| is_other(i) && self.things[i].object.rests);
        let hit = others
            .filter_map(|i| Some((i, self.hit(place, i, 0.0, ray)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some(goal) = hit.and_then(|(owner, _)| self.drive_goal(place, thing, owner, held)) {
            return Some(goal);
        }
        let ground = self.aimed_ground(ray.within(place));
        let ground = ground.map(|(distance, at, _)| (distance * place.scale, at));
        if let Some(goal) =
            self.library_target(place, thing, hit, ground.map(|(distance, _)| distance), ray)
        {
            return Some(goal);
        }
        let hit = hit.map(|(_, distance)| (distance, place.find(ray.at(distance))));
        let (_, point) = hit
            .into_iter()
            .chain(ground)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|&(distance, _)| distance < PLACE_REACH)?;
        let drawer = self.ground(point)?.drawer;
        let mut at = held.within(place);
        if object.grab == Hold::Hand {
            at.rotation = object.to_seat(held.rotation);
        }
        at.rotation = Quat::from_rotation_y(turn) * at.rotation;
        at.position = point - at.rotation * object.bounds().middle() * at.scale;
        let (center, at) = self.spot_near(place, thing, &place.put(&at), last)?;
        let is_on = object.is_stacked() && !self.stack(place, center, drawer, thing).is_empty();
        Some(Goal {
            pose: place.put(&at),
            stack: is_on.then_some(center),
            zone: None,
            shelf: None,
        })
    }

    /// The thing whose latch a ray gets to before anything else, and how far that is.
    pub(in crate::xr) fn hit_latch(&self, place: &Pose, ray: Ray) -> Option<(ThingId, f32)> {
        let things = self.things.iter();
        let hits = things.filter_map(|(i, thing)| {
            let lock = thing.object.zone.as_ref()?.lock.as_ref()?;
            // A port has nothing to open or shut.
            if lock.node.is_none() && !thing.slot.ejects() {
                return None;
            }
            if thing.object.ejects_by_power() && thing.slot.holds().is_none() {
                return None;
            }
            if self.void.is_some() || !self.is_there(i) {
                return None;
            }
            let pose = self.pose(place, i);
            let inner = ray.within(&pose);
            let distance =
                scene::hit_box(lock.hit.min, lock.hit.max, 0.0, inner)? * pose.scale;
            (!self.hidden(place, None, distance, ray)).then_some((i, distance))
        });
        hits.min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// How far along a ray the computer's power switch is, if nothing is before it.
    pub(in crate::xr) fn hit_power(&self, place: &Pose, ray: Ray) -> Option<f32> {
        let hits = self.things.iter().filter_map(|(i, thing)| {
            let power = thing.object.power?;
            let ejects = thing.object.ejects_by_power() && thing.slot.holds().is_some();
            if ejects || self.void.is_some() || !self.is_there(i) {
                return None;
            }
            let pose = self.pose(place, i);
            let distance = scene::hit_box(power.min, power.max, 0.0, ray.within(&pose))? * pose.scale;
            (!self.hidden(place, None, distance, ray)).then_some(distance)
        });
        hits.min_by(f32::total_cmp)
    }

    /// Whether a ray gets to what has that `role` before anything else.
    pub(in crate::xr) fn hits(&self, place: &Pose, role: Role, ray: Ray) -> bool {
        let Some(distance) = self.hit(place, self.index(role), 0.0, ray) else {
            return false;
        };
        !self.hidden(place, Some(role), distance, ray)
            && self.hit_key(place, ray).is_none()
    }

    /// What the setup picker shows for a click on the monitor beside its picture, or on the keyboard
    /// beside its keys.
    pub(in crate::xr) fn setup(&self, place: &Pose, ray: Ray) -> Option<Setup> {
        if self.ray_to_window(ray).is_some() {
            return None;
        }
        let (thing, _) = self.nearest(place, None, 0.0, ray)?;
        match self.things[thing].object.role {
            Role::Screen if self.location.screen().is_none() => {
                let on_picture = || {
                    let hit = self.whole_screen(place).hit(ray);
                    hit.is_some_and(|(_, uv)| inside(uv))
                };
                (!self.picture || !on_picture()).then_some(Setup::Monitor(self.monitor_model))
            }
            Role::Keys => {
                let keyboard = self.pose_of(place, Role::Keys);
                let inner = ray.within(&keyboard);
                let near = |key: &scene::Key| key.is_near(KEY_GAP, inner);
                let on_keys = self.renderer.keys().iter().any(near);
                (!on_keys).then_some(Setup::Keyboard(self.keyboard_model))
            }
            _ => None,
        }
    }

    /// For the thing that a ray gets to, if the trigger or the stick does something with that.
    pub(in crate::xr) fn icon(&self, place: &Pose, ray: Ray) -> Option<Icon> {
        if self.ray_to_window(ray).is_some() {
            return None;
        }
        let (thing, _) = self.nearest(place, None, 0.0, ray)?;
        let own = &self.things[thing];
        match own.object.role {
            Role::Screen if self.picture => Some(Icon::Resize),
            Role::Mouse if self.drawer_of(thing).is_none() => Some(Icon::Mouse),
            Role::Joystick if !own.carried => Some(Icon::Joystick),
            _ if self.is_box(thing) && !self.on_shelf(thing) && self.hits_lid(place, thing, ray) => {
                Some(Icon::turning(self.lid_opens(thing)))
            }
            _ => {
                let owner = self.holder_of(thing).unwrap_or(thing);
                let browses = self.can_browse(owner) && self.shown_in_box(owner).is_some();
                browses.then_some(Icon::Browse)
            }
        }
    }
}
