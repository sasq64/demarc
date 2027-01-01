//! The hands, and what they carry.

use super::*;

/// How far a push of the stick turns the view, in radians.
pub(super) const VIEW_TURN: f32 = std::f32::consts::FRAC_PI_6;
/// How many leaves of a document a full push of the stick goes by in a second: at least so many, and
/// a part of all.
const LEAF_SPEED: (f32, f32) = (10.0, 0.35);
/// How long the grip is held to be more than a click.
const AIM_DELAY: f32 = 0.3;
/// How long a hand takes to close around something, and to open.
const GRIP_TIME: f32 = 0.15;
/// What a hand did last time.
#[derive(Default)]
pub(super) struct Held {
    /// The trigger was down.
    pub(super) down: bool,
    pub(super) gripping: bool,
    /// The grip was seen open. A controller that is picked up by its grip
    /// has to let go before that counts as `gripping`.
    pub(super) open: bool,
}

/// A fingertip on the phone or the dialog.
pub(super) struct Finger {
    pub(super) screen: Screen,
    /// Which of `Actions::hands`.
    pub(super) hand: usize,
    /// In the UI's pixels.
    pub(super) pos: (f64, f64),
    /// Where it went through the glass, as `Panel::find` has it.
    pub(super) start: Vec2,
    /// How far in it has been.
    pub(super) deepest: f32,
    /// Once it drags, how far it had come by then: the drag starts at `start`.
    pub(super) offset: Option<Vec2>,
}

/// A press of the grip by a hand that has something.
#[derive(Clone, Copy)]
pub(super) struct Press {
    /// How long it goes on, while it does.
    pub(super) seconds: Option<f32>,
    /// It is the one that took the thing.
    pub(super) first: bool,
}

impl Press {
    pub(super) const TAKES: Self = Self {
        seconds: Some(0.0),
        first: true,
    };

    /// How long it was, if it ends now.
    pub(super) fn step(&mut self, now: &Hand, gripping: bool, began: bool, seconds: f32) -> Option<f32> {
        if began {
            *self = Self {
                seconds: Some(0.0),
                first: false,
            };
        }
        // A controller that lies still goes idle: that lets go of nothing.
        if !now.tracked {
            self.seconds = None;
        } else if !gripping {
            return self.seconds.take();
        }
        if let Some(time) = &mut self.seconds {
            *time += seconds;
        }
        None
    }

    /// Whether what is moved is let go as it ends: a click takes it for good.
    pub(super) fn lets_go(&mut self, now: &Hand, gripping: bool, began: bool, seconds: f32) -> bool {
        let first = self.first;
        self.step(now, gripping, began, seconds)
            .is_some_and(|time| !first || time >= AIM_DELAY)
    }

    /// It may be a click that takes something.
    fn may_take(&self) -> bool {
        self.first && self.seconds.is_some_and(|time| time < AIM_DELAY)
    }

    pub(super) fn aims(&self) -> bool {
        !self.first && self.seconds.is_some_and(|time| time >= AIM_DELAY)
    }
}

/// Where what a hand moves goes when it is let go.
#[derive(Clone, Copy, Default)]
pub(super) struct Reach {
    /// The stick has sent it to where the hand points.
    pub(super) projected: bool,
    /// It is there.
    pub(super) out: bool,
    pub(super) target: Option<Goal>,
}

impl Reach {
    /// Where `thing` is, that the hand has at `held`, or `zone` has when that is near. Where it would
    /// go from beside the desk is shown.
    pub(super) fn follow(
        &mut self,
        room: &mut Room,
        place: &Pose,
        thing: ThingId,
        held: Pose,
        zone: Option<Pose>,
        hand: &Reaching,
    ) -> Pose {
        let Reaching {
            aim,
            stick,
            turn,
            home,
            press,
        } = hand;
        if stick.y.abs() > STICK_PUSH.max(stick.x.abs()) {
            self.projected = stick.y > 0.0;
        }
        let shows = zone.is_none() && !press.may_take() && !room.is_over(place, thing, &held);
        let aims = self.projected || shows;
        self.target = aims
            .then(|| room.target(place, thing, &held, *turn, aim.ray(), self.target))
            .flatten();
        let out = self.target.filter(|_| self.projected);
        let to = out.map(|goal| goal.pose).or(zone).unwrap_or(held);
        if out.is_some() != self.out {
            self.out = out.is_some();
            room.things[thing].fall = Some(Fall::new(room.pose(place, thing), &to));
        }
        if !self.out && shows {
            let goal = self.target.map(|goal| goal.pose);
            let goal = goal.or_else(|| room.home_goal(place, thing, &held, home));
            room.renderer.ghosts.extend(goal.map(|goal| (thing, goal)));
        }
        to
    }
}

