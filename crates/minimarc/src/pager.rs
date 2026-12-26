//! The scroll position between the picker's page and the emulator's.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

const SNAP_TIME: Duration = Duration::from_millis(180);
/// How far back a release looks for the finger's speed.
const FLICK_WINDOW: Duration = Duration::from_millis(80);
/// Pages per second past which a release follows the finger's direction.
const FLICK_SPEED: f32 = 0.6;
/// Width of the strips beyond the pages until the screen's size is known, in pages.
const NEXT_WIDTH: f32 = 0.25;
/// How much of the strip may be out of view when it arms.
const NEXT_SLACK: f32 = 0.02;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Picker,
    Emulator,
}

impl Page {
    fn pos(self) -> f32 {
        match self {
            Page::Picker => 0.0,
            Page::Emulator => 1.0,
        }
    }
}

enum Motion {
    Rest,
    /// Where the finger has been, lately.
    Drag(VecDeque<(Instant, f32)>),
    Snap {
        from: f32,
        began: Instant,
    },
}

pub struct Pager {
    /// 0 at the picker, 1 at the emulator, beyond with a strip in view.
    pos: f32,
    /// How far the drag reaches.
    min: f32,
    max: f32,
    /// Where it rests or is heading; a drag leaves it until released.
    page: Page,
    motion: Motion,
    /// Width of the next-demo strip right of the emulator, and the quit strip
    /// left of the picker, in pages.
    pub next_width: f32,
}

impl Pager {
    pub fn new() -> Self {
        Self {
            pos: 0.0,
            min: 0.0,
            max: 1.0,
            page: Page::Picker,
            motion: Motion::Rest,
            next_width: NEXT_WIDTH,
        }
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn pos(&self) -> f32 {
        self.pos
    }

    pub fn moving(&self) -> bool {
        matches!(self.motion, Motion::Snap { .. })
    }

    pub fn resting(&self) -> bool {
        matches!(self.motion, Motion::Rest)
    }

    /// Be at `page` at once.
    pub fn jump(&mut self, page: Page) {
        self.page = page;
        self.pos = page.pos();
        self.motion = Motion::Rest;
    }

    pub fn go(&mut self, page: Page, now: Instant) {
        let heading = !matches!(self.motion, Motion::Drag(_)) && self.page == page;
        if heading {
            return;
        }
        self.tick(now);
        self.page = page;
        self.motion = Motion::Snap {
            from: self.pos,
            began: now,
        };
    }

    /// A finger took hold. `next`: there is a demo to go on to.
    pub fn grab(&mut self, now: Instant, next: bool) {
        self.tick(now);
        let next = next && self.page == Page::Emulator;
        let max = if next { 1.0 + self.next_width } else { 1.0 };
        self.min = self.pos.min(0.0);
        self.max = self.pos.max(max);
        self.motion = Motion::Drag(VecDeque::from([(now, self.pos)]));
    }

    /// A finger took hold of the picker, with nothing but quitting to its left.
    pub fn grab_quit(&mut self, now: Instant) {
        self.grab(now, false);
        self.min = -self.next_width;
        self.max = 0.0;
    }

    /// The finger moved `dx`, on a page `width` wide.
    pub fn drag(&mut self, dx: f32, width: f32, now: Instant) {
        let Motion::Drag(samples) = &mut self.motion else {
            return;
        };
        self.pos = (self.pos - dx / width).clamp(self.min, self.max);
        samples.push_back((now, self.pos));
        samples.retain(|(at, _)| now - *at <= FLICK_WINDOW);
    }

    /// Whether letting go now plays the next demo.
    pub fn armed(&self) -> bool {
        matches!(self.motion, Motion::Drag(_))
            && self.pos >= 1.0 + self.next_width * (1.0 - NEXT_SLACK)
    }

    /// Whether letting go now quits.
    pub fn quit_armed(&self) -> bool {
        matches!(self.motion, Motion::Drag(_)) && self.pos <= -self.next_width * (1.0 - NEXT_SLACK)
    }

    /// The finger lifted: head for a page.
    pub fn release(&mut self, now: Instant) {
        let Motion::Drag(samples) = &self.motion else {
            return;
        };
        let speed = samples
            .iter()
            .find(|(at, _)| now - *at <= FLICK_WINDOW)
            .map_or(0.0, |(at, pos)| {
                (self.pos - pos) / (now - *at).as_secs_f32().max(0.001)
            });
        let forward = if self.pos > 1.0 {
            true
        } else if speed.abs() >= FLICK_SPEED {
            speed > 0.0
        } else {
            self.pos >= 0.5
        };
        let page = if forward {
            Page::Emulator
        } else {
            Page::Picker
        };
        self.go(page, now);
    }

    /// Move on to `now`.
    pub fn tick(&mut self, now: Instant) -> f32 {
        if let Motion::Snap { from, began } = self.motion {
            let t = (now - began).as_secs_f32() / SNAP_TIME.as_secs_f32();
            let to = self.page.pos();
            if t >= 1.0 {
                self.pos = to;
                self.motion = Motion::Rest;
            } else {
                self.pos = from + (to - from) * (1.0 - (1.0 - t).powi(3));
            }
        }
        self.pos
    }
}

impl Default for Pager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "tests/pager_tests.rs"]
mod tests;
