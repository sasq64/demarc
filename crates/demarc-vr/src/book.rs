//! A document as a thing: a box while it is closed, and open a book of three parts, the pages
//! before, the leaf that is turned, and those after. A magazine has an edge where a book has a spine.
//!
//! Closed it lies on its back with the spine to the left, x to the right and the top of its
//! pages at -z. Open, the spine is in the middle.
//!
//! One that is folded lies on its lower half, turned for its cover to be upright: the crease is to the
//! left and its spine at the top. It unfolds before it opens. Let go while it is open it shuts onto its
//! cover, and its upper half folds up and over the lower one.

use std::f32::consts::PI;
use std::ops::Range;

use glam::{Quat, Vec2, Vec3};

use super::pack::SURFACE_SIZE;
use super::panel::Ray;
use crate::documents::Look;

/// How thick a sheet of two pages is, and one of a book's covers.
const SHEET: f32 = 0.0001;
const MAGAZINE_SHEET: f32 = 0.00008;
const COVER: f32 = 0.0012;
const THINNEST: f32 = 0.003;
/// Seconds to open it, and to turn a leaf.
const OPEN_TIME: f32 = 0.35;
const TURN_TIME: f32 = 0.55;
const UNFOLD_TIME: f32 = 0.9;
/// And for a leaf to come up a little, or lie down before one is turned back.
const CURL_TIME: (f32, f32) = (0.4, 0.08);
/// Where the bends of the pages are, of their width.
const BENDS: [f32; 7] = [0.0, 0.06, 0.15, 0.28, 0.45, 0.7, 1.0];
/// The leaf has this many between two of those.
const FINER: usize = 3;
const LEAF: usize = (BENDS.len() - 1) * FINER + 1;
/// Points from the top of a page down, and around the crease of a folded one.
const ROWS: usize = 5;
const CREASE: usize = 7;
/// How wide the crease is inside, of the thickness.
const CREASE_ROUND: f32 = 0.15;
/// How far each half comes up to the eyes, in radians, and its bow, of a page's width.
const RISE: f32 = 0.14;
const BOW: f32 = 0.025;
/// How much of the view it fills, and how far the pages' edges come up at most, of a page's width.
const FILL: f32 = 0.96;
const EDGE_RISE: f32 = 0.25;
/// How much the leaf is bent when it lies, and in the middle of its turn.
const CURL: f32 = 0.22;
const LAG: f32 = 1.5;
/// How much further its lower corner is then.
const CORNER: f32 = 0.09;
/// The leaf from what is under it.
const ABOVE: f32 = 0.0004;
/// How glossy paper is, unless its file says so. `scene.wgsl` has it too.
const GLOSS: f32 = 0.3;

/// The pictures of a book's surface, in the order they are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Part {
    /// The last of the pages before, the first of those after, and the leaf's two.
    Left,
    Right,
    Front,
    Back,
    /// The outside of the first page, the spine, and the outside of the last page.
    Cover,
    Spine,
    Rear,
    /// The sides of the sheets.
    Edges,
}

impl Part {
    pub(super) const ALL: [Self; 8] = [
        Self::Left,
        Self::Right,
        Self::Front,
        Self::Back,
        Self::Cover,
        Self::Spine,
        Self::Rear,
        Self::Edges,
    ];
}

pub(super) struct Book {
    /// Of a page.
    size: Vec2,
    pages: usize,
    is_magazine: bool,
    /// How thick a sheet is.
    sheet: f32,
    /// How much each cover adds to the sheets.
    cover: f32,
    /// The spine has a picture of its own.
    pub(super) has_spine: bool,
    /// Of each page.
    gloss: Vec<f32>,
    is_folded: bool,
    /// How far it is unfolded, of 1.
    unfolded: f32,
    /// It shuts onto its cover, and folds upwards.
    is_on_cover: bool,
    /// How many leaves are turned, at least one, and how many are to be. With none it is shut.
    at: f32,
    goal: usize,
    /// How many are to be without turning those between, once the pages there are ready.
    jump: Option<usize>,
    /// How far the leaf has come up, how far the book is open, and how much light it has, each of 1.
    curl: f32,
    open: f32,
    light: f32,
    /// Someone reads it.
    pub(super) is_open: bool,
}