/// What the hand does meanwhile.
pub(super) struct Reaching {
    pub(super) aim: Pose,
    pub(super) stick: Vec2,
    /// How far the thing is turned where it goes.
    pub(super) turn: f32,
    pub(super) home: Pose,
    pub(super) press: Press,
}

/// What the active hand has at a distance.
pub(super) struct Distant {
    /// Which of `Room::things`.
    pub(super) thing: ThingId,
    pub(super) grab: Grab,
    /// As `Carried::zone`.
    pub(super) zone: Option<(ThingId, bool)>,
    /// Where it was taken.
    pub(super) home: Pose,
    pub(super) press: Press,
    pub(super) reach: Reach,
}

/// What is in a hand, not at a distance.
pub(super) struct Carried {
    /// Which of `Room::things`.
    pub(super) thing: ThingId,
    pub(super) grab: Grab,
    /// The thing whose zone it has snapped to, and whether with its back up.
    pub(super) zone: Option<(ThingId, bool)>,
    pub(super) grip: hands::Grip,
    /// Where it was taken.
    pub(super) home: Pose,
    /// The hand aims at where it is to go, and how far it is turned there.
    pub(super) aims: bool,
    pub(super) turn: f32,
    pub(super) press: Press,
    pub(super) reach: Reach,
    /// The stick has turned a page, and is not back yet.
    pub(super) flicked: bool,
    /// How many leaves the stick has got to, while it looks for a page.
    pub(super) leafing: Option<f32>,
    /// It is where `Controls::view` shows all of it.
    pub(super) fits: bool,
}

/// Where what is carried would go.
#[derive(Clone, Copy)]
pub(super) struct Goal {
    pub(super) pose: Pose,
    /// The middle of the stack that it is on.
    pub(super) stack: Option<Vec2>,
    /// As `Carried::zone`.
    pub(super) zone: Option<(ThingId, bool)>,
    /// Its place in the bookcase, if it is there.
    pub(super) shelf: Option<Pose>,
    /// It is thrown in the bin.
    pub(super) trash: bool,
}

#[derive(Default)]
pub(super) struct Controls {
    pub(super) hands: [Held; 2],
    /// Which of `hands` points: the one whose trigger or grip was last
    /// pulled, or that last put something down.
    pub(super) active: usize,
    /// The panel the trigger was pulled on, until it is let go.
    pub(super) held: Option<Screen>,
    /// The keyboard's key that each hand has down.
    pub(super) keys: [Option<usize>; 2],
    pub(super) grab: Option<Distant>,
    /// What is in each hand. One with something does not point.
    pub(super) carried: [Option<Carried>; 2],
    /// How each hand holds or last held something, and how far it is closed around that, of 1.
    pub(super) grips: [Option<(hands::Grip, f32)>; 2],
    /// Where they are drawn.
    pub(super) joints: [Option<hands::Joints>; 2],
    /// The active hand slides the mouse with the trigger.
    pub(super) slide: Option<Grab>,
    pub(super) window: Option<floating::Hold>,
    /// Half of the window's view, as tangents: a document in the hand is in the middle of it.
    pub(super) view: Option<Vec2>,
    /// The disk box or the magazine holder that the active hand goes through with the trigger.
    pub(super) browse: Option<ThingId>,
    /// The one that the stick went through without the trigger, and where the hand pointed then.
    pub(super) cycles: Option<(ThingId, Vec3)>,
    /// The active hand plays the joystick where that lies, with the trigger.
    pub(super) plays: bool,
    /// The joystick is in the hands for a gamepad, and which of them hold it without a controller.
    pub(super) gamepad: bool,
    pub(super) empty: [bool; 2],
    /// The joystick's players have Space down.
    pub(super) space: bool,
    /// Each stick is to the side, and not back yet.
    pub(super) flicked: [bool; 2],
    /// Each stick is out of its middle.
    pub(super) pushed: [bool; 2],
    /// The active hand's stick sizes the picture, until it is back.
    pub(super) sizes: bool,
    /// How far the view is to turn to the left, until the headset or the window has done it.
    pub(super) turn: f32,
    /// Where the space is to be, as `Room::change_seat` has it, until the headset or the window has done it.
    pub(super) seat: Option<Pose>,
    /// A or X of each hand was down last time.
    pub(super) clicked: [bool; 2],
    /// Where that finger is, in the UI's pixels.
    pub(super) pos: (f64, f64),
    /// It has moved from where it came down.
    pub(super) dragging: bool,
    pub(super) finger: Option<Finger>,
    /// Where the fingertips were last time.
    pub(super) tips: [Option<Vec3>; 2],
    /// Where a dot shows them.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) dots: [Option<Vec3>; 2],
}

