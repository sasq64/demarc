//! What the trigger works by a click: in the room, and on the things in it.

use super::*;

/// The first of those that a ray gets to is the one that is worked, whichever is nearest.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(in crate::xr) enum Control {
    Lamp,
    /// By its switch, of `Shapes::lights`.
    Light(usize),
    /// Of `Shapes::drawers`.
    Drawer(usize),
    /// Of the zone of a thing.
    Latch(ThingId),
    /// The switch of a computer.
    Power,
    /// The waste bin, which is emptied.
    Trash,
    /// A note on the notice board.
    Note(ThingId, Click),
    /// Another seat, of `Shapes::seats`, or the desk.
    Seat(Option<usize>),
    /// To the rec room, or from there its stair; an exit of the party.
    Door,
}

impl Control {
    /// It takes one elsewhere, and what is before or in it goes first.
    pub(in crate::xr) fn is_way(self) -> bool {
        matches!(self, Self::Seat(_) | Self::Door)
    }

    /// The furniture can hide it.
    fn is_behind_blocks(self) -> bool {
        matches!(self, Self::Drawer(_) | Self::Door | Self::Trash | Self::Note(..))
    }
}

impl Room {
    /// The control that a ray gets to before any thing, and how far that is.
    pub(in crate::xr) fn hit_control(&self, place: &Pose, ray: Ray) -> Option<(Control, f32)> {
        if self.void.is_some() {
            return None;
        }
        let inner = ray.within(place);
        let fixed = if self.mixed { Vec::new() } else { self.fixtures(inner) };
        let fixed = fixed
            .into_iter()
            .filter(|&(control, distance)| !control.is_behind_blocks() || !self.behind_blocks(distance, inner));
        let fixed = fixed.map(|(control, distance)| (control, distance * place.scale));
        let things = self.things.ids().filter(|&i| self.is_there(i)).flat_map(|i| {
            let pose = self.pose(place, i);
            let own = ray.within(&pose);
            self.controls_of(i)
                .filter_map(move |(control, hit)| Some((control, scene::hit_box(hit.min, hit.max, 0.0, own)? * pose.scale)))
        });
        let things = things
            .filter(|&(control, distance)| !control.is_behind_blocks() || !self.behind_blocks(distance / place.scale, inner));
        let mut hits: Vec<_> = fixed.chain(things).collect();
        let kind = |control: &Control| std::mem::discriminant(control);
        hits.sort_by(|(a, near), (b, far)| {
            let by_distance = near.total_cmp(far);
            if kind(a) == kind(b) { by_distance } else { a.partial_cmp(b).unwrap_or(by_distance) }
        });
        hits.into_iter().find(|&(_, distance)| !self.hidden(place, None, distance, ray))
    }

    /// Whether the furniture is before what a ray gets to at `distance`, as the scene has it.
    pub(in crate::xr) fn behind_blocks(&self, distance: f32, ray: Ray) -> bool {
        let hides = |block: &scene::Block| {
            scene::hit_box(block.min, block.max, 0.0, ray).is_some_and(|own| own < distance - 0.001)
        };
        self.shapes.blocks.iter().any(hides)
    }

    /// Those of the drawn room that a ray goes through, and how far along it, as the scene has it.
    fn fixtures(&self, ray: Ray) -> Vec<(Control, f32)> {
        let shapes = self.shapes;
        let lights = shapes.lights.iter().enumerate();
        let lights = lights.filter_map(|(i, light)| Some((Control::Light(i), light.hit?)));
        let drawers = shapes.drawers.iter().enumerate().map(|(i, drawer)| {
            let out = drawer.slide * self.way_out(i);
            (Control::Drawer(i), Bounds { min: drawer.hit.min + out, max: drawer.hit.max + out })
        });
        let taken = self.seated.then_some(self.sit);
        let seats = shapes.seats().enumerate().filter(|&(i, _)| taken != Some(i));
        let seats = seats.map(|(i, seat)| (Control::Seat(Some(i)), seat.hit));
        let desk = taken.and_then(|i| shapes.seats().nth(i)).map(|seat| (Control::Seat(None), seat.desk));
        let doors = shapes.doors.iter().map(|door| (Control::Door, *door));
        let boxes = lights.chain(drawers).chain(seats).chain(desk).chain(doors);
        let hits = boxes.filter_map(|(control, hit)| Some((control, scene::hit_box(hit.min, hit.max, 0.0, ray)?)));
        let lamp = shapes.hit_lamp(ray).map(|distance| (Control::Lamp, distance));
        lamp.into_iter().chain(hits).collect()
    }

    /// Those that `thing` has now, each with what a ray hits it by.
    fn controls_of(&self, thing: ThingId) -> impl Iterator<Item = (Control, Bounds)> + use<> {
        let Thing { object, slot, .. } = &self.things[thing];
        let lock = object.zone.as_ref().and_then(|zone| zone.lock.as_ref());
        let (holds, is_shared) = (slot.holds().is_some(), object.ejects_by_power());
        // A port has nothing to open or shut.
        let latch = lock.filter(|lock| (lock.node.is_some() || slot.ejects()) && (holds || !is_shared));
        let power = object.power.filter(|_| !(holds && is_shared));
        let latch = latch.map(|lock| (Control::Latch(thing), lock.hit));
        let bin = object.bin.map(|hit| (Control::Trash, hit));
        let note = object.click.map(|click| (Control::Note(thing, click), note::bounds()));
        latch.into_iter().chain(power.map(|hit| (Control::Power, hit))).chain(bin).chain(note)
    }

    /// What a click on it does.
    pub(in crate::xr) fn control_icon(&self, control: Control) -> Option<Icon> {
        Some(match control {
            Control::Lamp => Icon::switching(self.lamp),
            Control::Light(light) => Icon::switching(self.lights[light - 1]),
            Control::Drawer(drawer) => Icon::turning(self.drawers[drawer].1),
            Control::Latch(owner) => return self.things[owner].slot.ejects().then_some(Icon::Eject),
            Control::Power => Icon::Power,
            Control::Trash => Icon::Trash,
            Control::Note(_, Click::Settings) => Icon::Settings,
            Control::Note(_, Click::Import) => Icon::Import,
            Control::Seat(_) | Control::Door => Icon::GoTo,
        })
    }
}
