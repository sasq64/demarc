//! What is kept for the next start: the places of the things and the sizes of the pictures.

use super::*;

const SIZES: (f32, f32) = (0.6, 2.0);
const SIZES_FILE: &str = "picture_sizes.json";
/// What a file has for where something was left.
pub(in crate::xr) fn written_place(pose: Option<Pose>) -> String {
    serde_json::json!({ "pose": pose.map(Pose::to_saved) }).to_string()
}

pub(in crate::xr) fn read_place(file: &[u8], head: Vec3) -> Option<Pose> {
    let saved: serde_json::Value = serde_json::from_slice(file).ok()?;
    // Older files are bare lists.
    let pose = if saved.is_array() {
        &saved
    } else {
        &saved["pose"]
    };
    let pose: Vec<f32> = serde_json::from_value(pose.clone()).ok()?;
    Pose::from_saved(&pose, head)
}

impl Room {
    /// The file beside `place_file` for something else.
    pub(in crate::xr) fn file(&self, name: &str) -> Option<PathBuf> {
        Some(self.place_file.as_ref()?.with_file_name(name))
    }

    /// Put the monitor where it was left, else in front of the head, and the
    /// rest where that was.
    pub(in crate::xr) fn first_place(&mut self, head: Pose) {
        let saved = |file: Option<PathBuf>| read_place(&std::fs::read(file?).ok()?, head.position);
        self.place = saved(self.place_file.clone()).or(Some(head.upright()));
        if let Some(file) = self.file(SIZES_FILE).and_then(|file| std::fs::read(file).ok()) {
            self.sizes = serde_json::from_slice(&file).unwrap_or_default();
        }
        for i in self.things.ids().collect::<Vec<_>>() {
            // The place of a file goes before that.
            if self.keeps_place(i) {
                let saved = saved(self.thing_file(&self.things[i]));
                self.restore(i, saved);
            }
        }
        self.tidy();
    }

    /// Have `thing` where it was `saved`, which for one in a drawer is with that shut.
    pub(in crate::xr) fn restore(&mut self, thing: ThingId, saved: Option<Pose>) {
        let at = self.place.zip(saved).map(|(place, saved)| saved.within(&place));
        self.things[thing].drawer = at.and_then(|at| {
            let middle = at.at(self.things[thing].object.bounds().middle());
            let is_in = |space: &Bounds| middle.cmpge(space.min).all() && middle.cmple(space.max).all();
            let mut drawers = crate::room::shapes(Location::Room).drawers.iter();
            Some((drawers.position(|drawer| is_in(&drawer.inside))?, at))
        });
        self.things[thing].pose = saved.filter(|_| self.things[thing].drawer.is_none());
    }

    /// Whether where it was left is kept: what is in a holder or a box goes by its file.
    pub(in crate::xr) fn keeps_place(&self, thing: ThingId) -> bool {
        let Thing { paper, media, home, .. } = &self.things[thing];
        home.is_none() && ((paper.is_none() && media.is_none()) || self.is_loose(thing))
    }

    /// The monitor has none: in the real room it is where the scene is. Nor has anything in the
    /// party's hall.
    pub(in crate::xr) fn thing_file(&self, thing: &Thing) -> Option<PathBuf> {
        let kept = thing.object.role != Role::Screen && self.location.has_desk();
        self.file(&format!("{}.json", thing.object.name()))
            .filter(|_| kept)
    }

    pub(in crate::xr) fn save_places(&self) {
        let things = self.things.ids().filter(|&i| self.keeps_place(i));
        let shut = |thing: &Thing| Some(self.place?.put(&thing.drawer?.1));
        // It comes out at the next start.
        let is_in_port = |thing: &Thing| thing.object.kind == Some(Kind::Cartridge) && thing.inside.is_some();
        let things = things.map(|i| &self.things[i]);
        let left = |thing: &Thing| shut(thing).or(thing.pose.filter(|_| !is_in_port(thing)));
        let things = things.map(|thing| (self.thing_file(thing), left(thing)));
        self.save_window();
        for (file, pose) in things.chain([(self.place_file.clone(), self.place)]) {
            let Some(file) = file else { continue };
            let saved = written_place(pose);
            if let Err(e) = std::fs::write(&file, saved) {
                tracing::warn!("{}: {e}", file.display());
            }
        }
    }

    /// How wide and high the picture is on this monitor, of what fits.
    pub(in crate::xr) fn picture_stretch(&self) -> (f32, f32) {
        let monitor = &self.things[self.index(Role::Screen)].object.id;
        let (x, y) = self.sizes.get(monitor).copied().unwrap_or((1.0, 1.0));
        (x.clamp(SIZES.0, SIZES.1), y.clamp(SIZES.0, SIZES.1))
    }

    /// Make it wider or higher, whichever `by` has more of.
    pub(in crate::xr) fn stretch_picture(&mut self, by: Vec2) {
        let (mut x, mut y) = self.picture_stretch();
        if by.x.abs() > by.y.abs() {
            x = (x + by.x).clamp(SIZES.0, SIZES.1);
        } else {
            y = (y + by.y).clamp(SIZES.0, SIZES.1);
        }
        let monitor = self.things[self.index(Role::Screen)].object.id.clone();
        self.sizes.insert(monitor, (x, y));
    }

    pub(in crate::xr) fn save_sizes(&self) {
        let Some(file) = self.file(SIZES_FILE) else { return };
        let saved = serde_json::json!(self.sizes).to_string();
        if let Err(e) = std::fs::write(&file, saved) {
            tracing::warn!("{}: {e}", file.display());
        }
    }

    /// Everything goes back to where it starts.
    pub(in crate::xr) fn forget_places(&mut self) {
        for thing in self.things.values_mut() {
            thing.pose = None;
            thing.drawer = None;
            thing.on = None;
            thing.fall = None;
        }
        self.fill_boxes();
    }
}