impl Controls {
    /// The active hand slides the mouse, or carries it.
    pub(super) fn has_mouse(&self, room: &Room) -> bool {
        let grab = self.grab.as_ref();
        self.slide.is_some()
            || grab.is_some_and(|own| room.things[own.thing].object.role == Role::Mouse)
    }

    /// Have the hands drawn as the controllers have them, and around what is in one.
    pub(super) fn move_hands(&mut self, room: &Room, actions: &Actions) {
        for (i, now) in actions.hands.iter().enumerate() {
            let slides = self.slide.is_some() && self.active == i;
            let holds = self.carried[i].as_ref().map(|carried| carried.grip);
            let holds = holds.or(slides.then_some(hands::Grip::Mouse));
            let plays = self.plays && self.active == i;
            let holds = holds.or(plays.then_some(hands::Grip::Buttons));
            let holds = holds.or((self.on_stick(room) == Some(i)).then_some(hands::Grip::Stick));
            let step = actions.seconds / GRIP_TIME;
            let part = self.grips[i].map_or(0.0, |(_, part)| part);
            self.grips[i] = match (holds, self.grips[i]) {
                (Some(grip), _) => Some((grip, (part + step).min(1.0))),
                (None, Some((grip, _))) if part > step => Some((grip, part - step)),
                _ => None,
            };
            self.joints[i] = now.joints;
            let (Some(aim), Some(palm)) = (now.aim, now.palm) else {
                continue;
            };
            let Some(shape) = room.renderer.hand_shape(i) else {
                continue;
            };
            let hand = Pose {
                position: palm,
                ..aim
            };
            let there = |joints: hands::Joints| joints.map(|joint| hand.put(&joint));
            let free = now
                .joints
                .unwrap_or_else(|| there(hands::idle(shape, i, now.select, now.grip)));
            self.joints[i] = Some(match self.grips[i] {
                Some((grip, part)) => {
                    let part = part * part * (3.0 - 2.0 * part);
                    let joints = grip.joints(shape, i);
                    let around = match (grip, room.place) {
                        (hands::Grip::Mouse, Some(place)) => {
                            let mouse = room.pose_of(&place, Role::Mouse);
                            joints.map(|joint| mouse.put(&joint))
                        }
                        (hands::Grip::Buttons, Some(place)) => {
                            let joystick = room.pose_of(&place, Role::Joystick);
                            joints.map(|joint| joystick.put(&joint))
                        }
                        (hands::Grip::Stick, Some(place)) => {
                            let joystick = room.pose_of(&place, Role::Joystick);
                            let stick = joystick.put(&room.renderer.stick_lean());
                            joints.map(|joint| stick.put(&joint))
                        }
                        _ => there(joints),
                    };
                    hands::between(&free, &around, part)
                }
                None => free,
            });
        }
    }

    /// Turn the view with the stick of a hand that has nothing.
    pub(super) fn turn_view(&mut self, room: &Room, actions: &Actions) {
        let aims = self.carried.iter().flatten().any(|carried| carried.aims);
        let busy = self.is_busy();
        for (i, now) in actions.hands.iter().enumerate() {
            let x = now.stick.x;
            let flick = x.abs() > STICK_PUSH.max(now.stick.y.abs());
            let holds = self.carried[i].is_some()
                || (busy && self.active == i)
                || (self.sizes && self.active == i)
                || self.on_stick(room) == Some(i);
            if flick && !self.flicked[i] && !holds && !aims && !room.mixed {
                self.turn -= VIEW_TURN * x.signum();
            }
            self.flicked[i] = flick || self.flicked[i] && x.abs() > DEAD_ZONE;
        }
    }

    /// The active hand is at something at a distance.
    pub(super) fn is_busy(&self) -> bool {
        self.held.is_some()
            || self.grab.is_some()
            || self.slide.is_some()
            || self.window.is_some()
            || self.browse.is_some()
            || self.plays
    }