/// The vertices of one, always as many and in the same order.
#[derive(Default)]
pub(super) struct Shape {
    pub(super) positions: Vec<Vec3>,
    pub(super) normals: Vec<Vec3>,
    /// As `pack::Mesh` has it.
    pub(super) surface: Vec<u8>,
    pub(super) indices: Vec<u16>,
    /// The indices of each of `Part::ALL`.
    pub(super) parts: Vec<Range<u32>>,
    /// From the top of a page to its lower end, from 0 to 1.
    rows: Vec<f32>,
    fold: Option<Fold>,
    /// Of what is added.
    gloss: f32,
}

/// Where the pages of a folded one are: `amount` of 1 around the crease, and `turned` of 1 from
/// where the cover is upright to where the pages are.
#[derive(Clone, Copy)]
struct Fold {
    amount: f32,
    turned: f32,
    /// As `Book::is_on_cover`.
    is_on_cover: bool,
    /// How much of the way it is kept above where it lies, of 1.
    lift: f32,
    size: Vec2,
    thick: f32,
}

impl Fold {
    /// The radius of the crease inside, and how much of the page is in it above the middle and below.
    fn crease(thick: f32) -> (f32, f32) {
        let round = CREASE_ROUND * thick;
        (round, PI * round / 2.0)
    }

    /// How wide, thick and high it is when it is folded.
    fn bounds(size: Vec2, thick: f32) -> Vec3 {
        let (round, bent) = Self::crease(thick);
        Vec3::new(size.y / 2.0 - bent + round + thick, 2.0 * (thick + round), size.x)
    }

    /// Where a point of the flat one is, and how it is turned there.
    fn place(&self, at: Vec3) -> (Vec3, Quat) {
        let (round, bent) = Self::crease(self.thick);
        // On its cover it is the upper half that bends, the other way.
        let over = |p: Vec3| {
            if self.is_on_cover { Vec3::new(p.x, self.thick - p.y, -p.z) } else { p }
        };
        let at = over(at);
        let along = (at.z + bent).clamp(0.0, 2.0 * bent);
        let angle = PI * self.amount * along / (2.0 * bent);
        let way = |angle: f32| Vec3::new(0.0, -angle.sin(), angle.cos());
        // The chord of an arc.
        let half = angle / 2.0;
        let chord = if half > 1e-4 { along * half.sin() / half } else { along };
        let rest = Vec3::Z * (at.z + bent).min(0.0) + way(angle) * (at.z - bent).max(0.0);
        let bend = Quat::from_rotation_x(angle);
        let on = over(Vec3::new(at.x, 0.0, -bent) + way(half) * chord + rest + bend * Vec3::Y * at.y);

        let folded = Self::bounds(self.size, self.thick);
        let middle = (folded.x - self.size.y) / 2.0;
        let (up, side) = if self.is_on_cover { (0.0, 1.0) } else { (self.thick + 2.0 * round, -1.0) };
        let lift = self.lift * self.size.y / 2.0 * (PI * self.amount).sin();
        let on = on + Vec3::new(0.0, up * self.amount + lift, side * middle * self.amount);
        let turn = Quat::from_rotation_y(side * PI / 2.0 * (1.0 - self.turned));
        // The lower edge stays in the hand.
        let up = Vec3::Z * (self.size.x - self.size.y) / 2.0 * self.turned;
        (turn * on + up, turn * bend)
    }
}

/// One of the halves: its paper from the spine out, and its outside.
struct Half {
    paper: Vec<Vec2>,
    outside: Vec<Vec2>,
}

