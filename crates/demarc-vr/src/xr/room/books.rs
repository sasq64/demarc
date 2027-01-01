//! The documents: opening them, and their pages.

use super::*;

/// What a document has.
pub(in crate::xr) struct Paper {
    pub(in crate::xr) book: Book,
    /// As it was last drawn.
    pub(in crate::xr) shape: Shape,
    pub(in crate::xr) path: PathBuf,
    /// Of a page.
    pub(in crate::xr) size: (f32, f32),
    pub(in crate::xr) layout: Option<documents::Layout>,
    pub(in crate::xr) insert: documents::Insert,
    /// While it is open.
    pub(in crate::xr) reader: Option<Reader>,
    /// The pages that were last asked for.
    pub(in crate::xr) wanted: Vec<usize>,
    /// `book` has moved since `shape`.
    pub(in crate::xr) moved: bool,
    /// Its front and its back are to get sharper pictures.
    pub(in crate::xr) small: [bool; 2],
    /// How thick it is drawn, of its own thickness: less in a full holder.
    pub(in crate::xr) squeeze: f32,
}

impl Paper {
    /// Someone has let go of it, and it is not a box yet.
    pub(in crate::xr) fn is_closing(&self) -> bool {
        !self.book.is_open && !self.book.is_closed()
    }

    /// How thick it is drawn now, of its own thickness.
    pub(in crate::xr) fn part(&self) -> f32 {
        if self.book.is_closed() {
            self.squeeze
        } else {
            1.0
        }
    }

    #[cfg(test)]
    pub(in crate::xr) fn moves(&self) -> bool {
        self.book.moves()
    }
}

/// Where documents start on the desk.
pub(in crate::xr) const DOCUMENTS: Vec3 = Vec3::new(0.5, scene::DESK, -0.5);

/// A document of that `size`, which stays where it is until it is taken.
fn document_object(id: String, size: Vec3) -> &'static Object {
    let half = Vec3::new(size.x, 0.0, size.z) / 2.0;
    let max = half.with_y(size.y);
    let object = Object::made(id, Kind::Document, DOCUMENTS, Quat::IDENTITY, -half, max);
    Box::leak(Box::new(object))
}

impl Room {
    /// Put a document in the room, where it was left or where it starts.
    pub(in crate::xr) fn add_document(&mut self, xr: &Device, document: Document) -> Result<()> {
        let mut book =
            Book::new(document.size, document.pages, document.is_magazine).with(&document.look);
        book.has_spine = document.spine.is_some();
        let mut id = format!("{}-doc-{}", Object::MADE, document.id);
        while self.things.values().iter().any(|thing| thing.object.id == id) {
            id.push('-');
        }
        let object = document_object(id, book.bounds());
        let there = object.is_there(self.location, self.mixed, self.keyboard_model.id());
        let shape = book.shape();
        let thing = self.things.new_id();
        self.renderer
            .add_document(xr, thing, object, &document, &shape, there)?;
        let own = Thing {
            paper: Some(Paper {
                book,
                shape,
                path: document.path,
                size: document.size,
                layout: document.look.layout,
                insert: document.look.insert,
                reader: None,
                wanted: Vec::new(),
                moved: false,
                small: [document.has_small_covers; 2],
                squeeze: 1.0,
            }),
            ..Thing::new(object)
        };
        self.things.insert(thing, own);
        if let Err(e) = self.find_place(thing) {
            self.things.remove(thing);
            self.renderer.remove(thing);
            return Err(e);
        }
        // Else `first_place` does it.
        if !self.is_loose(thing) {
            return Ok(());
        }
        if let Some(head) = self.head.filter(|_| self.place.is_some()) {
            let file = self.thing_file(&self.things[thing]);
            let saved = file.and_then(|file| read_place(&std::fs::read(file).ok()?, head.position));
            self.reset(thing);
            if saved.is_some() {
                self.restore(thing, saved);
                if self.things[thing].drawer.is_none() {
                    self.slip_in(thing);
                }
                self.things[thing].fall = None;
                self.settle(thing);
            }
        }
        Ok(())
    }

    /// Open a document, or close it.
    pub(in crate::xr) fn open_book(&mut self, thing: ThingId, open: bool) {
        if let Some(paper) = &mut self.things[thing].paper {
            paper.book.is_open = open;
        }
    }

    pub(in crate::xr) fn has_open_book(&self, thing: ThingId) -> bool {
        self.things[thing]
            .paper
            .as_ref()
            .is_some_and(|paper| paper.book.is_open)
    }

    /// The open document that a ray gets to first, whether on its right side, and how far that is.
    pub(in crate::xr) fn hit_page(&self, place: &Pose, ray: Ray) -> Option<(ThingId, bool, f32)> {
        let (thing, distance) = self.nearest(place, None, 0.0, ray)?;
        if !self.has_open_book(thing) {
            return None;
        }
        let pose = self.pose(place, thing);
        let paper = self.things[thing].paper.as_ref()?;
        let (_, right) = paper
            .shape
            .hit(ray.within(&pose))?;
        Some((thing, right || paper.book.is_at_cover(), distance))
    }

    pub(in crate::xr) fn advance_books(&mut self, seconds: f32) {
        for (i, thing) in self.things.iter_mut() {
            let Some(paper) = &mut thing.paper else {
                continue;
            };
            let has_ended = paper.reader.as_ref().is_some_and(|reader| reader.has_ended);
            let ready = |page| has_ended || self.renderer.has_page(i, page);
            paper.moved |= paper.book.advance(seconds, ready);
        }
    }

    /// Show the documents as they are now, and get their pages.
    pub(in crate::xr) fn update_books(&mut self, xr: &Device) {
        for (i, thing) in self.things.iter_mut() {
            let Some(paper) = &mut thing.paper else {
                continue;
            };
            if paper.book.is_closed() {
                if paper.reader.take().is_some() {
                    self.renderer.keep_pages(i, &[]);
                    paper.wanted.clear();
                }
            } else {
                let new = || Reader::new(paper.path.clone(), paper.size, paper.layout, paper.insert);
                let reader = paper.reader.get_or_insert_with(new);
                let mut wanted = paper.book.wanted();
                let covers = [0, paper.book.pages().saturating_sub(1)];
                let covers = [0, 1].map(|side| (paper.small[side], covers[side]));
                let sharper: Vec<_> = covers
                    .iter()
                    .filter(|(small, _)| *small)
                    .map(|(_, page)| *page)
                    .collect();
                wanted.extend(&sharper);
                if wanted != paper.wanted {
                    let mut missing = self.renderer.keep_pages(i, &wanted);
                    missing.retain(|page| !sharper.contains(page));
                    reader.want(sharper.iter().copied().chain(missing).collect());
                    paper.wanted = wanted;
                }
                // One in a frame, as they are large.
                if let Some((page, picture)) = reader.take()
                    && paper.wanted.contains(&page)
                {
                    for (side, (small, own)) in covers.into_iter().enumerate() {
                        if small && own == page {
                            self.renderer.set_cover(xr, i, side == 1, &picture);
                            paper.small[side] = false;
                        }
                    }
                    self.renderer.add_page(xr, i, page, &picture);
                }
            }
            if std::mem::take(&mut paper.moved) {
                paper.shape = paper.book.shape();
                let part = paper.part();
                paper.shape.positions.iter_mut().for_each(|at| at.y *= part);
                let pages = Part::ALL.map(|part| paper.book.page(part));
                self.renderer
                    .bend(&xr.queue, i, &paper.shape, pages, paper.book.light());
            }
        }
    }
}
