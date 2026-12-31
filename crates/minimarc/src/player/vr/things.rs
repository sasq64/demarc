//! The things in the room by ids that stay theirs when others are gone.

use std::ops::{Index, IndexMut};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ThingId(u32);

/// Something for each thing, in the order they came.
pub(super) struct Things<T> {
    /// Of each of `own`, in rising order.
    ids: Vec<ThingId>,
    own: Vec<T>,
    next: u32,
}

impl<T> Things<T> {
    /// One that no thing has had, for `insert`.
    pub(super) fn new_id(&mut self) -> ThingId {
        self.next += 1;
        ThingId(self.next - 1)
    }

    /// Add the last one: `id` is newer than those of the others.
    pub(super) fn insert(&mut self, id: ThingId, own: T) {
        assert!(self.ids.last().is_none_or(|last| *last < id));
        self.next = self.next.max(id.0 + 1);
        self.ids.push(id);
        self.own.push(own);
    }

    pub(super) fn remove(&mut self, id: ThingId) -> T {
        let at = self.position(id);
        self.ids.remove(at);
        self.own.remove(at)
    }

    pub(super) fn get(&self, id: ThingId) -> Option<&T> {
        Some(&self.own[self.ids.binary_search(&id).ok()?])
    }

    /// Where it is in `values`, until one is removed.
    pub(super) fn position(&self, id: ThingId) -> usize {
        self.ids.binary_search(&id).expect("the thing is gone")
    }

    pub(super) fn len(&self) -> usize {
        self.own.len()
    }

    pub(super) fn ids(&self) -> impl DoubleEndedIterator<Item = ThingId> + ExactSizeIterator {
        self.ids.iter().copied()
    }

    pub(super) fn values(&self) -> &[T] {
        &self.own
    }

    pub(super) fn values_mut(&mut self) -> &mut [T] {
        &mut self.own
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (ThingId, &T)> {
        self.ids().zip(&self.own)
    }

    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = (ThingId, &mut T)> {
        self.ids.iter().copied().zip(&mut self.own)
    }

    /// The first that `is_it`.
    pub(super) fn find(&self, is_it: impl Fn(&T) -> bool) -> Option<ThingId> {
        self.iter().find(|(_, own)| is_it(own)).map(|(id, _)| id)
    }
}

impl<T> FromIterator<T> for Things<T> {
    fn from_iter<I: IntoIterator<Item = T>>(all: I) -> Self {
        let own: Vec<_> = all.into_iter().collect();
        let next = own.len() as u32;
        Self { ids: (0..next).map(ThingId).collect(), own, next }
    }
}

impl<T> Index<ThingId> for Things<T> {
    type Output = T;

    fn index(&self, id: ThingId) -> &T {
        &self.own[self.position(id)]
    }
}

impl<T> IndexMut<ThingId> for Things<T> {
    fn index_mut(&mut self, id: ThingId) -> &mut T {
        let at = self.position(id);
        &mut self.own[at]
    }
}

#[cfg(test)]
#[path = "../../tests/things_tests.rs"]
mod tests;