    pub(super) fn is_carrying(&self) -> bool {
        self.carried.iter().any(Option::is_some)
    }

    /// Have what is in the other hand go to the one that is `to`.
    pub(super) fn pass_to(&mut self, room: &mut Room, place: &Pose, to: usize) {
        let Some(carried) = self.carried[1 - to].take() else {
            return;
        };
        let held = room.pose(place, carried.thing);
        let object = room.things[carried.thing].object;
        // `carry` has it go on from there to the hand.
        room.things[carried.thing].fall = Some(Fall::new(held, &held));
        self.carried[to] = Some(Carried {
            grab: carried.grip.grab(object, &held, to),
            zone: None,
            aims: false,
            turn: 0.0,
            press: Press::TAKES,
            reach: Reach::default(),
            leafing: None,
            ..carried
        });
    }

    /// Let go of all that is held. What is in a hand goes back.
    pub(super) fn put_back(&mut self, room: &mut Room) {
        self.window = None;
        self.browse = None;
        self.cycles = None;
        for carried in &mut self.carried {
            let Some(carried) = carried.take() else {
                continue;
            };
            room.things[carried.thing].carried = false;
            room.open_book(carried.thing, false);
            if let Some(place) = room.place {
                room.go_home(&place, carried.thing, carried.home);
            }
        }
        if let Some(Distant { thing, home, .. }) = self.grab.take()
            && let Some(place) = room.place
            && !room.slides(thing)
        {
            room.go_home(&place, thing, home);
        }
    }

    /// Which hand has the joystick, if that is not aiming it.
    fn joystick(&self, room: &Room) -> Option<usize> {
        self.carried.iter().position(|carried| {
            let carried = carried.as_ref().filter(|carried| !carried.aims);
            carried.is_some_and(|c| room.things[c.thing].object.role == Role::Joystick)
        })
    }

    pub(super) fn has_joystick(&self, room: &Room) -> bool {
        self.carried
            .iter()
            .flatten()
            .any(|c| room.things[c.thing].object.role == Role::Joystick)
    }

    /// Have the joystick in the hands when a gamepad is used, also in those that hold only that.
    pub(super) fn hold_gamepad(&mut self, room: &mut Room, actions: &mut Actions, pressed: bool) {
        self.gamepad = pressed || self.gamepad && self.has_joystick(room);
        let mut hands = actions.hands;
        let front = actions.head.map(Pose::upright);
        let empty = hands.map(|hand| self.gamepad && hand.away);
        for (hand, _) in hands.iter_mut().zip(empty).filter(|(_, empty)| *empty) {
            let aim = hand
                .bare
                .zip(front)
                .map(|(position, front)| Pose { position, ..front });
            *hand = Hand {
                aim,
                palm: hand.bare,
                joints: hand.joints,
                tip: hand.tip,
                tracked: aim.is_some(),
                ..Hand::default()
            };
        }
        if self.gamepad && !self.has_joystick(room) {
            self.plays = false;
            let stick = room.index(Role::Joystick);
            let free = |&i: &usize| self.carried[i].is_none() && hands[i].aim.is_some();
            let hand = [self.active, 1 - self.active].into_iter().find(free);
            if let Some(place) = room.place
                && let Some(i) = hand
                && let Some(aim) = hands[i].aim
                && room.void.is_none()
                && room.is_there(stick)
                && !self.is_busy()
            {
                let home = room.take_up(&place, stick);
                let palm = Pose {
                    position: hands[i].palm.unwrap_or(aim.position),
                    ..aim
                };
                self.take(room, &place, stick, i, &palm, home);
            } else {
                self.gamepad = false;
            }
        }
        let empty = empty.map(|empty| empty && self.gamepad);
        for i in 0..2 {
            // The grip that picks a controller up does not count.
            if self.empty[i] && !empty[i] {
                self.hands[i].open = false;
            }
        }
        self.empty = empty;
        if self.gamepad {
            actions.hands = hands;
        }
    }