fn smooth(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

fn towards(v: &mut f32, goal: f32, step: f32) {
    *v = if (goal - *v).abs() <= step { goal } else { *v + step.copysign(goal - *v) };
}

/// How thick a document is on a shelf.
pub(super) fn thickness(size: (f32, f32), pages: usize, is_magazine: bool, look: &Look) -> f32 {
    Book::new(size, pages, is_magazine).with(look).bounds().y
}

impl Book {
    pub(super) fn new(size: (f32, f32), pages: usize, is_magazine: bool) -> Self {
        Self {
            size: size.into(),
            pages,
            is_magazine,
            sheet: if is_magazine { MAGAZINE_SHEET } else { SHEET },
            cover: if is_magazine { 0.0 } else { COVER },
            has_spine: false,
            gloss: vec![GLOSS; pages],
            is_folded: false,
            unfolded: 0.0,
            is_on_cover: false,
            at: 1.0,
            goal: 0,
            jump: None,
            curl: 0.0,
            open: 0.0,
            light: 0.0,
            is_open: false,
        }
    }

    pub(super) fn with(mut self, look: &Look) -> Self {
        self.sheet = look.pages.thickness().unwrap_or(self.sheet);
        if let Some(cover) = look.cover.thickness() {
            // A magazine's is one of its sheets.
            self.cover = if self.is_magazine { (cover - self.sheet).max(0.0) } else { cover };
        }
        self.is_folded = look.layout.is_some();
        for (page, gloss) in self.gloss.iter_mut().enumerate() {
            let is_cover = page == 0 || page + 1 == self.pages;
            let paper = if is_cover { &look.cover } else { &look.pages };
            *gloss = paper.gloss().unwrap_or(*gloss);
        }
        self
    }

    pub(super) fn pages(&self) -> usize {
        self.pages
    }

    fn leaves(&self) -> usize {
        self.pages.div_ceil(2)
    }

    /// How many leaves can be turned, for no empty page to come after the last one. The back of a book, the outside
    /// of its cover, is not turned to.
    pub(super) fn last(&self) -> usize {
        let last = if self.is_magazine { self.pages / 2 } else { self.pages.saturating_sub(1) / 2 };
        last.max(1)
    }

    /// How wide, thick and high it is, closed.
    pub(super) fn bounds(&self) -> Vec3 {
        if self.is_folded {
            return Fold::bounds(self.size, self.thickness());
        }
        Vec3::new(self.size.x, self.thickness(), self.size.y)
    }

    /// Where the middle of its pages is now.
    pub(super) fn middle(&self) -> Vec3 {
        let turned = self.fold().map_or(0.0, |fold| fold.turned);
        Vec3::Z * (self.size.x - self.size.y) / 2.0 * turned
    }

    /// How far above it an eye sees all of it when it is open, with a view of half `tan`.
    pub(super) fn fit(&self, tan: Vec2) -> f32 {
        let half = Vec2::new(self.size.x, self.size.y / 2.0) / (tan * FILL);
        half.max_element() + EDGE_RISE * self.size.x + self.thickness()
    }

    /// Not folded.
    fn thickness(&self) -> f32 {
        let thinnest = if self.is_folded { THINNEST / 2.0 } else { THINNEST };
        (self.leaves() as f32 * self.sheet + 2.0 * self.cover).max(thinnest)
    }

    fn fold(&self) -> Option<Fold> {
        let amount = 1.0 - smooth(self.unfolded / 0.6);
        let turned = smooth((self.unfolded - 0.4) / 0.6);
        self.is_folded.then(|| Fold {
            amount,
            turned,
            is_on_cover: self.is_on_cover,
            lift: 1.0 - self.light(),
            size: self.size,
            thick: self.thickness(),
        })
    }

    fn rows(&self) -> Vec<f32> {
        let mut rows: Vec<_> = (0..ROWS).map(|row| row as f32 / (ROWS - 1) as f32).collect();
        if self.is_folded {
            let (_, bent) = Fold::crease(self.thickness());
            let part = |i: usize| 2.0 * i as f32 / (CREASE - 1) as f32 - 1.0;
            let crease = (0..CREASE).map(|i| 0.5 + bent * part(i) / self.size.y);
            rows.splice(ROWS / 2..=ROWS / 2, crease);
        }
        rows
    }

    /// The leaf that is turned, or would be next.
    fn leaf(&self) -> usize {
        self.at as usize
    }

    /// The page on a part, counted from 0. None if that is blank.
    pub(super) fn page(&self, part: Part) -> Option<usize> {
        let first = 2 * self.leaf();
        let page = match part {
            Part::Left => first.checked_sub(1)?,
            Part::Front => first,
            Part::Back => first + 1,
            Part::Right => first + 2,
            Part::Cover => 0,
            Part::Rear => self.pages.checked_sub(1)?,
            Part::Spine | Part::Edges => return None,
        };
        (page < self.pages).then_some(page)
    }

    /// Where `at` goes.
    fn end(&self) -> usize {
        self.goal.max(1)
    }

    /// The pages that the next turn shows, or opening it.
    fn next(&self) -> [Option<usize>; 2] {
        let first = 2 * self.leaf();
        let pages = if self.open < 1.0 {
            [first.checked_sub(1), Some(first)]
        } else if self.end() as f32 > self.at {
            [Some(first + 1), Some(first + 2)]
        } else if (self.end() as f32) < self.at {
            // Halfway back the leaf has been seen.
            [first.checked_sub(3), first.checked_sub(2)]
        } else {
            [None; 2]
        };
        pages.map(|page| page.filter(|page| *page < self.pages))
    }

    /// The pages that are to be there, the most urgent ones first.
    pub(super) fn wanted(&self) -> Vec<usize> {
        let seen = 2 * self.target().max(1) as isize;
        let order = [0, -1, 1, 2, 3, 4, -2, -3];
        let pages = order.into_iter().filter_map(|i| usize::try_from(seen + i).ok());
        let now = [Part::Left, Part::Front, Part::Back, Part::Right].map(|part| self.page(part));
        let pages = pages.filter(|page| *page < self.pages);
        let mut wanted = Vec::new();
        for page in self.next().into_iter().flatten().chain(pages).chain(now.into_iter().flatten()) {
            if !wanted.contains(&page) {
                wanted.push(page);
            }
        }
        wanted
    }

    /// Turn a leaf, or back. It may still be turning others.
    pub(super) fn turn(&mut self, next: bool) {
        let last = self.last();
        let goal = self.jump.as_mut().unwrap_or(&mut self.goal);
        *goal = if next { (*goal + 1).min(last) } else { goal.saturating_sub(1) };
    }

    /// How many leaves are to be turned in the end.
    pub(super) fn target(&self) -> usize {
        self.jump.unwrap_or(self.goal)
    }

    /// Open it with `leaf` of them turned.
    pub(super) fn jump(&mut self, leaf: usize) {
        let leaf = leaf.min(self.last());
        if self.jump.is_none() && leaf.abs_diff(self.goal) <= 1 {
            self.goal = leaf;
        } else {
            self.jump = Some(leaf);
        }
    }

    pub(super) fn is_jumping(&self) -> bool {
        self.jump.is_some()
    }

    /// The number of the left page with `leaf` of them turned, and how many there are.
    pub(super) fn number(&self, leaf: usize) -> String {
        format!("{} / {}", (2 * leaf).clamp(1, self.pages.max(1)), self.pages)
    }

    /// How much light it has to be read by, of 1.
    pub(super) fn light(&self) -> f32 {
        smooth(self.light)
    }

    /// Whether it is to be shut, with its cover up.
    pub(super) fn is_at_cover(&self) -> bool {
        self.goal == 0
    }

    /// Whether it looks like a box.
    pub(super) fn is_closed(&self) -> bool {
        self.open == 0.0 && !self.is_open && (!self.is_folded || self.unfolded == 0.0)
    }

    #[cfg(test)]
    pub(super) fn moves(&self) -> bool {
        let open = (self.is_open && self.goal > 0) as u32 as f32;
        let folds = self.is_folded && self.unfolded != open;
        self.is_jumping() || self.at != self.end() as f32 || self.open != open || folds
    }

    /// Whether it looks different after `seconds` more. A turn begins when the pages it shows are `ready`.
    pub(super) fn advance(&mut self, seconds: f32, ready: impl Fn(usize) -> bool) -> bool {
        let before = (self.at, self.curl, self.open, self.light, self.unfolded);
        let there = |leaf: usize| {
            let first = 2 * leaf.max(1) - 1;
            (first..self.pages.min(first + 2)).all(&ready)
        };
        let jumps = self.jump.take_if(|leaf| there(*leaf) || self.open == 0.0 && !self.is_open);
        if let Some(leaf) = jumps {
            self.goal = leaf;
            self.at = self.end() as f32;
            self.curl = 0.0;
        }
        let can_turn = self.next().into_iter().flatten().all(ready);
        towards(&mut self.light, self.is_open as u32 as f32, seconds / OPEN_TIME);
        let open = self.is_open && (self.goal > 0 || self.at > 1.0);
        // Only where it looks the same either way.
        if self.open == 1.0 || self.open == 0.0 && self.unfolded == 0.0 {
            self.is_on_cover = self.is_folded && !self.is_open && self.open == 1.0;
        }
        if self.is_folded && (open || self.open == 0.0) {
            towards(&mut self.unfolded, open as u32 as f32, seconds / UNFOLD_TIME);
        }
        let is_flat = !self.is_folded || self.unfolded == 1.0;
        if !open || self.open > 0.0 || can_turn && is_flat {
            towards(&mut self.open, open as u32 as f32, seconds / OPEN_TIME);
        }
        if self.is_closed() {
            // What was being turned lies where it was to go.
            self.at = self.end() as f32;
            self.curl = 0.0;
        }
        let leaf = self.leaf();
        let rests = self.at == leaf as f32;
        let waits = rests && !can_turn || self.is_open && self.open < 1.0;
        let goal = if waits { self.at } else { self.end() as f32 };
        let back = goal < leaf as f32;
        let (up, down) = CURL_TIME;
        let (curl, time) = if back || !open { (0.0, down) } else { (1.0, up) };
        towards(&mut self.curl, curl, seconds / time);
        // One that has come up lies down before the one before it is on it.
        if !(back && rests && self.curl > 0.0) {
            let speed = (goal - self.at).abs().max(1.0) / TURN_TIME;
            // It stops at each leaf, for the next one to start flat.
            let stop = if goal > self.at { leaf as f32 + 1.0 } else { (self.at.ceil() - 1.0).max(goal) };
            let stop = stop.clamp(goal.min(self.at), goal.max(self.at));
            towards(&mut self.at, stop, seconds * speed);
            if self.leaf() > leaf {
                self.curl = 0.0;
            }
        }
        jumps.is_some() || before != (self.at, self.curl, self.open, self.light, self.unfolded)
    }

    /// A half with `leaves` in it, the right one or the left one as that would be on the right.
    fn half(&self, leaves: f32) -> Half {
        let open = smooth(self.open);
        let (wide, all) = (self.size.x, self.thickness());
        let share = leaves / self.leaves().max(1) as f32;
        let cover = self.cover;
        let thick = cover + (all - 2.0 * cover) * share;
        // Where the outside and the paper are at the spine.
        let (outer, inner) = if self.is_magazine {
            let edge = mix(all / 2.0, 0.0, open);
            (edge, edge)
        } else {
            // The same for both halves.
            (0.0, mix(thick, all * 0.3, open))
        };
        let round = (0.006 + 2.5 * all).min(0.6 * wide);
        let bow = |s: f32| BOW * wide * open * (PI * s).sin();
        let height = |from: f32, to: f32, s: f32| {
            mix(from, to, (smooth(0.5 + s * wide / round / 2.0) - 0.5) * 2.0) + bow(s)
        };
        let mut half = Half { paper: Vec::new(), outside: Vec::new() };
        let mut last: Option<(f32, Vec2)> = None;
        for s in BENDS {
            let mut at = Vec2::new(0.0, height(inner, thick, s));
            if let Some((before, from)) = last {
                // The paper does not stretch.
                let long = (s - before) * wide;
                let up = (at.y - from.y).clamp(-0.9 * long, 0.9 * long);
                at = from + Vec2::new((long * long - up * up).sqrt(), up);
            }
            last = Some((s, at));
            half.paper.push(at);
            half.outside.push(Vec2::new(at.x, height(outer, 0.0, s).min(at.y)));
        }
        half
    }

    /// The left half and the right one where they are, and whether there is anything of each.
    fn halves(&self) -> [(Half, bool); 2] {
        let open = smooth(self.open);
        let (leaves, leaf) = (self.leaves(), self.leaf());
        let all = self.thickness();
        let (side, over) = if self.is_on_cover { (1.0, PI * (1.0 - open)) } else { (-1.0, 0.0) };
        let spine = Vec2::new(side * self.size.x / 2.0 * (1.0 - open), 0.0);
        let place = |half: Half, left: bool| {
            // Closed, the left one is upside down on the other.
            let turn = if left { PI * open - RISE * open } else { RISE * open };
            let hinge = Vec2::new(0.0, all / 2.0 * (1.0 - open));
            let turn = Vec2::from_angle(turn + over);
            let to = |p: Vec2| {
                let p = if left { Vec2::new(p.x, all * (1.0 - open) - p.y) } else { p };
                turn.rotate(p - hinge) + hinge + spine
            };
            Half {
                paper: half.paper.into_iter().map(to).collect(),
                outside: half.outside.into_iter().map(to).collect(),
            }
        };
        [
            (place(self.half(self.at), true), !self.is_magazine || leaf > 0),
            (place(self.half(leaves as f32 - self.at), false), !self.is_magazine || leaf + 1 < leaves),
        ]
    }

    /// The leaf from the spine out at one of `rows`, which lies on the right half's paper at first, and
    /// on the left one's when it is turned.
    fn bent_leaf(&self, left: &[Vec2], right: &[Vec2], row: f32) -> Vec<Vec2> {
        let turned = smooth(self.at.fract());
        let middle = (PI * turned).sin();
        let down = row - 0.5;
        let part = turned + CORNER * middle * middle * down;
        let mut at = right[0].lerp(left[0], turned);
        let mut out = vec![at];
        for i in 0..BENDS.len() - 1 {
            let (a, b) = (right[i + 1] - right[i], left[i + 1] - left[i]);
            // Up and over.
            let over = |angle: f32| (angle + PI / 2.0).rem_euclid(2.0 * PI) - PI / 2.0;
            let (from, to) = (over(a.to_angle()), over(b.to_angle()));
            let step = (BENDS[i + 1] - BENDS[i]) * self.size.x / FINER as f32;
            for j in 0..FINER {
                let s = mix(BENDS[i], BENDS[i + 1], (j as f32 + 0.5) / FINER as f32);
                let lift = CURL * self.curl * smooth(self.open) * (1.0 - turned) * s * s;
                let lag = LAG * middle * (0.35 - s);
                at += Vec2::from_angle(mix(from, to, part) + lift + lag) * step;
                out.push(at);
            }
        }
        out
    }

    pub(super) fn shape(&self) -> Shape {
        let lines = self.rows();
        let mut shape = Shape { rows: lines.clone(), fold: self.fold(), ..Shape::default() };
        // As the pages in the middle.
        let paper = self.gloss.get(self.pages / 2).copied().unwrap_or(GLOSS);
        let gloss = |part| self.page(part).map_or(paper, |page| self.gloss[page]);
        let [(left, has_left), (right, has_right)] = self.halves();
        let (z, all) = (self.size.y / 2.0, self.thickness());
        let back = |points: &[Vec2]| points.iter().rev().copied().collect::<Vec<_>>();
        let none = |points: Vec<Vec2>, there: bool| {
            if there { points } else { vec![points[0]; points.len()] }
        };
        let out: Vec<_> = BENDS.to_vec();
        let inwards: Vec<_> = BENDS.iter().rev().map(|s| 1.0 - s).collect();
        let along = |row: usize| mix(-z, z, lines[row]);
        let strip = |shape: &mut Shape, us: &[f32], points: &dyn Fn(usize) -> Vec<Vec2>| {
            shape.add_strip(us, &|row| (points(row), along(row)));
        };

        shape.gloss = gloss(Part::Left);
        strip(&mut shape, &inwards, &|_| none(back(&left.paper), has_left));
        shape.end_part();
        shape.gloss = gloss(Part::Right);
        strip(&mut shape, &out, &|_| none(right.paper.clone(), has_right));
        shape.end_part();

        let has_leaf = self.leaf() < self.leaves();
        let fine = (0..LEAF).map(|i| {
            let (bend, j) = (i / FINER, i % FINER);
            let next = BENDS.get(bend + 1).copied().unwrap_or(1.0);
            mix(BENDS[bend], next, j as f32 / FINER as f32)
        });
        let fine: Vec<_> = fine.collect();
        let rows: Vec<_> = lines.iter().map(|&row| {
            let leaf = self.bent_leaf(&left.paper, &right.paper, row);
            // Off the paper on either side.
            let off = mix(1.0, -1.0, self.at.fract()) * ABOVE * smooth(self.open);
            let normals = normals(&leaf);
            none(leaf.iter().zip(normals).map(|(p, n)| *p + n * off).collect(), has_leaf)
        }).collect();
        shape.gloss = gloss(Part::Front);
        strip(&mut shape, &fine, &|row| rows[row].clone());
        shape.end_part();
        let fine: Vec<_> = fine.iter().rev().map(|s| 1.0 - s).collect();
        shape.gloss = gloss(Part::Back);
        strip(&mut shape, &fine, &|row| back(&rows[row]));
        shape.end_part();

        shape.gloss = gloss(Part::Cover);
        strip(&mut shape, &out, &|_| none(left.outside.clone(), has_left));
        shape.end_part();
        // In the colour of the cover there, without a picture.
        let us = if self.has_spine { [0.0, 1.0] } else { [0.01, 0.01] };
        let spine = vec![right.outside[0], left.outside[0]];
        strip(&mut shape, &us, &|_| none(spine.clone(), has_left && has_right));
        shape.end_part();
        shape.gloss = gloss(Part::Rear);
        strip(&mut shape, &inwards, &|_| none(back(&right.outside), has_right));
        shape.end_part();
        shape.gloss = paper;

        for (half, is_left, there) in [(&left, true, has_left), (&right, false, has_right)] {
            let last = BENDS.len() - 1;
            let thick = half.paper[last].distance(half.outside[last]) / all;
            let mut side = vec![half.paper[last], half.outside[last]];
            if is_left {
                side.reverse();
            }
            shape.add_strip(&[0.0, thick], &|row| (none(side.clone(), there), along(row)));
            let (mut paper, mut outside) = (half.paper.clone(), half.outside.clone());
            if is_left {
                paper.reverse();
                outside.reverse();
            }
            shape.add_ends(&none(paper, there), &none(outside, there), z, all);
        }
        shape.end_part();
        shape
    }
}

/// Up from a line that goes to the right.
fn normals(points: &[Vec2]) -> Vec<Vec2> {
    let last = points.len() - 1;
    let way = |i: usize| (points[(i + 1).min(last)] - points[i.max(1) - 1]).normalize_or(Vec2::X);
    (0..=last).map(|i| way(i).perp()).collect()
}

impl Shape {
    pub(super) fn with_gloss(gloss: f32) -> Self {
        Self { gloss, ..Self::default() }
    }

    pub(super) fn add(&mut self, at: Vec3, normal: Vec3, tangent: Vec3, uv: Vec2) {
        let (at, turn) = self.fold.map_or((at, Quat::IDENTITY), |fold| fold.place(at));
        let (normal, tangent) = (turn * normal, turn * tangent);
        let fraction = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0) as i16;
        let vector = |v: Vec3, w: f32| [v.x, v.y, v.z, w].map(|v| fraction(v).to_le_bytes());
        self.positions.push(at);
        self.normals.push(normal);
        let start = self.surface.len();
        self.surface.extend(vector(normal, -(1.0 + self.gloss) / 2.0).into_iter().flatten());
        self.surface.extend(vector(tangent, 1.0).into_iter().flatten());
        self.surface.extend([uv.x, uv.y].into_iter().flat_map(f32::to_le_bytes));
        self.surface.resize(start + SURFACE_SIZE, 0);
    }

    /// What a line covers from the top of the pages down, seen from its left. `points` has it and its z for a row.
    fn add_strip(&mut self, us: &[f32], points: &dyn Fn(usize) -> (Vec<Vec2>, f32)) {
        let first = self.positions.len();
        let rows = self.rows.clone();
        for (row, &v) in rows.iter().enumerate() {
            let (line, z) = points(row);
            for ((p, n), u) in line.iter().zip(normals(&line)).zip(us) {
                let tangent = Vec3::new(n.y, -n.x, 0.0);
                self.add(p.extend(z), n.extend(0.0), tangent, Vec2::new(*u, v));
            }
        }
        let wide = us.len();
        for row in 0..rows.len() - 1 {
            for i in 0..wide - 1 {
                let at = |row: usize, i: usize| (first + row * wide + i) as u16;
                let corners = [at(row, i), at(row + 1, i), at(row, i + 1), at(row + 1, i + 1)];
                self.indices.extend([0, 1, 2, 2, 1, 3].map(|corner: usize| corners[corner]));
            }
        }
    }

    /// The sheets' sides at the top and the bottom of the pages, between two lines that go to the right.
    fn add_ends(&mut self, over: &[Vec2], under: &[Vec2], z: f32, all: f32) {
        for z in [-z, z] {
            let first = self.positions.len();
            for (a, b) in over.iter().zip(under) {
                let normal = Vec3::Z * z.signum();
                for (p, u) in [(a, 0.0), (b, a.distance(*b) / all)] {
                    self.add(p.extend(z), normal, Vec3::X, Vec2::new(u, 0.5));
                }
            }
            for i in 0..over.len() - 1 {
                let corners = [0, 1, 2, 3].map(|corner| (first + 2 * i + corner) as u16);
                let order = if z > 0.0 { [0, 1, 2, 2, 1, 3] } else { [0, 2, 1, 1, 2, 3] };
                self.indices.extend(order.map(|corner: usize| corners[corner]));
            }
        }
    }

    fn end_part(&mut self) {
        let start = self.parts.last().map_or(0, |part| part.end);
        self.parts.push(start..self.indices.len() as u32);
    }

    /// How far along a ray it is, and whether that is on its right side.
    pub(super) fn hit(&self, ray: Ray) -> Option<(f32, bool)> {
        let Ray { from, dir } = ray;
        let triangles = self.indices.as_chunks::<3>().0.iter();
        let hits = triangles.filter_map(|corners| {
            let [a, b, c] = corners.map(|i| self.positions[i as usize]);
            let (u, v) = (b - a, c - a);
            let across = dir.cross(v);
            let det = u.dot(across);
            if det.abs() < 1e-12 {
                return None;
            }
            let way = from - a;
            let x = way.dot(across) / det;
            let over = way.cross(u);
            let y = dir.dot(over) / det;
            let distance = v.dot(over) / det;
            (x >= 0.0 && y >= 0.0 && x + y <= 1.0 && distance > 0.0).then_some(distance)
        });
        let distance = hits.min_by(f32::total_cmp)?;
        Some((distance, ray.at(distance).x > 0.0))
    }
}

#[cfg(test)]
#[path = "tests/book_tests.rs"]
mod tests;
