//! What may be on what.

/// What a thing is to those on it and under it. In a stack, from the lowest up.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Layer {
    /// A computer that a monitor can stand on.
    Desktop,
    Monitor,
    Box,
    /// A box that is too narrow for anything on it.
    NarrowBox,
    Document,
    Floppy525,
    /// A 3.5" floppy or a tape.
    Small,
    /// The mouse or the joystick.
    Controller,
    Prop,
}

/// Where a thing is on another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Seat {
    /// In a stack, their middles over each other.
    Stacked,
    /// Where it was put.
    Loose(Loose),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Loose {
    /// How far beside the other its middle may be when it is let go.
    pub(super) margin: f32,
    /// How far it may stick out. Without, all of it is on the other, clear of what else is.
    pub(super) over: Option<f32>,
    /// It goes along when the other is taken, and does not fall.
    pub(super) follows: bool,
}

impl Layer {
    /// What it may be on, and where on that.
    fn rule(self) -> (&'static [Layer], Seat) {
        use Layer::*;
        let on_desktop = Loose { margin: 0.02, over: Some(super::drop::OVERHANG), follows: true };
        let anywhere = Loose { margin: 0.0, over: None, follows: false };
        match self {
            Desktop => (&[], Seat::Loose(anywhere)),
            Monitor => (&[Desktop], Seat::Loose(on_desktop)),
            Box | NarrowBox => (&[Box], Seat::Stacked),
            Document => (&[Box, Document], Seat::Stacked),
            Floppy525 => (&[Box, Document, Floppy525], Seat::Stacked),
            Small => (&[Box, Document, Floppy525, Small], Seat::Stacked),
            Controller => (&[Box, Document], Seat::Stacked),
            Prop => (&[Box, Document], Seat::Loose(anywhere)),
        }
    }

    pub(super) fn goes_on(self, other: Self) -> bool {
        self.rule().0.contains(&other)
    }

    pub(super) fn seat(self) -> Seat {
        self.rule().1
    }
}