    /// Have `thing` go into hand `i`, that is at `palm`.
    pub(super) fn take(
        &mut self,
        room: &mut Room,
        place: &Pose,
        thing: ThingId,
        i: usize,
        palm: &Pose,
        home: Pose,
    ) {
        let object = room.things[thing].object;
        let held = room.pose(place, thing);
        let grip = hands::Grip::of(object, &held);
        let grab = grip.grab(object, &held, i);
        let to = grab.follow(palm);
        room.things[thing].fall = Some(Fall::new(held, &to));
        room.things[thing].pose = Some(to);
        room.things[thing].carried = true;
        room.open_book(thing, true);
        self.carried[i] = Some(Carried {
            thing,
            grab,
            zone: None,
            grip,
            home,
            aims: false,
            turn: 0.0,
            press: Press::TAKES,
            reach: Reach::default(),
            flicked: true,
            leafing: None,
            fits: false,
        });
    }

    /// Which hand is on the stick of the joystick that the other one has.
    pub(super) fn on_stick(&self, room: &Room) -> Option<usize> {
        let other = 1 - self.joystick(room)?;
        (self.carried[other].is_none() && !self.is_busy()).then_some(other)
    }

    /// The hands that play the joystick in the hand.
    pub(super) fn players(&self, room: &Room) -> impl Iterator<Item = usize> + use<> {
        [self.joystick(room), self.on_stick(room)]
            .into_iter()
            .flatten()
    }

    /// Have what is in the hands go with them, onto the desk or into a drive, by the `grips` that
    /// began and the triggers that were pulled. `passed` is the hand that just got its thing from
    /// the other one.
    pub(super) fn carry(
        &mut self,
        room: &mut Room,
        place: &Pose,
        actions: &Actions,
        grips: [bool; 2],
        pulls: [bool; 2],
        passed: Option<usize>,
    ) -> Vec<Pointer> {
        let mut pointers = Vec::new();
        for i in 0..2 {
            let now = &actions.hands[i];
            let Some(mut carried) = self.carried[i].take() else {
                continue;
            };
            let object = room.things[carried.thing].object;
            let began = grips[i] && passed != Some(i);
            let (gripping, seconds) = (self.hands[i].gripping, actions.seconds);
            let sticks = room.uses_stick(carried.thing);
            let lets_go = if sticks {
                let first = carried.press.first;
                let ended = carried.press.step(now, gripping, began, seconds);
                ended.is_some_and(|time| {
                    !first && (time < AIM_DELAY || carried.reach.target.is_some())
                })
            } else {
                carried.press.lets_go(now, gripping, began, seconds)
            };
            if !now.tracked {
                (carried.aims, carried.reach.target) = (false, None);
                self.carried[i] = Some(carried);
                continue;
            }
            if lets_go {
                let Carried {
                    thing,
                    zone,
                    home,
                    reach,
                    ..
                } = carried;
                self.release(room, place, thing, zone, reach.target, home);
                let other = 1 - i;
                if !self.is_busy() && !grips[other] && !pulls[other] {
                    self.active = i;
                }
                continue;
            }
            let aims = if sticks {
                carried.press.aims()
            } else {
                carried.reach.projected
            };
            carried.aims = aims;
            if sticks && !aims {
                carried.turn = 0.0;
            }
            let (x, y) = (now.stick.x.abs(), now.stick.y.abs());
            let flick = x > STICK_PUSH.max(y);
            let leafs = y > if carried.leafing.is_some() {
                DEAD_ZONE
            } else {
                STICK_PUSH.max(x)
            };
            let mut note = None;
            if aims {
                carried.leafing = None;
            }
            if let Some(paper) = &mut room.things[carried.thing].paper
                && !aims
            {
                let (book, way) = (&mut paper.book, now.stick.y.signum());
                if leafs {
                    let leaves = book.leaves() as f32;
                    let part = ((y - DEAD_ZONE) / (1.0 - DEAD_ZONE)).min(1.0);
                    let step =
                        part * part * LEAF_SPEED.0.max(LEAF_SPEED.1 * leaves) * actions.seconds;
                    let target = book.target() as f32;
                    let at = if now.notches != 0.0 {
                        carried.leafing.unwrap_or(target) + now.notches
                    } else {
                        carried.leafing.unwrap_or(target + way) + way * step
                    };
                    carried.leafing = Some(at.clamp(0.0, leaves));
                } else if let Some(at) = carried.leafing.take() {
                    book.jump(at.round() as usize);
                } else if flick && !carried.flicked {
                    paper.book.turn(now.stick.x > 0.0);
                } else if pulls[i] {
                    paper.book.turn(true);
                }
                let at = carried.leafing.map(|at| at.round() as usize);
                let at = at.or(paper.book.is_jumping().then(|| paper.book.target()));
                note = at.map(|at| paper.book.number(at));
            }
            carried.flicked = flick || leafs || carried.flicked && x > DEAD_ZONE;
            let Some(aim) = now.aim else {
                self.carried[i] = Some(carried);
                continue;
            };
            let palm = Pose {
                position: now.palm.unwrap_or(aim.position),
                ..aim
            };
            let mut held = carried.grab.follow(&palm);
            let paper = room.things[carried.thing].paper.as_ref().filter(|_| !aims);
            let fitted = paper.zip(self.view).map(|(paper, view)| {
                let rotation = aim.rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
                let away = Vec3::NEG_Z * paper.book.fit(view);
                let middle = rotation * paper.book.middle();
                let position = aim.position + (aim.rotation * away - middle) * held.scale;
                Pose { position, rotation, ..held }
            });
            held = fitted.unwrap_or(held);
            if fitted.is_some() != carried.fits {
                carried.fits = fitted.is_some();
                let from = room.pose(place, carried.thing);
                room.things[carried.thing].fall = Some(Fall::new(from, &held));
            }
            let zone = room.drop_zone(place, carried.thing, &held);
            carried.zone = zone.map(|(owner, flipped, _)| (owner, flipped));
            if zone.is_none() && fitted.is_none() {
                let turned = place.rotation.inverse() * held.rotation;
                held = room.keep_above(place, held, object.foot(turned));
            }
            let near = zone.map(|(_, _, pose)| pose);
            if aims || carried.reach.target.is_some() {
                // The other stick turns what is aimed too, unless that hand needs it.
                let other = 1 - i;
                let free = aims && self.carried[other].is_none() && self.grab.is_none();
                let other = if free {
                    actions.hands[other].stick.x
                } else {
                    0.0
                };
                carried.turn += (push(now.stick.x, actions) + push(other, actions)) * TURN_SPEED;
            }
            let turn = carried.turn;
            let ray = aim.ray();
            let thing = carried.thing;
            if sticks {
                held = near.unwrap_or(held);
                carried.reach.target = aims
                    .then(|| {
                        room.target(place, thing, &held, turn, ray, carried.reach.target)
                    })
                    .flatten();
                room.renderer
                    .ghosts
                    .extend(carried.reach.target.map(|target| (thing, target.pose)));
            } else {
                let Carried { home, press, .. } = carried;
                let hand = Reaching {
                    aim,
                    stick: now.stick,
                    turn,
                    home,
                    press,
                };
                held = carried.reach.follow(room, place, thing, held, near, &hand);
            }
            if carried.reach.out {
                carried.zone = None;
            }
            room.things[thing].pose = Some(held);
            room.renderer.notes.extend(note.map(|note| (note, held)));
            let target = carried.reach.target;
            if aims || target.is_some() {
                let to = target.map(|target| target.pose.at(object.bounds().middle()));
                let to = to.unwrap_or(ray.at(BEAM_LENGTH));
                pointers.push(Pointer { from: ray.from, to, on: None, icon: None });
            }
            self.carried[i] = Some(carried);
        }
        pointers
    }

    /// Have what a hand had go to `target` or into `zone`, or fall.
    pub(super) fn release(
        &mut self,
        room: &mut Room,
        place: &Pose,
        thing: ThingId,
        zone: Option<(ThingId, bool)>,
        target: Option<Goal>,
        home: Pose,
    ) {
        room.things[thing].carried = false;
        room.open_book(thing, false);
        let is_open = |(owner, _): &(ThingId, bool)| room.things[*owner].slot.is_open();
        if room.is_binned(place, thing, target.as_ref()) {
            room.throw_away(place, thing, home);
            (self.browse, self.cycles) = (None, None);
        } else if let Some(target) = target {
            room.put(place, thing, target, home);
        } else if let Some((owner, flipped)) = zone.filter(is_open) {
            if room.things[owner].rack.is_some() {
                room.put_in(place, owner, thing, home, false);
            } else {
                room.insert(owner, thing, flipped);
            }
        } else if !room.slides(thing) {
            room.drop_from_hand(place, thing, home);
        } else {
            room.snap_to_desktop(thing);
        }
        room.follow_desktop();
        room.save_places();
    }
}

/// How far a stick at `v` goes in this frame.
pub(super) fn push(v: f32, actions: &Actions) -> f32 {
    if v.abs() < DEAD_ZONE {
        0.0
    } else {
        v * actions.seconds
    }
}
