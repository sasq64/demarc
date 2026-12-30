//! The app in VR: a monitor, in the real room or a drawn one, with a hole for
//! the screen, over a layer with the emulator's picture, which the compositor
//! samples at the display's rate. The UI is the same on a phone. See
//! `docs/QUEST.md`.

use glam::{Quat, Vec2, Vec3};

use super::book::{Book, Part, Shape};
use super::drop::{Fall, Footprint, flat};
use super::made::Made;
use super::objects::{self, Bounds, Hold, Object, Role};
use super::pace::Pace;
use super::panel::{Grab, Panel, Pose, in_front, inside};
use super::zone::Slot;
use super::*;
use crate::disks::{self, Disk};
use crate::documents::library::Design;
use crate::documents::{self, Document, Reader};
use crate::places::Place;
use crate::settings::{Keyboard, Location, Monitor, Setup};
use crt::Crt;
#[cfg(not(target_os = "android"))]
use desktop::{Device, Target};
#[cfg(target_os = "android")]
use device::{Device, Target};
use floating::Floating;
use icons::{Icon, Icons};
use input::Input;
use library::Rack;
use render::Renderer;
use void::Void;

mod crt;
#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
mod device;
mod floating;
mod hands;
#[cfg(target_os = "android")]
mod headset;
mod icons;
mod input;
#[cfg(target_os = "android")]
mod keyboard;
mod library;
mod render;
mod reverb;
mod sound;
mod void;

#[cfg(not(target_os = "android"))]
pub use desktop::run;
#[cfg(target_os = "android")]
pub(super) use headset::run;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The picture goes on behind the monitor's frame, or the room shows between.
const OVERSCAN: f32 = 1.02;

const UI_PIXELS: (u32, u32) = (576, 1248);
/// For the distances a finger travels.
const UI_SCALE: f64 = 1.8;
/// For the size of the text.
const UI_POINT: f32 = 1.2;
/// A click this close to a key is not one on the case.
const KEY_GAP: f32 = 0.005;
/// What the monitor's screen counts as for a finger on it.
const TOUCH_PIXELS: (f32, f32) = (1280.0, 960.0);

/// What an emulator's mouse counts when the one on the table moves a metre.
const MOUSE_COUNTS: f32 = 6000.0;
/// And in a second with the stick pushed all the way.
const MOUSE_STICK_COUNTS: f32 = 500.0;

/// How long the beam is when it points at nothing.
const BEAM_LENGTH: f32 = 1.0;

/// What the stick does to what is held in a second: radians, and how many
/// times further away as a power of e.
const TURN_SPEED: f32 = 1.5;
const PUSH_SPEED: f32 = 1.2;
const DEAD_ZONE: f32 = 0.2;
/// How far a hand may turn, in radians, for the grip to still take the floppy that its stick got to.
const CYCLE_TURN: f32 = 0.05;
/// The eyes of someone at the desk of the drawn room, whose edge is at -0.48: the chin is just over it.
const DESK_EYES: Vec3 = Vec3::new(0.0, 0.0, -0.2);
/// How bright the desk lamp looks, 1 being as it was baked.
const LAMP_LEVEL: f32 = 0.4;
/// How far the stick is pushed for the joystick to go that way.
const STICK_PUSH: f32 = 0.5;
/// How far a push of the stick turns the view, in radians.
const VIEW_TURN: f32 = std::f32::consts::FRAC_PI_6;
/// How much of its size a full push of the stick gives the picture in a second, and the least and
/// the most it can have of what fits.
const SIZE_SPEED: f32 = 0.25;
const SIZES: (f32, f32) = (0.6, 2.0);
const SIZES_FILE: &str = "picture_sizes.json";
/// How many leaves of a document a full push of the stick goes by in a second: at least so many, and
/// a part of all.
const LEAF_SPEED: (f32, f32) = (10.0, 0.35);
/// How long the grip is held to be more than a click.
const AIM_DELAY: f32 = 0.3;
/// How far the desk may be from who puts something on it.
const PLACE_REACH: f32 = 4.0;
/// How far beside a stack, a drive or a holder one has to point to leave it, and for another of them.
const STICKY: f32 = 0.04;
const STICKY_BESIDE: f32 = 0.01;
/// How far under the desk's top a floppy is let go to be thrown away.
const THROWN: f32 = 0.3;
/// How long a hand takes to close around something, and to open.
const GRIP_TIME: f32 = 0.15;
/// The port of the core that the joystick is in.
const JOYSTICK_PORT: u32 = 0;
/// Up, down, left, right and fire.
const JOYSTICK_IDS: [u32; 5] = [
    libretro::RETRO_DEVICE_ID_JOYPAD_UP,
    libretro::RETRO_DEVICE_ID_JOYPAD_DOWN,
    libretro::RETRO_DEVICE_ID_JOYPAD_LEFT,
    libretro::RETRO_DEVICE_ID_JOYPAD_RIGHT,
    libretro::RETRO_DEVICE_ID_JOYPAD_B,
];

/// How far a finger goes before it drags, in the UI's pixels: a pull of the
/// trigger moves the ray.
const SLOP: f64 = 40.0;

/// How far a fingertip has to come off what it touches to let go.
const LIFT: f32 = 0.005;

/// How far a fingertip goes along the phone before it drags, and as far as it is in, up to
/// `SLANT`: nothing stops it at the glass, and it does not go in straight.
const TIP_SLOP: f32 = 0.008;
const SLANT: f32 = 0.015;
/// How far a tap has to come back out before it is over.
const RETREAT: f32 = 0.008;

/// How far beside a thing the grip still takes it.
const GRIP_MARGIN: f32 = 0.03;
/// Seconds a drawer takes to slide out.
const DRAWER_TIME: f32 = 0.5;

/// A share of a way, slow at both ends.
fn eased(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

/// How far something may stick out over the edge of the desk or a desktop, and on the desk how
/// much of its half.
const OVERHANG: f32 = 0.05;
const OVERHANG_PART: f32 = 0.8;

/// How far something may be under the floor of a drawer and still not be in the one below.
const SUNK: f32 = 0.03;

/// How near a hand takes what is in the other one, without pointing at it.
const HAND_REACH: f32 = 0.08;

/// How far apart the middles of floppies in one stack may be.
const STACKED: f32 = 0.005;
/// How far beside a desktop the middle of a monitor may be, and in the real room how far over or
/// under its top, to stand on it.
const TOP_MARGIN: f32 = 0.02;
const TOP_REACH: f32 = 0.15;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    /// On the monitor.
    Emulator,
    /// On the phone.
    Ui,
    /// In the air.
    Window,
}

/// One of the things in the room.
struct Thing {
    object: &'static Object,
    /// Where it was left, once it or something else has been moved. For what is in a slot, where
    /// the scene would be for it to start there.
    pose: Option<Pose>,
    /// The drawer it is in, one of `Shapes::drawers`, and where the scene has it with that shut. It then has no `pose`.
    drawer: Option<(usize, Pose)>,
    /// It is still on its way there.
    fall: Option<Fall>,
    /// What its zone has in it.
    slot: Slot,
    /// Which of the things it is in the zone of.
    inside: Option<usize>,
    /// It is in a hand.
    carried: bool,
    media: Option<Disk>,
    paper: Option<Paper>,
    /// Its place in the bookcase, as the scene has it. It is there while it has no `pose`.
    shelf: Option<Pose>,
    /// Of a magazine holder or a disk box.
    rack: Option<Rack>,
    /// Where it stands in the holder it is in, or on the desktop, as that has it.
    stand: Pose,
    /// Of a monitor: the desktop that it stands on, and moves with.
    on: Option<usize>,
    /// The holder it was taken from, until it is put somewhere.
    out_of: Option<usize>,
    /// Its place among the floppies of its box; those with the same go by name.
    order: usize,
}

/// What a document has.
struct Paper {
    book: Book,
    /// As it was last drawn.
    shape: Shape,
    path: PathBuf,
    /// Of a page.
    size: (f32, f32),
    layout: Option<documents::Layout>,
    /// While it is open.
    reader: Option<Reader>,
    /// The pages that were last asked for.
    wanted: Vec<usize>,
    /// `book` has moved since `shape`.
    moved: bool,
    /// Its front and its back are to get sharper pictures.
    small: [bool; 2],
    /// How thick it is drawn, of its own thickness: less in a full holder.
    squeeze: f32,
}

impl Paper {
    /// Someone has let go of it, and it is not a box yet.
    fn is_closing(&self) -> bool {
        !self.book.is_open && !self.book.is_closed()
    }

    /// How thick it is drawn now, of its own thickness.
    fn part(&self) -> f32 {
        if self.book.is_closed() {
            self.squeeze
        } else {
            1.0
        }
    }

    #[cfg(test)]
    fn moves(&self) -> bool {
        self.book.moves()
    }
}

impl Thing {
    fn new(object: &'static Object) -> Self {
        Self {
            object,
            pose: None,
            drawer: None,
            fall: None,
            slot: Slot::default(),
            inside: None,
            carried: false,
            media: None,
            paper: None,
            shelf: None,
            rack: None,
            stand: Pose::IDENTITY,
            on: None,
            out_of: None,
            order: 0,
        }
    }
}

impl Screen {
    /// What it is on, if on a thing.
    fn role(self) -> Option<Role> {
        match self {
            Self::Emulator => Some(Role::Screen),
            Self::Ui => Some(Role::Ui),
            Self::Window => None,
        }
    }
}

/// What a controller or a tracked hand does now. A hand only has its `tip`.
#[derive(Clone, Copy, Default)]
struct Hand {
    aim: Option<Pose>,
    /// Where what it holds is held.
    palm: Option<Vec3>,
    /// How it is bent, to draw it.
    joints: Option<hands::Joints>,
    select: bool,
    grip: bool,
    /// Whether `grip` is known.
    tracked: bool,
    /// A or X, and B or Y: the mouse's buttons, for the hand that has it. The first is also the
    /// joystick's.
    clicks: [bool; 2],
    stick: Vec2,
    /// Steps up or down with a mouse wheel, which `stick` has too.
    notches: f32,
    /// Of the index finger.
    tip: Option<Vec3>,
    /// There is no controller in it.
    away: bool,
    /// Where it is then, if the headset sees it.
    bare: Option<Vec3>,
}

/// What the user does in a frame.
#[derive(Clone, Copy, Default)]
struct Actions {
    hands: [Hand; 2],
    head: Option<Pose>,
    back: bool,
    /// Put the monitor in front of the eyes again, and the rest around it,
    /// all in their real size.
    summon: bool,
    /// How long the frame is.
    seconds: f32,
}

/// What a hand did last time.
#[derive(Default)]
struct Held {
    /// The trigger was down.
    down: bool,
    gripping: bool,
    /// The grip was seen open. A controller that is picked up by its grip
    /// has to let go before that counts as `gripping`.
    open: bool,
}

/// A fingertip on the phone.
struct Finger {
    /// Which of `Actions::hands`.
    hand: usize,
    /// In the UI's pixels.
    pos: (f64, f64),
    /// Where it went through the glass, as `Panel::find` has it.
    start: Vec2,
    /// How far in it has been.
    deepest: f32,
    /// Once it drags, how far it had come by then: the drag starts at `start`.
    offset: Option<Vec2>,
}

/// A press of the grip by a hand that has something.
#[derive(Clone, Copy)]
struct Press {
    /// How long it goes on, while it does.
    seconds: Option<f32>,
    /// It is the one that took the thing.
    first: bool,
}

impl Press {
    const TAKES: Self = Self {
        seconds: Some(0.0),
        first: true,
    };

    /// How long it was, if it ends now.
    fn step(&mut self, now: &Hand, gripping: bool, began: bool, seconds: f32) -> Option<f32> {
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
    fn lets_go(&mut self, now: &Hand, gripping: bool, began: bool, seconds: f32) -> bool {
        let first = self.first;
        self.step(now, gripping, began, seconds)
            .is_some_and(|time| !first || time >= AIM_DELAY)
    }

    /// It may be a click that takes something.
    fn may_take(&self) -> bool {
        self.first && self.seconds.is_some_and(|time| time < AIM_DELAY)
    }

    fn aims(&self) -> bool {
        !self.first && self.seconds.is_some_and(|time| time >= AIM_DELAY)
    }
}

/// Where what a hand moves goes when it is let go.
#[derive(Clone, Copy, Default)]
struct Reach {
    /// The stick has sent it to where the hand points.
    projected: bool,
    /// It is there.
    out: bool,
    target: Option<Goal>,
}

impl Reach {
    /// Where `thing` is, that the hand has at `held`, or `zone` has when that is near. Where it would
    /// go from beside the desk is shown.
    fn follow(
        &mut self,
        room: &mut Room,
        place: &Pose,
        thing: usize,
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
        let dir = aim.rotation * Vec3::NEG_Z;
        let aims = self.projected || shows;
        self.target = aims
            .then(|| room.target(place, thing, &held, *turn, aim.position, dir, self.target))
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
struct Reaching {
    aim: Pose,
    stick: Vec2,
    /// How far the thing is turned where it goes.
    turn: f32,
    home: Pose,
    press: Press,
}

/// What the active hand has at a distance.
struct Distant {
    /// Which of `Room::things`.
    thing: usize,
    grab: Grab,
    /// As `Carried::zone`.
    zone: Option<(usize, bool)>,
    /// Where it was taken.
    home: Pose,
    press: Press,
    reach: Reach,
}

/// What is in a hand, not at a distance.
struct Carried {
    /// Which of `Room::things`.
    thing: usize,
    grab: Grab,
    /// The thing whose zone it has snapped to, and whether with its back up.
    zone: Option<(usize, bool)>,
    grip: hands::Grip,
    /// Where it was taken.
    home: Pose,
    /// The hand aims at where it is to go, and how far it is turned there.
    aims: bool,
    turn: f32,
    press: Press,
    reach: Reach,
    /// The stick has turned a page, and is not back yet.
    flicked: bool,
    /// How many leaves the stick has got to, while it looks for a page.
    leafing: Option<f32>,
    /// It is where `Controls::view` shows all of it.
    fits: bool,
}

/// Where what is carried would go.
#[derive(Clone, Copy)]
struct Goal {
    pose: Pose,
    /// The middle of the stack that it is on.
    stack: Option<Vec2>,
    /// As `Carried::zone`.
    zone: Option<(usize, bool)>,
    /// Its place in the bookcase, if it is there.
    shelf: Option<Pose>,
}

#[derive(Default)]
struct Controls {
    hands: [Held; 2],
    /// Which of `hands` points: the one whose trigger or grip was last
    /// pulled, or that last put something down.
    active: usize,
    /// The panel the trigger was pulled on, until it is let go.
    held: Option<Screen>,
    /// The keyboard's key that each hand has down.
    keys: [Option<usize>; 2],
    grab: Option<Distant>,
    /// What is in each hand. One with something does not point.
    carried: [Option<Carried>; 2],
    /// How each hand holds or last held something, and how far it is closed around that, of 1.
    grips: [Option<(hands::Grip, f32)>; 2],
    /// Where they are drawn.
    joints: [Option<hands::Joints>; 2],
    /// The active hand slides the mouse with the trigger.
    slide: Option<Grab>,
    window: Option<floating::Hold>,
    /// Half of the window's view, as tangents: a document in the hand is in the middle of it.
    view: Option<Vec2>,
    /// The disk box or the magazine holder that the active hand goes through with the trigger.
    browse: Option<usize>,
    /// The one that the stick went through without the trigger, and where the hand pointed then.
    cycles: Option<(usize, Vec3)>,
    /// The active hand plays the joystick where that lies, with the trigger.
    plays: bool,
    /// The joystick is in the hands for a gamepad, and which of them hold it without a controller.
    gamepad: bool,
    empty: [bool; 2],
    /// The joystick's players have Space down.
    space: bool,
    /// Each stick is to the side, and not back yet.
    flicked: [bool; 2],
    /// Each stick is out of its middle.
    pushed: [bool; 2],
    /// The active hand's stick sizes the picture, until it is back.
    sizes: bool,
    /// How far the view is to turn to the left, until the headset or the window has done it.
    turn: f32,
    /// Where the space is to be, as `Room::change_seat` has it, until the headset or the window has done it.
    seat: Option<Pose>,
    /// A or X of each hand was down last time.
    clicked: [bool; 2],
    /// Where that finger is, in the UI's pixels.
    pos: (f64, f64),
    /// It has moved from where it came down.
    dragging: bool,
    finger: Option<Finger>,
    /// Where the fingertips were last time.
    tips: [Option<Vec3>; 2],
    /// Where a dot shows them.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    dots: [Option<Vec3>; 2],
}

impl Controls {
    /// The active hand slides the mouse, or carries it.
    fn has_mouse(&self, room: &Room) -> bool {
        let grab = self.grab.as_ref();
        self.slide.is_some()
            || grab.is_some_and(|own| room.things[own.thing].object.role == Role::Mouse)
    }

    /// Have the hands drawn as the controllers have them, and around what is in one.
    fn move_hands(&mut self, room: &Room, actions: &Actions) {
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
    fn turn_view(&mut self, room: &Room, actions: &Actions) {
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
    fn is_busy(&self) -> bool {
        self.held.is_some()
            || self.grab.is_some()
            || self.slide.is_some()
            || self.window.is_some()
            || self.browse.is_some()
            || self.plays
    }

    fn is_carrying(&self) -> bool {
        self.carried.iter().any(Option::is_some)
    }

    /// Have what is in the other hand go to the one that is `to`.
    fn pass_to(&mut self, room: &mut Room, place: &Pose, to: usize) {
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
    fn put_back(&mut self, room: &mut Room) {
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

    fn has_joystick(&self, room: &Room) -> bool {
        self.carried
            .iter()
            .flatten()
            .any(|c| room.things[c.thing].object.role == Role::Joystick)
    }

    /// Have the joystick in the hands when a gamepad is used, also in those that hold only that.
    fn hold_gamepad(&mut self, room: &mut Room, actions: &mut Actions, pressed: bool) {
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
    fn take(
        &mut self,
        room: &mut Room,
        place: &Pose,
        thing: usize,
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
    fn on_stick(&self, room: &Room) -> Option<usize> {
        let other = 1 - self.joystick(room)?;
        (self.carried[other].is_none() && !self.is_busy()).then_some(other)
    }

    /// The hands that play the joystick in the hand.
    fn players(&self, room: &Room) -> impl Iterator<Item = usize> + use<> {
        [self.joystick(room), self.on_stick(room)]
            .into_iter()
            .flatten()
    }

    /// Have what is in the hands go with them, onto the desk or into a drive, by the `grips` that
    /// began and the triggers that were pulled. `passed` is the hand that just got its thing from
    /// the other one.
    fn carry(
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
            let (from, dir) = (aim.position, aim.rotation * Vec3::NEG_Z);
            let thing = carried.thing;
            if sticks {
                held = near.unwrap_or(held);
                carried.reach.target = aims
                    .then(|| {
                        room.target(place, thing, &held, turn, from, dir, carried.reach.target)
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
                let to = to.unwrap_or(from + dir * BEAM_LENGTH);
                pointers.push(Pointer { from, to, on: None, icon: None });
            }
            self.carried[i] = Some(carried);
        }
        pointers
    }

    /// Have what a hand had go to `target` or into `zone`, or fall.
    fn release(
        &mut self,
        room: &mut Room,
        place: &Pose,
        thing: usize,
        zone: Option<(usize, bool)>,
        target: Option<Goal>,
        home: Pose,
    ) {
        let count = room.things.len();
        room.things[thing].carried = false;
        room.open_book(thing, false);
        let is_open = |(owner, _): &(usize, bool)| room.things[*owner].slot.is_open();
        if let Some(target) = target {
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
        if room.things.len() < count {
            // The things after a destroyed one have moved up.
            for other in self.carried.iter_mut().flatten() {
                other.thing -= (other.thing > thing) as usize;
            }
            if let Some(other) = &mut self.grab {
                other.thing -= (other.thing > thing) as usize;
            }
        }
        room.follow_desktop();
        room.save_places();
    }
}

/// How far a stick at `v` goes in this frame.
fn push(v: f32, actions: &Actions) -> f32 {
    if v.abs() < DEAD_ZONE {
        0.0
    } else {
        v * actions.seconds
    }
}

/// Where a hand points.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Pointer {
    from: Vec3,
    to: Vec3,
    /// Where a dot shows it, and what it lies on.
    on: Option<(Vec3, Quat)>,
    /// What is there in place of the dot.
    icon: Option<Icon>,
}

/// What things are put down on.
#[derive(Clone, Copy)]
struct Ground {
    /// Which of `Shapes::drawers`, or the desk or the nightstand.
    drawer: Option<usize>,
    /// The space in the drawer, or the top. The real room's desk has no end.
    space: Option<Bounds>,
    height: f32,
}

impl Ground {
    const ENDLESS: Self = Self { drawer: None, space: None, height: scene::DESK };

    fn top(top: Bounds) -> Self {
        Self { drawer: None, space: Some(top), height: top.max.y }
    }
}

struct Room {
    /// The real room shows around the monitor.
    mixed: bool,
    /// The desk lamp of the drawn room is on.
    lamp: bool,
    /// And the street's light, the wall lamp and the night light.
    lights: [bool; 3],
    /// How far out each of `Shapes::drawers` is, from 0 to 1, and whether it is on its way out.
    drawers: Vec<(f32, bool)>,
    /// One sits where one reads, not at the desk.
    seated: bool,
    /// Where the scene is, once the head has been found. In the real room it
    /// goes with the monitor.
    place: Option<Pose>,
    things: Vec<Thing>,
    /// Where the monitor was left, if it stays there.
    place_file: Option<PathBuf>,
    /// The setting as last drawn.
    brightness: i32,
    monitor_model: Monitor,
    keyboard_model: Keyboard,
    location: Location,
    /// Why a file could not be moved.
    failed: Option<String>,
    /// The Local folder.
    local: PathBuf,
    /// The release that runs, and where sets of floppies are to be once they do not.
    running: Option<EmuFile>,
    moves: Vec<(String, PathBuf)>,
    /// The documents that get ready.
    documents: std::sync::mpsc::Receiver<Document>,
    /// The part of the screen with the picture on it.
    emulator: Panel,
    ui: Panel,
    floating: Option<Floating>,
    /// The setup picker is open.
    void: Option<Void>,
    /// Where on the desk the create dialog was asked for, as the scene has it.
    create_at: Vec3,
    /// Where it was last.
    head: Option<Pose>,
    icons: Icons,
    emulator_target: Target,
    ui_target: Target,
    /// `ui_target` has been drawn: a layer without an image is an error.
    ui_drawn: bool,
    /// `emulator_target` has a picture.
    picture: bool,
    /// The finest level of it that is seen, and that was last drawn.
    level: u32,
    drawn_level: u32,
    /// How much of the target it takes up.
    picture_size: (u32, u32),
    /// How wide and high it is on each monitor, of what fits.
    sizes: std::collections::BTreeMap<String, (f32, f32)>,
    renderer: Renderer,
}

/// Where documents start on the desk.
const DOCUMENTS: Vec3 = Vec3::new(0.5, scene::DESK, -0.5);

/// A document of that `size`, which stays where it is until it is taken.
fn document_object(id: String, size: Vec3) -> &'static Object {
    let half = Vec3::new(size.x, 0.0, size.z) / 2.0;
    let max = half.with_y(size.y);
    let object = Object::made(id, Object::DOCUMENT, DOCUMENTS, Quat::IDENTITY, -half, max);
    Box::leak(Box::new(object))
}

/// What a file has for where something was left.
fn written_place(pose: Option<Pose>) -> String {
    serde_json::json!({ "pose": pose.map(Pose::to_saved) }).to_string()
}

fn read_place(file: &[u8], head: Vec3) -> Option<Pose> {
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
    fn new(xr: &Device) -> Result<Self> {
        let icons = Icons::new(xr)?;
        let emulator_target = Target::with_levels(xr, crt::PIXELS, crt::LEVELS)?;
        if let Err(e) = emulator_target.set_trilinear(xr) {
            tracing::warn!("{e}");
        }
        let mixed = Self::wants_mixed(xr);
        let crate::settings::Settings {
            monitor, keyboard, ..
        } = crate::settings::get();
        let location = Self::wanted_location(mixed);
        super::room::set_location(location);
        let objects = objects::chosen_at(location, monitor, keyboard);
        let things = objects.iter().map(|object| Thing::new(object));
        let mut room = Self {
            mixed,
            lamp: true,
            lights: [true, false, true],
            drawers: Vec::new(),
            seated: false,
            place: None,
            things: things.collect(),
            place_file: None,
            brightness: crate::settings::get().room_brightness,
            monitor_model: monitor,
            keyboard_model: keyboard,
            location,
            failed: None,
            local: crate::ui::local_dir(),
            running: None,
            moves: Vec::new(),
            documents: std::sync::mpsc::channel().1,
            emulator: Panel {
                center: scene::SCREEN_CENTER,
                rotation: Quat::IDENTITY,
                size: scene::SCREEN_SIZE,
            },
            ui: Panel {
                center: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                size: scene::PHONE_SCREEN,
            },
            floating: None,
            void: None,
            create_at: Vec3::ZERO,
            head: None,
            icons,
            emulator_target,
            ui_target: Target::new(xr, UI_PIXELS)?,
            ui_drawn: false,
            picture: false,
            level: 0,
            drawn_level: 0,
            picture_size: crt::PIXELS,
            sizes: Default::default(),
            renderer: Renderer::new(xr, mixed, objects)?,
        };
        room.add_library(xr);
        let floppies: Vec<_> = Place::all().flat_map(|place| disks::all(&place.dir(&room.local))).collect();
        for disk in floppies {
            if let Err(e) = room.add_disk(xr, &disk) {
                tracing::warn!("{}: {e:#}", disk.base);
            }
        }
        Ok(room)
    }

    fn wants_mixed(xr: &Device) -> bool {
        xr.has_passthrough() && crate::settings::get().mixed_reality
    }

    /// The real room is one's own.
    fn wanted_location(mixed: bool) -> Location {
        if mixed {
            Location::Room
        } else {
            crate::settings::get().location
        }
    }

    /// Follow the settings. Whether they had changed.
    fn update_scene(&mut self, xr: &Device) -> Result<bool> {
        let mixed = Self::wants_mixed(xr);
        let crate::settings::Settings {
            monitor, keyboard, ..
        } = crate::settings::get();
        let location = Self::wanted_location(mixed);
        if mixed == self.mixed
            && monitor == self.monitor_model
            && keyboard == self.keyboard_model
            && location == self.location
        {
            return Ok(false);
        }
        self.monitor_model = monitor;
        self.keyboard_model = keyboard;
        if location != self.location {
            // What was left on the bed is not in the hall.
            self.forget_places();
            self.location = location;
            super::room::set_location(location);
        }
        let objects = objects::chosen_at(location, monitor, keyboard);
        for (thing, object) in self.things.iter_mut().zip(&objects) {
            if !std::ptr::eq(thing.object, *object) {
                // Another one may not fit.
                thing.drawer = None;
            }
            thing.object = object;
        }
        self.mixed = mixed;
        let there: Vec<_> = (0..self.things.len()).map(|i| self.is_there(i)).collect();
        self.renderer.set_scene(xr, mixed, objects, &there)?;
        Ok(true)
    }

    /// The file beside `place_file` for something else.
    fn file(&self, name: &str) -> Option<PathBuf> {
        Some(self.place_file.as_ref()?.with_file_name(name))
    }

    /// Put the monitor where it was left, else in front of the head, and the
    /// rest where that was.
    fn first_place(&mut self, head: Pose) {
        let saved = |file: Option<PathBuf>| read_place(&std::fs::read(file?).ok()?, head.position);
        self.place = saved(self.place_file.clone()).or(Some(head.upright()));
        if let Some(file) = self.file(SIZES_FILE).and_then(|file| std::fs::read(file).ok()) {
            self.sizes = serde_json::from_slice(&file).unwrap_or_default();
        }
        for i in 0..self.things.len() {
            // The place of a file goes before that.
            if self.keeps_place(i) {
                let saved = saved(self.thing_file(&self.things[i]));
                self.restore(i, saved);
            }
        }
        self.tidy();
    }

    /// Have `thing` where it was `saved`, which for one in a drawer is with that shut.
    fn restore(&mut self, thing: usize, saved: Option<Pose>) {
        let at = self.place.zip(saved).map(|(place, saved)| saved.within(&place));
        self.things[thing].drawer = at.and_then(|at| {
            let middle = at.at(self.things[thing].object.bounds().middle());
            let is_in = |space: &Bounds| middle.cmpge(space.min).all() && middle.cmple(space.max).all();
            let mut drawers = super::room::shapes().drawers.iter();
            Some((drawers.position(|drawer| is_in(&drawer.inside))?, at))
        });
        self.things[thing].pose = saved.filter(|_| self.things[thing].drawer.is_none());
    }

    /// Put what was made in the room, where it starts.
    fn add(&mut self, xr: &Device, made: &Made) -> Result<()> {
        let is_same =
            |thing: &&Thing| thing.object.is_made() && thing.object.model == made.kind.model();
        let object = made.object(self.things.iter().filter(is_same).count());
        let there = object.is_there(self.mixed, self.keyboard_model.id());
        self.renderer.add(xr, object, made, there)?;
        self.things.push(Thing {
            media: made.medium.clone(),
            ..Thing::new(object)
        });
        Ok(())
    }

    /// Put a document in the room, where it was left or where it starts.
    fn add_document(&mut self, xr: &Device, document: Document) -> Result<()> {
        let mut book =
            Book::new(document.size, document.pages, document.is_magazine).with(&document.look);
        book.has_spine = document.spine.is_some();
        let mut id = format!("{}-doc-{}", Object::MADE, document.id);
        while self.things.iter().any(|thing| thing.object.id == id) {
            id.push('-');
        }
        let object = document_object(id, book.bounds());
        let there = object.is_there(self.mixed, self.keyboard_model.id());
        let shape = book.shape();
        self.renderer
            .add_document(xr, object, &document, &shape, there)?;
        self.things.push(Thing {
            paper: Some(Paper {
                book,
                shape,
                path: document.path,
                size: document.size,
                layout: document.look.layout,
                reader: None,
                wanted: Vec::new(),
                moved: false,
                small: [document.has_small_covers; 2],
                squeeze: 1.0,
            }),
            ..Thing::new(object)
        });
        let thing = self.things.len() - 1;
        if let Err(e) = self.find_place(thing) {
            self.things.pop();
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
                    self.let_go(thing, false);
                }
                self.things[thing].fall = None;
                self.settle(thing);
            }
        }
        Ok(())
    }

    /// Whether it is neither in the bookcase nor in a holder.
    fn is_loose(&self, thing: usize) -> bool {
        self.things[thing].shelf.is_none() && self.holder_of(thing).is_none()
    }

    /// Whether where it was left is kept: what is in a holder or a box goes by its file.
    fn keeps_place(&self, thing: usize) -> bool {
        let Thing { paper, media, .. } = &self.things[thing];
        (paper.is_none() && media.is_none()) || self.is_loose(thing)
    }

    /// Open a document, or close it.
    fn open_book(&mut self, thing: usize, open: bool) {
        if let Some(paper) = &mut self.things[thing].paper {
            paper.book.is_open = open;
        }
    }

    fn has_open_book(&self, thing: usize) -> bool {
        self.things[thing]
            .paper
            .as_ref()
            .is_some_and(|paper| paper.book.is_open)
    }

    /// The open document that a ray gets to first, whether on its right side, and how far that is.
    fn hit_page(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<(usize, bool, f32)> {
        let (thing, distance) = self.nearest(place, None, 0.0, from, dir)?;
        if !self.has_open_book(thing) {
            return None;
        }
        let pose = self.pose(place, thing);
        let paper = self.things[thing].paper.as_ref()?;
        let (_, right) = paper
            .shape
            .hit(pose.find(from), pose.rotation.inverse() * dir)?;
        Some((thing, right || paper.book.is_at_cover(), distance))
    }

    fn advance_books(&mut self, seconds: f32) {
        for (i, thing) in self.things.iter_mut().enumerate() {
            let Some(paper) = &mut thing.paper else {
                continue;
            };
            let has_ended = paper.reader.as_ref().is_some_and(|reader| reader.has_ended);
            let ready = |page| has_ended || self.renderer.has_page(i, page);
            paper.moved |= paper.book.advance(seconds, ready);
        }
    }

    /// Show the documents as they are now, and get their pages.
    fn update_books(&mut self, xr: &Device) {
        for (i, thing) in self.things.iter_mut().enumerate() {
            let Some(paper) = &mut thing.paper else {
                continue;
            };
            if paper.book.is_closed() {
                if paper.reader.take().is_some() {
                    self.renderer.keep_pages(i, &[]);
                    paper.wanted.clear();
                }
            } else {
                let new = || Reader::new(paper.path.clone(), paper.size, paper.layout);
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

    /// Put a floppy in the room, where it starts.
    fn add_disk(&mut self, xr: &Device, disk: &Disk) -> Result<()> {
        anyhow::ensure!(self.renderer.spare() > 0, "No room for more floppies");
        let made = Made::of(&self.named(disk.clone(), &[]))?;
        self.add(xr, &made)?;
        self.reset(self.things.len() - 1);
        Ok(())
    }

    /// Put the floppies that Create made of the release `id` where they started, but for one in a drive.
    /// Whether that is all of them.
    fn bring_back(&mut self, id: &str) -> bool {
        let is_own = |thing: &Thing| {
            thing.inside.is_none() && thing.media.as_ref().is_some_and(|disk| disk.id == id)
        };
        let own: Vec<_> = (0..self.things.len())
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

    /// Whether it is drawn: what is in a drive only with that.
    fn is_there(&self, thing: usize) -> bool {
        let Thing {
            object,
            inside,
            fall,
            drawer,
            ..
        } = &self.things[thing];
        let shows = |owner: usize| {
            self.things[owner].object.zone.is_some() || self.is_near(owner) && self.is_filled(owner)
        };
        object.is_there(self.mixed, self.keyboard_model.id())
            && (!self.on_shelf(thing) || self.has_bookcase())
            && drawer.is_none_or(|(drawer, _)| self.has_bookcase() && self.way_out(drawer) > 0.0)
            && inside.is_none_or(|owner| (shows(owner) || fall.is_some()) && self.is_there(owner))
    }

    /// Whether it lies where others may not, or on a stack.
    fn is_solid(&self, thing: usize) -> bool {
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
    fn mouth_of(&self, place: &Pose, thing: usize) -> Option<usize> {
        let at = self.rest(place, thing);
        let model = &self.things[thing].object.model;
        (0..self.things.len())
            .filter(|&owner| self.is_there(owner))
            .find(|&owner| {
                let zone = self.things[owner].object.zone.as_ref();
                zone.filter(|zone| zone.takes == *model)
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
    fn let_go(&mut self, thing: usize, destroy: bool) {
        let Some(place) = self.place else { return };
        let object = self.things[thing].object;
        if !object.rests || (self.mixed && object.role == Role::Screen) {
            return;
        }
        let over = self.is_over_desk(&place, thing);
        if over && self.land(&place, thing) {
            return;
        }
        if !over && destroy && object.is_medium() {
            self.destroy(thing);
        } else {
            self.reset(thing);
        }
    }

    fn is_over_desk(&self, place: &Pose, thing: usize) -> bool {
        self.is_over(place, thing, &self.rest(place, thing))
    }

    /// Whether `thing` is over the desk when it is at `at`.
    fn is_over(&self, place: &Pose, thing: usize, at: &Pose) -> bool {
        let middle = at.at(self.things[thing].object.bounds().middle());
        self.ground(place.find(middle)).is_some()
    }

    /// How far out a drawer is drawn, from 0 to 1.
    fn way_out(&self, drawer: usize) -> f32 {
        self.drawers.get(drawer).map_or(0.0, |&(out, _)| eased(out))
    }

    /// Where the space in a drawer is, if it is all the way out.
    fn drawer_space(&self, drawer: usize) -> Option<Bounds> {
        let own = &super::room::shapes().drawers[drawer];
        let is_out = !self.mixed && self.drawers.get(drawer) == Some(&(1.0, true));
        is_out.then(|| Bounds { min: own.inside.min + own.slide, max: own.inside.max + own.slide })
    }

    fn open_drawers(&self) -> impl Iterator<Item = Ground> {
        (0..super::room::shapes().drawers.len()).filter_map(|i| {
            let space = self.drawer_space(i)?;
            Some(Ground { drawer: Some(i), space: Some(space), height: space.min.y })
        })
    }

    /// What is let go at `at`, as the scene has it, falls on that.
    fn ground(&self, at: Vec3) -> Option<Ground> {
        if self.mixed {
            return Some(Ground::ENDLESS);
        }
        let top = scene::top_under(at);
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

    fn ground_under(&self, place: &Pose, thing: usize, at: &Pose) -> Ground {
        let middle = at.at(self.things[thing].object.bounds().middle());
        self.ground(place.find(middle)).unwrap_or(Ground::ENDLESS)
    }

    /// The first of the desk, the nightstand and the open drawers that a ray gets to, how far that is and where, as
    /// the scene has it.
    fn aimed_ground(&self, from: Vec3, dir: Vec3) -> Option<(f32, Vec3, Ground)> {
        let all: Vec<_> = if self.mixed {
            vec![Ground::ENDLESS]
        } else {
            scene::tops().map(Ground::top).chain(self.open_drawers()).collect()
        };
        let hits = all.into_iter().filter_map(|own| {
            let distance = (from.y - own.height) / -dir.y;
            let mut at = from + dir * distance;
            if let Some(space) = own.space {
                let end = at.clamp(space.min, space.max);
                let is_in = own.drawer.is_some() && scene::hit_box(space.min, space.max, 0.0, from, dir).is_some();
                if !is_in && (at.x, at.z) != (end.x, end.z) {
                    return None;
                }
                at = end;
            }
            (dir.y < 0.0 && distance > 0.0).then_some((distance, at, own))
        });
        hits.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Whether the front or the floor of a drawer that is out hides what a ray gets to at `distance`, as the scene has it.
    fn behind_drawer(&self, distance: f32, from: Vec3, dir: Vec3) -> bool {
        let drawers = super::room::shapes().drawers.iter().enumerate();
        let mut out = drawers.map(|(i, own)| (own, own.slide * self.way_out(i))).filter(|(_, out)| *out != Vec3::ZERO);
        out.any(|(own, out)| {
            let before = |min: Vec3, max: Vec3| {
                scene::hit_box(min + out, max + out, 0.0, from, dir).is_some_and(|own| own < distance - 0.001)
            };
            let floor = own.inside.min.y;
            before(own.hit.min, own.hit.max) || before(own.inside.min.with_y(floor - 0.005), own.inside.max.with_y(floor))
        })
    }

    /// Put `thing` where it starts, or beside what is there now, but one with files where those are.
    fn reset(&mut self, thing: usize) {
        self.things[thing].pose = None;
        self.things[thing].drawer = None;
        self.things[thing].on = None;
        self.things[thing].fall = None;
        if let Some(place) = self.place
            && self.is_over_desk(&place, thing)
        {
            self.land(&place, thing);
            self.things[thing].fall = None;
        }
        self.settle(thing);
    }

    /// Have `thing` go from where it is to `to`, and fall there.
    fn send(&mut self, place: &Pose, thing: usize, to: Pose) {
        let from = self.pose(place, thing);
        self.things[thing].fall = None;
        self.things[thing].on = None;
        self.things[thing].drawer = None;
        self.things[thing].pose = Some(to);
        self.let_go(thing, false);
        self.things[thing].fall = Some(Fall::new(from, &self.rest(place, thing)));
    }

    /// Have `thing` fall on the desk. False if there is no spot for it.
    fn land(&mut self, place: &Pose, thing: usize) -> bool {
        let from = self.rest(place, thing);
        let drawer = self.ground_under(place, thing, &from).drawer;
        let Some((center, at)) = self.spot(place, thing, &from) else {
            return false;
        };
        if self.things[thing].object.is_stacked() {
            self.restack(place, center, drawer, thing, Some(at));
        } else {
            self.move_to(place, thing, &at, drawer);
            if let Some(owner) = self.desktop_under(place, thing, &at) {
                self.stand_on(place, owner, thing, &at);
            }
        }
        true
    }

    /// The desktop that `thing` is over at `at`, as the scene has it, if it is a monitor.
    fn desktop_under(&self, place: &Pose, thing: usize, at: &Pose) -> Option<usize> {
        let object = self.things[thing].object;
        if object.role != Role::Screen || !object.rests {
            return None;
        }
        let center = Footprint::new(at, &object.bounds()).center;
        self.desktops()
            .find(|&i| self.footprint(place, i).grown(TOP_MARGIN).contains(center))
    }

    fn desktops(&self) -> impl Iterator<Item = usize> {
        (0..self.things.len()).filter(|&i| self.things[i].object.top.is_some() && self.is_there(i))
    }

    /// Where `thing`, over the desktop `owner` at `at`, stands on that, and its middle.
    fn on_top(&self, place: &Pose, owner: usize, thing: usize, at: &Pose) -> Option<(Vec2, Pose)> {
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
    fn stand_on(&mut self, place: &Pose, owner: usize, thing: usize, at: &Pose) {
        let stand = place.put(at).within(&self.rest(place, owner));
        self.things[thing].stand = stand;
        self.things[thing].on = Some(owner);
    }

    /// In the real room, where nothing falls: a monitor let go close to the top of a desktop stands on it.
    fn snap_to_desktop(&mut self, thing: usize) {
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
    fn follow_desktop(&mut self) {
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

    /// What the create dialog starts with when a ray gets to `thing`, a holder or a box, with its directory,
    /// or with none to a free place on the desk or the nightstand.
    fn create(
        &mut self,
        place: &Pose,
        thing: Option<usize>,
        from: Vec3,
        dir: Vec3,
    ) -> Option<(Option<PathBuf>, Design)> {
        if !self.has_bookcase() || self.void.is_some() {
            return None;
        }
        if let Some(thing) = thing {
            let owner = self.holder_of(thing).unwrap_or(thing);
            let (dir, design) = self.design_of(owner)?;
            return Some((Some(dir), design));
        }
        let (from, dir) = (place.find(from), place.rotation.inverse() * dir);
        let (distance, at, ground) = self.aimed_ground(from, dir)?;
        (ground.drawer.is_none() && distance * place.scale < PLACE_REACH).then(|| {
            self.create_at = at;
            (None, Design::default())
        })
    }

    /// Where on the desk, on the nightstand or in a drawer `thing` lands from `from`, as the scene has it, and the middle of that: on a
    /// stack if it is a floppy or a document over one, turned as that if it must, else on the nearest free spot.
    fn spot(&self, place: &Pose, thing: usize, from: &Pose) -> Option<(Vec2, Pose)> {
        self.spot_near(place, thing, from, None)
    }

    /// The same, where it does not leave the stack at `last` so soon.
    fn spot_near(
        &self,
        place: &Pose,
        thing: usize,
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

        let others = (0..self.things.len())
            .filter(|&i| i != thing && self.is_solid(i) && self.drawer_of(i) == ground.drawer);
        let (stacked, solid): (Vec<_>, Vec<_>) = others.partition(|&i| {
            let top = || self.rest(place, i).within(place).at(self.things[i].object.bounds().middle()).y + high / 2.0;
            object.stacks_with(self.things[i].object)
                && self.mouth_of(place, i).is_none()
                && (space.is_none() || has_room(top()))
        });
        let footprints = |things: Vec<usize>| -> Vec<_> {
            things
                .into_iter()
                .map(|i| self.footprint(place, i))
                .collect()
        };
        let (stacked, mut solid) = (footprints(stacked), footprints(solid));
        let shapes = super::room::shapes();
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

    fn thickness(&self, thing: usize, at: &Pose) -> f32 {
        let bounds = self.things[thing].object.bounds();
        (bounds.max.y - bounds.min.y) * at.scale
    }

    fn footprint(&self, place: &Pose, thing: usize) -> Footprint {
        Footprint::new(
            &self.rest(place, thing).within(place),
            &self.things[thing].object.bounds(),
        )
    }

    fn drawer_of(&self, thing: usize) -> Option<usize> {
        self.things[thing].drawer.map(|(drawer, _)| drawer)
    }

    /// What `thing` is on a stack with around `center`, on a top or in `drawer`, from the lowest up.
    fn stack(&self, place: &Pose, center: Vec2, drawer: Option<usize>, thing: usize) -> Vec<(usize, Pose)> {
        let mut stack: Vec<_> = (0..self.things.len())
            .filter(|&i| i != thing && self.is_solid(i) && self.drawer_of(i) == drawer)
            .filter(|&i| self.things[thing].object.stacks_with(self.things[i].object))
            .filter(|&i| self.mouth_of(place, i).is_none())
            .filter(|&i| self.footprint(place, i).center.distance(center) < STACKED)
            .map(|i| (i, self.rest(place, i).within(place)))
            .collect();
        stack.sort_by(|(_, a), (_, b)| a.position.y.total_cmp(&b.position.y));
        stack
    }

    /// Close up the stack around `center` without `thing`, or with that on top `at`.
    fn restack(&mut self, place: &Pose, center: Vec2, drawer: Option<usize>, thing: usize, at: Option<Pose>) {
        let mut stack = self.stack(place, center, drawer, thing);
        stack.extend(at.map(|at| (thing, at)));
        let height = || self.ground_under(place, thing, &self.rest(place, thing)).height;
        let mut height = drawer.map_or_else(height, |own| super::room::shapes().drawers[own].inside.min.y);
        for (i, mut at) in stack {
            let object = self.things[i].object;
            at.position.y += height - at.at(object.foot(at.rotation)).y;
            height += self.thickness(i, &at);
            self.move_to(place, i, &at, drawer);
        }
    }

    /// Have `thing` go to `at`, as the scene has it, on a top or in `drawer`.
    fn move_to(&mut self, place: &Pose, thing: usize, at: &Pose, drawer: Option<usize>) {
        let to = place.put(at);
        if self.rest(place, thing).is_near(&to) && self.drawer_of(thing) == drawer {
            return;
        }
        let from = self.pose(place, thing);
        let shut = drawer.map(|own| {
            let out = super::room::shapes().drawers[own].slide * self.way_out(own);
            (own, Pose { position: at.position - out, ..*at })
        });
        let own = &mut self.things[thing];
        own.fall = Some(Fall::new(from, &to));
        (own.pose, own.drawer) = (drawer.is_none().then_some(to), shut);
    }

    /// Put right what was left somewhere under other rules, or in another scene.
    fn tidy(&mut self) {
        let Some(place) = self.place else { return };
        self.stack_monitor(&place);
        (0..self.things.len()).for_each(|thing| self.settle(thing));
        if self.mixed {
            // There are no drawers to get them from.
            for thing in [Role::Keys, Role::Mouse].map(|role| self.index(role)) {
                if self.things[thing].drawer.is_some() {
                    self.reset(thing);
                }
            }
        }
        let mut things: Vec<_> = (0..self.things.len())
            .filter(|&i| {
                let Thing { object, pose, .. } = &self.things[i];
                object.is_stacked() || (!self.mixed && pose.is_some())
            })
            .filter(|&i| self.is_solid(i) && self.mouth_of(&place, i).is_none() && self.drawer_of(i).is_none())
            .map(|i| (i, place.find(self.rest(&place, i).position).y))
            .collect();
        // Each floppy goes on top of the rest.
        things.sort_by(|(_, a), (_, b)| a.total_cmp(b));
        for (thing, _) in things {
            self.let_go(thing, false);
        }
        for thing in &mut self.things {
            thing.fall = None;
        }
    }

    /// Take `thing` out of a stack, and what was at its own mouth falls.
    fn lift(&mut self, place: &Pose, thing: usize) {
        if self.is_solid(thing)
            && self.things[thing].object.is_stacked()
            && self.mouth_of(place, thing).is_none()
        {
            let center = self.footprint(place, thing).center;
            self.restack(place, center, self.drawer_of(thing), thing, None);
        }
        let floppies = (0..self.things.len()).filter(|&i| self.is_solid(i));
        let at_mouth: Vec<_> = floppies
            .filter(|&i| self.mouth_of(place, i) == Some(thing))
            .collect();
        for floppy in at_mouth {
            self.let_go(floppy, false);
            self.follow_file(place, floppy);
        }
    }

    /// Free `thing` from where it is, to be moved. That was at the pose returned.
    fn take_up(&mut self, place: &Pose, thing: usize) -> Pose {
        // They do not go along with the monitor.
        for i in 0..self.things.len() {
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
        self.take_out(place, thing);
        let own = &mut self.things[thing];
        if own.on.take().is_some() | own.drawer.take().is_some() {
            own.pose = Some(home);
        }
        home
    }

    /// A floppy is gone for good, and its set with the last one.
    fn destroy(&mut self, thing: usize) {
        if let Some(file) = self.thing_file(&self.things[thing]) {
            let _ = std::fs::remove_file(file);
        }
        let gone = self.things.remove(thing);
        self.renderer.remove(thing);
        for other in &mut self.things {
            other.slot.forget(thing);
        }
        let Some(media) = gone.media else { return };
        disks::remove(&media);
    }

    /// The monitor has none: in the real room it is where the scene is. Nor has anything in the
    /// party's hall.
    fn thing_file(&self, thing: &Thing) -> Option<PathBuf> {
        let kept = thing.object.role != Role::Screen && self.location == Location::Room;
        self.file(&format!("{}.json", thing.object.name()))
            .filter(|_| kept)
    }

    fn save_places(&self) {
        let things = (0..self.things.len()).filter(|&i| self.keeps_place(i));
        let shut = |thing: &Thing| Some(self.place?.put(&thing.drawer?.1));
        let things = things.map(|i| &self.things[i]);
        let things = things.map(|thing| (self.thing_file(thing), shut(thing).or(thing.pose)));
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
    fn picture_stretch(&self) -> (f32, f32) {
        let monitor = &self.things[self.index(Role::Screen)].object.id;
        let (x, y) = self.sizes.get(monitor).copied().unwrap_or((1.0, 1.0));
        (x.clamp(SIZES.0, SIZES.1), y.clamp(SIZES.0, SIZES.1))
    }

    /// Make it wider or higher, whichever `by` has more of.
    fn stretch_picture(&mut self, by: Vec2) {
        let (mut x, mut y) = self.picture_stretch();
        if by.x.abs() > by.y.abs() {
            x = (x + by.x).clamp(SIZES.0, SIZES.1);
        } else {
            y = (y + by.y).clamp(SIZES.0, SIZES.1);
        }
        let monitor = self.things[self.index(Role::Screen)].object.id.clone();
        self.sizes.insert(monitor, (x, y));
    }

    fn save_sizes(&self) {
        let Some(file) = self.file(SIZES_FILE) else { return };
        let saved = serde_json::json!(self.sizes).to_string();
        if let Err(e) = std::fs::write(&file, saved) {
            tracing::warn!("{}: {e}", file.display());
        }
    }

    /// Everything goes back to where it starts.
    fn forget_places(&mut self) {
        for thing in &mut self.things {
            thing.pose = None;
            thing.drawer = None;
            thing.on = None;
            thing.fall = None;
        }
        self.fill_boxes();
    }

    /// Which of `things` does that.
    fn index(&self, role: Role) -> usize {
        let index = self
            .things
            .iter()
            .position(|thing| thing.object.role == role);
        index.expect("one of each")
    }

    /// Where a thing is, with the scene at `place`.
    fn pose(&self, place: &Pose, thing: usize) -> Pose {
        let rest = self.rest(place, thing);
        self.things[thing]
            .fall
            .map_or(rest, |fall| fall.pose(&rest))
    }

    /// The same once it has fallen.
    fn rest(&self, place: &Pose, thing: usize) -> Pose {
        let Thing {
            object,
            pose,
            inside,
            shelf,
            stand,
            on,
            drawer,
            ..
        } = &self.things[thing];
        if let Some(owner) = self.holder_of(thing).or(*on) {
            return self.pose(place, owner).put(stand);
        }
        if let Some(owner) = *inside
            && let Some(zone) = &self.things[owner].object.zone
        {
            return zone.held(&self.pose(place, owner), &self.things[owner].slot);
        }
        if let Some((drawer, shut)) = drawer {
            let out = super::room::shapes().drawers.get(*drawer).map_or(Vec3::ZERO, |own| own.slide);
            let position = shut.position + out * self.way_out(*drawer);
            return place.put(&Pose { position, ..*shut });
        }
        pose.unwrap_or_else(|| place.put(&shelf.unwrap_or_else(|| object.start())))
    }

    fn poses(&self, place: &Pose) -> Vec<Pose> {
        (0..self.things.len())
            .map(|i| self.pose(place, i))
            .collect()
    }

    fn pose_of(&self, place: &Pose, role: Role) -> Pose {
        self.pose(place, self.index(role))
    }

    /// Where `held` gets with its `foot`: not through a drawn top or the floor of a drawer.
    fn keep_above(&self, place: &Pose, held: Pose, foot: Vec3) -> Pose {
        if self.mixed {
            return held;
        }
        let foot = held.at(foot);
        let at = place.find(foot);
        let at = match self.ground(at) {
            Some(own) if own.drawer.is_some() => at.with_y(at.y.max(own.height)),
            _ => scene::keep_above(at),
        };
        let position = held.position + place.at(at) - foot;
        Pose { position, ..held }
    }

    fn panel(&self, place: &Pose, screen: Screen) -> Panel {
        if screen == Screen::Ui
            && let Some(void) = &self.void
        {
            return void.buttons();
        }
        let (panel, role) = match screen {
            Screen::Emulator => (&self.emulator, Role::Screen),
            _ => (&self.ui, Role::Ui),
        };
        self.pose_of(place, role).panel(panel)
    }

    /// The part of `ui_target` that is seen, from the top left.
    fn ui_size(&self) -> (u32, u32) {
        if self.void.is_some() {
            void::PIXELS
        } else {
            UI_PIXELS
        }
    }

    /// Where a point on `screen` is, in pixels. The emulator's are left of
    /// the UI, off its key bar.
    fn pixel(&self, screen: Screen, uv: Vec2) -> (f64, f64) {
        let ui = self.ui_size();
        let (x, y) = match screen {
            Screen::Ui | Screen::Window => (uv.x * ui.0 as f32, uv.y * ui.1 as f32),
            Screen::Emulator => ((uv.x - 2.0) * TOUCH_PIXELS.0, uv.y * TOUCH_PIXELS.1),
        };
        (x as f64, y as f64)
    }

    /// Draw what `eyes` see from the scene at `place`, or of the setup picker, with the hands
    /// at `joints`. The picture is `lit`, see `Settings::black_frames`.
    fn draw(
        &mut self,
        xr: &Device,
        eyes: &[render::View],
        place: &Pose,
        joints: [Option<hands::Joints>; 2],
        lit: bool,
    ) -> Result<()> {
        if let Some(void) = &self.void {
            self.renderer.move_hands(&xr.queue, &void.place, joints);
            return self.renderer.draw_void(xr, eyes, void);
        }
        let poses = self.poses(place);
        self.renderer.window = self.window();
        for thing in 0..self.things.len() {
            let is_stored = self.holder_of(thing).is_some() || self.on_shelf(thing);
            self.renderer.set_use(thing, self.things[thing].carried, is_stored);
        }
        self.renderer.move_hands(&xr.queue, place, joints);
        self.renderer
            .draw(xr, eyes, place, &poses, self.picture && lit, !self.picture)
    }

    /// How far along a ray a thing is, with `margin` around it.
    fn hit(&self, place: &Pose, thing: usize, margin: f32, from: Vec3, dir: Vec3) -> Option<f32> {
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
        let distance = self.hit_whole(place, thing, margin, from, dir)?;
        let (at, turned) = (place.find(from), place.rotation.inverse() * dir);
        let hidden = in_drawer && self.behind_drawer(distance / place.scale, at, turned);
        (!hidden).then_some(distance)
    }

    /// The same, whatever is before it.
    fn hit_whole(&self, place: &Pose, thing: usize, margin: f32, from: Vec3, dir: Vec3) -> Option<f32> {
        let object = self.things[thing].object;
        let pose = self.pose(place, thing);
        let (from, dir) = (pose.find(from), pose.rotation.inverse() * dir);
        if self.is_box(thing) {
            return Some(self.hit_box(thing, from, dir)?.0 * pose.scale);
        }
        if let Some(paper) = self.things[thing]
            .paper
            .as_ref()
            .filter(|paper| paper.book.is_open)
        {
            return Some(paper.shape.hit(from, dir)?.0 * pose.scale);
        }
        // As far along it when both are squeezed the other way.
        let part = self.things[thing].paper.as_ref().map_or(1.0, Paper::part);
        let thick = Vec3::new(1.0, 1.0 / part, 1.0);
        Some(object.hit(margin, from * thick, dir * thick)? * pose.scale)
    }

    /// Whether a ray gets to a box or a holder, or to what is in it, also between those.
    fn points_in(&self, place: &Pose, owner: usize, from: Vec3, dir: Vec3) -> bool {
        let pose = self.pose(place, owner);
        let around = self.things[owner].object.bounds();
        let (at, turned) = (pose.find(from), pose.rotation.inverse() * dir);
        scene::hit_box(around.min, around.max, 0.0, at, turned).is_some()
            || (0..self.things.len())
                .filter(|&i| i == owner || self.holder_of(i) == Some(owner))
                .any(|i| self.hit(place, i, 0.0, from, dir).is_some())
    }

    /// The first thing along a ray but for `skip`, and how far that is. With none, the first that the
    /// ray passes by no more than `margin`.
    fn nearest(
        &self,
        place: &Pose,
        skip: Option<Role>,
        margin: f32,
        from: Vec3,
        dir: Vec3,
    ) -> Option<(usize, f32)> {
        let first = |margin: f32| {
            let things = self.things.iter().enumerate();
            let things = things.filter(|(_, thing)| Some(thing.object.role) != skip);
            things
                .filter_map(|(i, _)| Some((i, self.hit(place, i, margin, from, dir)?)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        first(0.0).or_else(|| first(margin).filter(|_| margin > 0.0))
    }

    /// Whether a thing but for `skip`, or the window, is in front of what a ray gets to at `distance`.
    fn hidden(
        &self,
        place: &Pose,
        skip: Option<Role>,
        distance: f32,
        from: Vec3,
        dir: Vec3,
    ) -> bool {
        let nearest = self.nearest(place, skip, 0.0, from, dir);
        nearest.is_some_and(|(_, other)| other <= distance)
            || self
                .ray_to_window(from, dir)
                .is_some_and(|(window, _)| window < distance)
    }

    /// The keyboard's key that a ray gets to, and how far that is.
    fn hit_key(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        if self.void.is_some() {
            return None;
        }
        let keyboard = self.pose_of(place, Role::Keys);
        let (at, turned) = (keyboard.find(from), keyboard.rotation.inverse() * dir);
        let (key, distance) = self.renderer.hit_key(at, turned)?;
        let distance = distance * keyboard.scale;
        let hidden = self.hidden(place, Some(Role::Keys), distance, from, dir);
        (!hidden).then_some((key, distance))
    }

    /// How far along a ray the desk lamp is, if nothing is before it.
    fn hit_lamp(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<f32> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let (at, turned) = (place.find(from), place.rotation.inverse() * dir);
        let distance = scene::hit_lamp(at, turned)? * place.scale;
        (!self.hidden(place, None, distance, from, dir)).then_some(distance)
    }

    /// How far along a ray the other seat is: the spot to read at, or from there the desk.
    fn hit_seat(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<f32> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let reading = super::room::shapes().reading.as_ref()?;
        let hit = if self.seated {
            reading.desk
        } else {
            reading.hit
        };
        let (at, turned) = (place.find(from), place.rotation.inverse() * dir);
        let distance = scene::hit_box(hit.min, hit.max, 0.0, at, turned)? * place.scale;
        (!self.hidden(place, None, distance, from, dir)).then_some(distance)
    }

    /// How far along a ray a door is: to the party, or from there an exit.
    fn hit_door(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<f32> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let shapes = super::room::shapes();
        let (at, turned) = (place.find(from), place.rotation.inverse() * dir);
        let hit = |min, max| scene::hit_box(min, max, 0.0, at, turned);
        let doors = shapes.doors.iter().filter_map(|door| hit(door.min, door.max));
        let distance = doors.min_by(f32::total_cmp)?;
        let mut blocks = shapes.blocks.iter().filter_map(|block| hit(block.min, block.max));
        let is_behind = blocks.any(|other| other < distance);
        let distance = distance * place.scale;
        (!is_behind && !self.hidden(place, None, distance, from, dir)).then_some(distance)
    }

    /// `update_scene` does the rest.
    fn go_through_door(&self) {
        let mut settings = crate::settings::get();
        settings.location = match self.location {
            Location::Room => Location::Tower,
            Location::Tower | Location::Floor => Location::Room,
        };
        crate::settings::set(settings);
    }

    /// Sit down in the other seat, with the wall lamp on where one reads. Where the space is then, as it sees the
    /// one that has the scene's origin at its own.
    fn change_seat(&mut self) -> Pose {
        self.seated ^= true;
        self.lights[1] |= self.seated;
        self.seat()
    }

    /// Where the space is for the seat one is in, also after a view reset.
    fn seat(&self) -> Pose {
        match &super::room::shapes().reading {
            Some(reading) if self.seated => {
                let rotation = Quat::from_rotation_y(reading.turn.to_radians());
                Pose::IDENTITY.within(&Pose {
                    position: reading.eyes,
                    rotation,
                    scale: 1.0,
                })
            }
            _ if !self.mixed && self.location == Location::Room => Pose::IDENTITY.within(&Pose {
                position: DESK_EYES,
                ..Pose::IDENTITY
            }),
            _ => Pose::IDENTITY,
        }
    }

    /// The light of `Shapes::lights` whose switch a ray gets to, and how far that is.
    fn hit_switch(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let (at, turned) = (place.find(from), place.rotation.inverse() * dir);
        let lights = super::room::shapes().lights.iter().enumerate();
        let hits = lights.filter_map(|(i, light)| {
            let hit = light.hit?;
            Some((
                i,
                scene::hit_box(hit.min, hit.max, 0.0, at, turned)? * place.scale,
            ))
        });
        let (light, distance) = hits.min_by(|a, b| a.1.total_cmp(&b.1))?;
        (!self.hidden(place, None, distance, from, dir)).then_some((light, distance))
    }

    /// The drawer of the room whose front a ray gets to, and how far that is.
    fn hit_drawer(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        if self.mixed || self.void.is_some() {
            return None;
        }
        let (at, turned) = (place.find(from), place.rotation.inverse() * dir);
        let shapes = super::room::shapes();
        let hits = shapes.drawers.iter().enumerate().filter_map(|(i, drawer)| {
            let out = drawer.slide * self.way_out(i);
            let (min, max) = (drawer.hit.min + out, drawer.hit.max + out);
            Some((i, scene::hit_box(min, max, 0.0, at, turned)?))
        });
        let (drawer, distance) = hits.min_by(|a, b| a.1.total_cmp(&b.1))?;
        let blocks = shapes.blocks.iter();
        let behind = blocks.filter_map(|block| scene::hit_box(block.min, block.max, 0.0, at, turned));
        let is_behind = behind.fold(f32::MAX, f32::min) < distance - 0.001;
        let distance = distance * place.scale;
        (!is_behind && !self.hidden(place, None, distance, from, dir)).then_some((drawer, distance))
    }

    /// Move the drawers on, and say how far out each is drawn.
    fn advance_drawers(&mut self, seconds: f32) -> Vec<f32> {
        self.drawers
            .resize(super::room::shapes().drawers.len(), (0.0, false));
        for (out, opens) in &mut self.drawers {
            let step = seconds / DRAWER_TIME;
            *out = (*out + if *opens { step } else { -step }).clamp(0.0, 1.0);
        }
        self.drawers.iter().map(|&(out, _)| eased(out)).collect()
    }

    /// The thing with an open zone that takes `thing` when it is carried to `held`, whether
    /// with its back up, and where it is then.
    fn drop_zone(&self, place: &Pose, thing: usize, held: &Pose) -> Option<(usize, bool, Pose)> {
        if let Some((owner, pose)) = self.near_holder(place, thing, held) {
            return Some((owner, false, pose));
        }
        let model = &self.things[thing].object.model;
        let owners = self.things.iter().enumerate().filter(|(i, _)| *i != thing);
        owners
            .filter(|(i, _)| self.is_there(*i))
            .filter(|(_, owner)| owner.slot.is_open() && owner.inside.is_none())
            .find_map(|(i, owner)| {
                let zone = owner
                    .object
                    .zone
                    .as_ref()
                    .filter(|zone| zone.takes == *model)?;
                let owner = self.pose(place, i);
                let flipped = zone.flipped(&owner, held.rotation);
                let pose = zone.pose(&owner, 0.0, flipped);
                let near = pose.position.distance(held.position) < zone.reach * pose.scale;
                near.then_some((i, flipped, pose))
            })
    }

    /// Whether `hand` takes `thing` out of the other one: it points at it, or is there.
    fn takes(&self, place: &Pose, thing: usize, hand: &Hand) -> bool {
        let Some(aim) = hand.aim else { return false };
        let dir = aim.rotation * Vec3::NEG_Z;
        let nearest = self.nearest(place, None, GRIP_MARGIN, aim.position, dir);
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
    fn uses_stick(&self, thing: usize) -> bool {
        let Thing { object, paper, .. } = &self.things[thing];
        object.role == Role::Joystick || paper.is_some()
    }

    /// The stick moves it closer or away, as it stays in the air.
    fn slides(&self, thing: usize) -> bool {
        let object = self.things[thing].object;
        !object.rests || (self.mixed && object.role == Role::Screen)
    }

    /// As `aimed`, but it takes more to leave `last` when that is a stack, a drive, a holder or the bookcase.
    #[allow(clippy::too_many_arguments)]
    fn target(
        &self,
        place: &Pose,
        thing: usize,
        held: &Pose,
        turn: f32,
        from: Vec3,
        dir: Vec3,
        last: Option<Goal>,
    ) -> Option<Goal> {
        let stack = last.and_then(|last| last.stack);
        let goal = self.aimed(place, thing, held, turn, from, dir, stack);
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
        self.stays(place, thing, held, &last, margin, from, dir)
            .or(goal)
    }

    /// `last`, in a drive, a holder or the bookcase, if a ray passes that by no more than `margin`.
    #[allow(clippy::too_many_arguments)]
    fn stays(
        &self,
        place: &Pose,
        thing: usize,
        held: &Pose,
        last: &Goal,
        margin: f32,
        from: Vec3,
        dir: Vec3,
    ) -> Option<Goal> {
        let Some((owner, _)) = last.zone else {
            let own = self.things[thing].shelf.as_ref();
            let case =
                super::shelf::target(super::room::shapes(), own).filter(|_| self.has_bookcase())?;
            let (from, dir) = (place.find(from), place.rotation.inverse() * dir);
            return scene::hit_box(case.min, case.max, margin, from, dir).map(|_| *last);
        };
        let own = self
            .things
            .get(owner)
            .filter(|_| owner != thing && self.is_there(owner))?;
        let at = self.pose(place, owner);
        own.object.hit(
            margin / at.scale,
            at.find(from),
            at.rotation.inverse() * dir,
        )?;
        if own.rack.is_some() {
            self.holder_goal(place, thing, owner)
        } else {
            self.drive_goal(place, thing, owner, held)
        }
    }

    /// Into the drive `owner`, if that is one for `thing`, open and empty.
    fn drive_goal(&self, place: &Pose, thing: usize, owner: usize, held: &Pose) -> Option<Goal> {
        let Thing { object, slot, .. } = &self.things[owner];
        let zone = object
            .zone
            .as_ref()
            .filter(|zone| zone.takes == self.things[thing].object.model)?;
        let mut others = (0..self.things.len()).filter(|&i| i != thing && self.is_solid(i));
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
        thing: usize,
        held: &Pose,
        turn: f32,
        from: Vec3,
        dir: Vec3,
        last: Option<Vec2>,
    ) -> Option<Goal> {
        let object = self.things[thing].object;
        let is_other =
            |i: usize| i != thing && self.holder_of(i) != Some(thing) && self.things[i].on != Some(thing);
        let others = (0..self.things.len()).filter(|&i| is_other(i) && self.things[i].object.rests);
        let hit = others
            .filter_map(|i| Some((i, self.hit(place, i, 0.0, from, dir)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some(goal) = hit.and_then(|(owner, _)| self.drive_goal(place, thing, owner, held)) {
            return Some(goal);
        }
        let ground = self.aimed_ground(place.find(from), place.rotation.inverse() * dir);
        let ground = ground.map(|(distance, at, _)| (distance * place.scale, at));
        if let Some(goal) =
            self.library_target(place, thing, hit, ground.map(|(distance, _)| distance), from, dir)
        {
            return Some(goal);
        }
        let hit = hit.map(|(_, distance)| (distance, place.find(from + dir * distance)));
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

    /// Have `thing` go from the hand to `target`.
    fn put(&mut self, place: &Pose, thing: usize, target: Goal, home: Pose) {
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
    fn drop_from_hand(&mut self, place: &Pose, thing: usize, home: Pose) {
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
    fn is_thrown(&self, place: &Pose, thing: usize, held: &Pose) -> bool {
        let floppy = self.things[thing].object.is_medium();
        let in_drawer = self.ground_under(place, thing, held).drawer.is_some();
        floppy && !in_drawer && place.find(held.position).y < scene::DESK - THROWN
    }

    /// What was let go in the zone of `owner` slides in, if that locks.
    fn insert(&mut self, owner: usize, thing: usize, flipped: bool) {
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

    fn advance_falls(&mut self, seconds: f32) {
        for thing in &mut self.things {
            // It shuts where it was let go.
            if thing.paper.as_ref().is_some_and(Paper::is_closing) {
                continue;
            }
            thing.fall.take_if(|fall| !fall.advance(seconds));
        }
    }

    /// Move what slides and the latches on by `seconds`. The things whose latch has turned, and
    /// the releases that one has just shut on, with the disk image to read and whether its back is up.
    fn advance_slots(&mut self, seconds: f32) -> (Vec<usize>, Vec<(EmuFile, PathBuf, bool)>) {
        let (mut turned, mut loaded) = (Vec::new(), Vec::new());
        for owner in 0..self.things.len() {
            let shut = self.things[owner].slot.shut;
            let out = self.things[owner].slot.advance(seconds);
            let slot = &self.things[owner].slot;
            if slot.shut != shut {
                turned.push(owner);
                loaded.extend(
                    slot.locked()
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

    /// The thing whose latch a ray gets to before anything else, and how far that is.
    fn hit_latch(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        let things = self.things.iter().enumerate();
        let hits = things.filter_map(|(i, thing)| {
            let lock = thing.object.zone.as_ref()?.lock.as_ref()?;
            if self.void.is_some() || !self.is_there(i) {
                return None;
            }
            let pose = self.pose(place, i);
            let (at, turned) = (pose.find(from), pose.rotation.inverse() * dir);
            let distance =
                scene::hit_box(lock.hit.min, lock.hit.max, 0.0, at, turned)? * pose.scale;
            (!self.hidden(place, None, distance, from, dir)).then_some((i, distance))
        });
        hits.min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Whether a ray gets to what has that `role` before anything else.
    fn hits(&self, place: &Pose, role: Role, from: Vec3, dir: Vec3) -> bool {
        let Some(distance) = self.hit(place, self.index(role), 0.0, from, dir) else {
            return false;
        };
        !self.hidden(place, Some(role), distance, from, dir)
            && self.hit_key(place, from, dir).is_none()
    }

    /// What the setup picker shows for a click on the monitor beside its picture, or on the keyboard
    /// beside its keys.
    fn setup(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<Setup> {
        if self.ray_to_window(from, dir).is_some() {
            return None;
        }
        let (thing, _) = self.nearest(place, None, 0.0, from, dir)?;
        match self.things[thing].object.role {
            Role::Screen if self.location.screen().is_none() => {
                let on_picture = || {
                    let hit = self.whole_screen(place).hit(from, dir);
                    hit.is_some_and(|(_, uv)| inside(uv))
                };
                (!self.picture || !on_picture()).then_some(Setup::Monitor(self.monitor_model))
            }
            Role::Keys => {
                let keyboard = self.pose_of(place, Role::Keys);
                let (at, turned) = (keyboard.find(from), keyboard.rotation.inverse() * dir);
                let near = |key: &scene::Key| key.is_near(KEY_GAP, at, turned);
                let on_keys = self.renderer.keys().iter().any(near);
                (!on_keys).then_some(Setup::Keyboard(self.keyboard_model))
            }
            _ => None,
        }
    }

    /// For the thing that a ray gets to, if the trigger or the stick does something with that.
    fn icon(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<Icon> {
        if self.ray_to_window(from, dir).is_some() {
            return None;
        }
        let (thing, _) = self.nearest(place, None, 0.0, from, dir)?;
        let own = &self.things[thing];
        match own.object.role {
            Role::Screen if self.picture => Some(Icon::Resize),
            Role::Mouse if self.drawer_of(thing).is_none() => Some(Icon::Mouse),
            Role::Joystick if !own.carried => Some(Icon::Joystick),
            _ if self.is_box(thing) && !self.on_shelf(thing) && self.hits_lid(place, thing, from, dir) => {
                Some(Icon::turning(self.lid_opens(thing)))
            }
            _ => {
                let owner = self.holder_of(thing).unwrap_or(thing);
                let browses = self.can_browse(owner) && self.shown_in_box(owner).is_some();
                browses.then_some(Icon::Browse)
            }
        }
    }

    /// The layers that show through the holes in the scene, the nearest last.
    /// The picture's is there for black frames too, behind a closed hole: the
    /// compositor tears when its layers come and go.
    fn screens(&self, place: &Pose) -> Vec<(Screen, Panel)> {
        let ui = self.panel(place, Screen::Ui);
        let mut screens = Vec::new();
        if self.picture && self.void.is_none() {
            screens.push((Screen::Emulator, self.whole_screen(place)));
        }
        if self.ui_drawn {
            let over = screens.first().is_none_or(|(_, p)| in_front(&ui, p));
            screens.insert(if over { screens.len() } else { 0 }, (Screen::Ui, ui));
        }
        if let Some(window) = self.window() {
            let behind = screens.iter().position(|(_, p)| !in_front(&window, p));
            screens.insert(behind.unwrap_or(screens.len()), (Screen::Window, window));
        }
        screens
    }

    /// With the black bars of a picture that does not fill it.
    fn whole_screen(&self, place: &Pose) -> Panel {
        self.pose_of(place, Role::Screen).panel(&Panel {
            size: scene::SCREEN_SIZE * OVERSCAN,
            ..self.emulator
        })
    }

    /// Where the monitor's speakers are for a `head`.
    fn heard(&self, head: Option<Pose>) -> Option<[sound::Heard; 2]> {
        let monitor = self.pose_of(&self.place?, Role::Screen);
        Some(sound::speakers(&head?, &monitor, scene::SCREEN_CENTER))
    }

    /// Choose the level of the picture for a `head`. Whether one that was not
    /// drawn is seen.
    fn pick_level(&mut self, head: &Pose) -> bool {
        let Some(place) = &self.place else {
            return false;
        };
        let panel = self.whole_screen(place);
        let level = panel.halvings(head.position, self.picture_size.0);
        self.level = level.clamp(0.0, (crt::LEVELS - 1) as f32) as u32;
        self.picture && self.level < self.drawn_level
    }
}

impl App {
    /// Step the core if the display frame after the one at `time` is to show
    /// a new one. False when that is to be black, see `Settings::black_frames`.
    fn advance(&mut self, pace: &mut Pace, time: i64, period: i64) -> bool {
        let next = time + period;
        let lit = pace.lit(period, self.frame_time, crate::settings::get().black_frames);
        match pace.step(next, period, self.frame_time) {
            Some(true) => {
                self.next_frame = Instant::now() + self.frame_time;
                self.step();
            }
            Some(false) => {}
            None => {
                self.tick();
            }
        }
        lit
    }

    /// Draw the UI and the emulator, each on its own target.
    fn draw_room(&mut self, room: &mut Room, crt: &Crt, input: &mut Input) -> Result<()> {
        let Some(gfx) = self.gfx.as_ref() else {
            return Ok(());
        };
        self.ui.ctx.set_pixels_per_point(UI_POINT);
        let raw = input.take(&self.ui.ctx, gfx);
        let Some((frame, _, picked)) = self.run_ui(raw) else {
            return Ok(());
        };
        let Some(gfx) = self.gfx.as_mut() else {
            return Ok(());
        };
        let drawn = Instant::now();
        gfx.render(frame, |gfx, ui| -> Result<()> {
            room.ui_target.draw(|view| {
                let mut encoder = gfx.device.create_command_encoder(&Default::default());
                let extra = gfx.update_ui(ui, &mut encoder);
                {
                    let mut pass = begin_pass(&mut encoder, view, wgpu::Color::BLACK);
                    gfx.draw_ui(&mut pass, ui);
                }
                gfx.queue
                    .submit(extra.into_iter().chain([encoder.finish()]));
            })?;
            room.ui_drawn = true;
            room.picture = false;
            let mut patches = scene::Patches::default();
            if gfx.has_frame {
                gfx.stretch = room.picture_stretch();
                let size = Crt::size(gfx);
                let (rect, crop) = gfx.frame_rect(size, 0.0, 0.0);
                crt.draw(gfx, &mut room.emulator_target, room.level, rect, crop)?;
                room.drawn_level = room.level;
                room.picture_size = size;
                let part = Vec2::new(rect.2 / size.0 as f32, rect.3 / size.1 as f32);
                room.emulator.size = scene::SCREEN_SIZE * OVERSCAN * part;
                room.picture = true;
                if let Some(colors) = &gfx.colors {
                    patches = colors.patches(size, rect, crop);
                }
            }
            let level = if room.mixed {
                // Squared, for steps that look even.
                (room.brightness as f32 / 100.0).powi(2)
            } else if super::room::shapes().is_hall() {
                1.0
            } else {
                room.lamp as u32 as f32 * LAMP_LEVEL.powi(2)
            };
            room.renderer.set_light(&patches, level);
            room.renderer.lights = room.lights;
            room.renderer.seated = room.seated;
            Ok(())
        })?;
        if let Some(perf) = self.perf.as_mut() {
            perf.render.add(drawn.elapsed());
        }
        self.ui_requests(picked);
        Ok(())
    }

    /// Back, as the keyboard's Escape.
    fn xr_back(&mut self) {
        self.ui.emulator_keys = false;
        let escape = PhysicalKey::Code(KeyCode::Escape);
        self.ui_key(escape, &Key::Named(NamedKey::Escape), true, false);
        self.redraw();
    }

    fn xr_touch(&mut self, input: &mut Input, screen: Screen, phase: TouchPhase, pos: (f64, f64)) {
        let touch = Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: pos.into(),
            force: None,
            id: 0,
        };
        // The keyboard follows the last click, but not one on the key bar.
        if phase == TouchPhase::Started && self.ui.key_at(pos.0, pos.1).is_none() {
            self.ui.emulator_keys = screen == Screen::Emulator;
        }
        let for_ui = match screen {
            Screen::Ui => self.ui_touch(&touch),
            Screen::Emulator | Screen::Window => None,
        };
        match for_ui {
            Some(touch) => input.touch(&self.ui.ctx, &touch),
            None => self.touch(touch),
        }
        self.redraw();
    }

    /// Press a key of the keyboard, or let it go.
    fn xr_key(&mut self, room: &Room, key: usize, down: bool) {
        let Some(key) = room.renderer.keys().get(key) else {
            return;
        };
        self.xr_press(key.code, down);
    }

    fn xr_press(&mut self, code: libretro::retro_key, down: bool) {
        if down {
            self.ui.emulator_keys = true;
        }
        if self.terminal_room_key(code, down) {
            return;
        }
        if self.core.is_some() {
            self.press(code, down, self.mods());
        }
    }

    /// Tell the core what the joystick, up, down, left, right and fire, and the gamepad have.
    fn set_pad(&mut self, pad: [bool; 5]) {
        self.pad = pad;
        let held = JOYSTICK_IDS
            .into_iter()
            .zip(pad)
            .fold(0, |bits, (id, on)| bits | (on as u16) << id);
        let joypad = held | self.gamepad.state();
        let changed = joypad ^ std::mem::replace(&mut self.joypad, joypad);
        if let Some(core) = self.core.as_mut() {
            for id in (0..16).filter(|id| changed >> id & 1 != 0) {
                Backend::set_joypad(core, JOYSTICK_PORT, id, joypad >> id & 1 != 0);
            }
        }
    }

    /// Show which of the keyboard's keys are down, whoever pressed them.
    fn move_keys(&self, room: &mut Room, controls: &Controls, seconds: f32) {
        let Some(gfx) = self.gfx.as_ref() else {
            return;
        };
        let keys = room.renderer.keys();
        let own = |code| {
            if keys.iter().any(|key| key.code == code) {
                code
            } else {
                unshifted(code)
            }
        };
        let typed: Vec<_> = self.keys_down.keys().map(|key| own(*key)).collect();
        room.renderer.move_keys(&gfx.queue, seconds, |i, key| {
            if controls.keys.contains(&Some(i)) || typed.contains(&key.code) {
                key.travel
            } else if key.code == libretro::RETROK_CAPSLOCK && self.shift_lock {
                key.travel / 2.0
            } else {
                0.0
            }
        });
    }

    /// Turn what the controllers or hands do into touches and keys.
    fn controls(
        &mut self,
        room: &mut Room,
        controls: &mut Controls,
        input: &mut Input,
        actions: &Actions,
    ) -> Vec<Pointer> {
        room.head = actions.head.or(room.head);
        let mut actions = *actions;
        let pressed = self.gamepad.state() & !self.joypad != 0;
        controls.hold_gamepad(room, &mut actions, pressed);
        let actions = &actions;
        if let Some(void) = &mut room.void {
            void.advance(actions.seconds);
        }
        let mut pointers = Vec::new();
        let pointer = self.point(room, controls, input, actions, &mut pointers);
        pointers.extend(pointer);
        self.touch_things(room, controls, input, actions);
        self.size_picture(room, controls, actions);
        controls.turn_view(room, actions);
        controls.move_hands(room, actions);
        let clicks = if controls.has_mouse(room) {
            actions.hands[controls.active].clicks
        } else {
            [false; 2]
        };
        if clicks != self.clicks {
            self.clicks = clicks;
            self.update_mouse_buttons();
        }
        self.gaming = controls.has_joystick(room);
        let players = || controls.players(room).map(|hand| &actions.hands[hand]);
        let (stick, fire) = if controls.plays {
            let Hand { stick, clicks, .. } = actions.hands[controls.active];
            (stick, clicks[0])
        } else {
            (
                players().map(|hand| hand.stick).sum(),
                players().any(|hand| hand.clicks[0] || hand.select),
            )
        };
        let pushed = |v: f32| v > STICK_PUSH;
        let pad = [
            pushed(stick.y),
            pushed(-stick.y),
            pushed(-stick.x),
            pushed(stick.x),
            fire,
        ];
        self.set_pad(pad);
        let space = players().any(|hand| hand.clicks[1]);
        if space != controls.space {
            controls.space = space;
            self.xr_press(libretro::RETROK_SPACE, space);
        }
        if let Some(gfx) = self.gfx.as_ref() {
            room.renderer.press_mouse(&gfx.queue, clicks);
            let pad = JOYSTICK_IDS.map(|id| self.joypad >> id & 1 != 0);
            room.renderer
                .move_joystick(&gfx.queue, actions.seconds, pad);
            let leds = self
                .core
                .as_ref()
                .map_or(0, |core| retro_core::backend::leds(Backend::state(core)).1);
            room.renderer.light_leds(&gfx.queue, leds);
        }
        room.advance_falls(actions.seconds);
        room.advance_books(actions.seconds);
        room.advance_racks(actions.seconds);
        let drawers = room.advance_drawers(actions.seconds);
        if let Some(gfx) = self.gfx.as_ref() {
            room.renderer.slide_drawers(&gfx.queue, &drawers);
        }
        let (turned, loaded) = room.advance_slots(actions.seconds);
        for owner in turned {
            let Thing { object, slot, .. } = &room.things[owner];
            if let Some(lock) = object.zone.as_ref().and_then(|zone| zone.lock.as_ref())
                && let Some(node) = &lock.node
                && let Some(gfx) = self.gfx.as_ref()
            {
                room.renderer
                    .turn_part(&gfx.queue, owner, node, lock.turn(slot.shut));
            }
        }
        for (file, image, flipped) in loaded {
            self.insert_disk(file, image, flipped);
        }
        self.move_keys(room, controls, actions.seconds);
        pointers
    }

    /// Have the stick of the hand that points at the monitor size the picture. A push that began
    /// elsewhere does not.
    fn size_picture(&mut self, room: &mut Room, controls: &mut Controls, actions: &Actions) {
        let pushed = actions
            .hands
            .map(|hand| hand.stick.abs().max_element() > DEAD_ZONE);
        let last = std::mem::replace(&mut controls.pushed, pushed);
        let active = controls.active;
        let now = &actions.hands[active];
        let free = !controls.is_busy()
            && controls.cycles.is_none()
            && controls.carried[active].is_none();
        let points = || {
            room.place.zip(now.aim).is_some_and(|(place, aim)| {
                room.hits(&place, Role::Screen, aim.position, aim.rotation * Vec3::NEG_Z)
            })
        };
        let begins = || !last[active] && room.picture && points();
        let sizes = pushed[active] && free && (controls.sizes || begins());
        if sizes {
            room.stretch_picture(now.stick * actions.seconds * SIZE_SPEED);
            self.redraw();
        } else if controls.sizes {
            room.save_sizes();
        }
        controls.sizes = sizes;
    }

    /// A floppy with `file` on it went into a drive that reads this side of its disk `image`: the release
    /// starts with that, or changes to it when it is the one running.
    fn insert_disk(&mut self, file: EmuFile, image: PathBuf, flipped: bool) {
        let index = |file: &EmuFile| disks::index(file, &image, flipped);
        if let Some(index) = self.ui.playing.as_ref().and_then(index)
            && let Some(core) = self.core.as_mut()
        {
            if index < core.get_number_of_disks() {
                core.set_disk(index);
                self.disk = index;
                self.show_disk();
            }
            return;
        }
        self.side = index(&file).unwrap_or(0);
        self.picked = true;
        self.load(file);
    }

    fn point(
        &mut self,
        room: &mut Room,
        controls: &mut Controls,
        input: &mut Input,
        actions: &Actions,
        pointers: &mut Vec<Pointer>,
    ) -> Option<Pointer> {
        room.renderer.pointed = None;
        room.renderer.pointed_part = None;
        room.renderer.ghosts.clear();
        room.renderer.notes.clear();
        // B and Y are also the mouse's right button, and Space with the joystick.
        let space = controls
            .players(room)
            .any(|hand| actions.hands[hand].clicks[1]);
        if actions.back && !controls.has_mouse(room) && !space {
            self.xr_back();
        }
        if controls.grab.is_none()
            && !controls.is_carrying()
            && controls.slide.is_none()
            && controls.window.is_none()
            && !controls.plays
            && actions.summon
            && let Some(head) = actions.head
        {
            if let Some(void) = &mut room.void {
                void.place = head.upright();
            } else {
                if room.mixed {
                    room.place = Some(head.upright());
                }
                room.forget_places();
                room.tidy();
                room.summon_window();
                room.save_places();
            }
        }
        for (held, now) in controls.keys.iter_mut().zip(&actions.hands) {
            if now.tip.is_none()
                && (!now.select || now.aim.is_none())
                && let Some(key) = held.take()
            {
                self.xr_key(room, key, false);
            }
        }
        let clicked = [0, 1].map(|i| actions.hands[i].clicks[0]);
        let creates = [0, 1].map(|i| clicked[i] && !controls.clicked[i]);
        controls.clicked = clicked;
        let place = room.place?;
        let on_stick = controls.on_stick(room);
        for i in 0..2 {
            let now = &actions.hands[i];
            if now.select
                && on_stick != Some(i)
                && !controls.hands[i].down
                && controls.grab.is_none()
                && controls.carried[i].is_none()
                && let Some(aim) = now.aim
                && let Some((key, _)) =
                    room.hit_key(&place, aim.position, aim.rotation * Vec3::NEG_Z)
            {
                controls.keys[i] = Some(key);
                self.xr_key(room, key, true);
            }
        }
        let mut pulled = false;
        let mut gripped = false;
        let mut grips = [false; 2];
        let mut pulls = [false; 2];
        let busy = controls.is_busy();
        let pointed = controls.active;
        for (i, (hand, now)) in controls.hands.iter_mut().zip(&actions.hands).enumerate() {
            let down = now.select;
            let gripping = now.grip && (hand.open || hand.gripping);
            grips[i] = gripping && !hand.gripping;
            pulls[i] = down && !hand.down;
            if !busy && !pulled && !gripped && controls.carried[i].is_none() {
                pulled = pulls[i];
                gripped = grips[i] && !pulled;
                if pulled || gripped {
                    controls.active = i;
                }
            }
            hand.down = down;
            hand.gripping = gripping;
            hand.open = now.tracked && !now.grip;
        }
        pulled &= controls.keys[controls.active].is_none();
        // One hand takes it from the other.
        let to = controls.active;
        let other = controls.carried[1 - to].as_ref().filter(|_| gripped);
        let passed = other.is_some_and(|other| room.takes(&place, other.thing, &actions.hands[to]));
        if passed {
            controls.pass_to(room, &place, to);
        }
        // A hand that did not point yet only gets the beam by its grip.
        gripped &= !passed && to == pointed;
        *pointers = controls.carry(room, &place, actions, grips, pulls, passed.then_some(to));
        let active = controls.active;
        let (now, gripping) = (&actions.hands[active], controls.hands[active].gripping);
        if let Some(floating::Hold::Carry(_, press)) = &mut controls.window
            && press.lets_go(now, gripping, grips[active], actions.seconds)
        {
            controls.window = None;
            room.save_places();
        }
        let lets_go = |own: &mut Distant| {
            own.press
                .lets_go(now, gripping, grips[active], actions.seconds)
        };
        if let Some(own) = controls.grab.take_if(lets_go) {
            controls.release(
                room,
                &place,
                own.thing,
                own.zone,
                own.reach.target,
                own.home,
            );
        }
        // A hand that cannot point leaves that to the other one.
        controls.plays &= controls.hands[active].down && actions.hands[active].aim.is_some();
        let busy = controls.is_busy();
        let points = |i: usize| actions.hands[i].aim.is_some() && controls.carried[i].is_none();
        if let Some(other) = controls.on_stick(room) {
            controls.active = 1 - other;
        } else if !busy && !points(controls.active) && points(1 - controls.active) {
            controls.active = 1 - controls.active;
        }
        if controls.carried[controls.active].is_some() {
            return None;
        }
        let now = &actions.hands[controls.active];
        let hand = &controls.hands[controls.active];
        if (!hand.down || now.aim.is_none()) && controls.slide.take().is_some() {
            room.save_places();
        }
        let Some(aim) = now.aim else {
            if let Some(screen) = controls.held.take() {
                self.xr_touch(input, screen, TouchPhase::Cancelled, controls.pos);
            }
            controls
                .window
                .take_if(|hold| matches!(hold, floating::Hold::Press(_)));
            return None;
        };
        let pointer = self.point_at_window(room, controls, actions, &aim, (pulled, gripped));
        if pointer.is_some() || controls.window.is_some() {
            return pointer;
        }
        let hand = &controls.hands[controls.active];
        let palm = Pose {
            position: now.palm.unwrap_or(aim.position),
            ..aim
        };
        let from = aim.position;
        let dir = aim.rotation * Vec3::NEG_Z;
        let lamp = room.hit_lamp(&place, from, dir);
        if pulled && lamp.is_some() {
            room.lamp ^= true;
            self.redraw();
            pulled = false;
        }
        let switch = room
            .hit_switch(&place, from, dir)
            .filter(|_| lamp.is_none());
        if pulled && let Some((light, _)) = switch {
            room.lights[light - 1] ^= true;
            self.redraw();
            pulled = false;
        }
        let light = lamp.map(|_| room.lamp);
        let light = light.or(switch.map(|(light, _)| room.lights[light - 1]));
        let lamp = lamp.or(switch.map(|(_, distance)| distance));
        let drawer = room
            .hit_drawer(&place, from, dir)
            .filter(|_| lamp.is_none());
        if pulled && let Some((drawer, _)) = drawer {
            room.drawers[drawer].1 ^= true;
            pulled = false;
        }
        let lamp = lamp.or(drawer.map(|(_, distance)| distance));
        let latch = room.hit_latch(&place, from, dir);
        if pulled && let Some((owner, _)) = latch {
            room.things[owner].slot.toggle();
            pulled = false;
        }
        let ejects = latch.is_some_and(|(owner, _)| room.things[owner].slot.ejects());
        let page = room.hit_page(&place, from, dir).filter(|_| !busy);
        if pulled
            && let Some((thing, right, _)) = page
            && let Some(paper) = &mut room.things[thing].paper
        {
            paper.book.turn(right);
            pulled = false;
        }
        // What the trigger works by itself.
        let lamp = lamp
            .or(latch.map(|(_, distance)| distance))
            .or(page.map(|(_, _, distance)| distance));
        if pulled && room.hits(&place, Role::Joystick, from, dir) {
            let joystick = room.index(Role::Joystick);
            controls.plays = !room.things[joystick].carried;
        }
        if controls.plays {
            return None;
        }
        let mouse = room.index(Role::Mouse);
        if pulled && room.drawer_of(mouse).is_none() && room.hits(&place, Role::Mouse, from, dir) {
            controls.slide = Some(Grab::new(
                &aim,
                &room.pose_of(&place, Role::Mouse),
                Vec3::ZERO,
            ));
        }
        if let Some(slide) = &controls.slide {
            self.slide_mouse(room, &place, slide.follow(&aim).position);
            let by = Vec2::new(push(now.stick.x, actions), -push(now.stick.y, actions)) * MOUSE_STICK_COUNTS;
            self.move_mouse(by.x as f64, by.y as f64);
            return None;
        }
        let mut taken = None;
        if let Some(owner) = controls.browse {
            let shown = room
                .shown_in_box(owner)
                .filter(|_| hand.down && room.can_browse(owner));
            if grips[controls.active] && shown.is_some() {
                (taken, controls.browse) = (shown, None);
            } else if let Some(shown) = shown {
                room.browse(owner, now.stick.y, now.notches, actions.seconds);
                room.raise(owner);
                room.renderer.pointed = Some(shown);
                let to = room
                    .pose(&place, shown)
                    .at(room.things[shown].object.bounds().middle());
                return Some(Pointer { from, to, on: None, icon: None });
            } else {
                room.browse(owner, 0.0, 0.0, 0.0);
                controls.browse = None;
            }
        }
        let free = !controls.is_busy() && !pulled && taken.is_none();
        let pushed = free && now.stick.y.abs() > DEAD_ZONE.max(now.stick.x.abs());
        let last = controls.cycles.take();
        let mut cycles = last.filter(|&(owner, was)| {
            let stays = || {
                room.points_in(&place, owner, from, dir) || was.angle_between(dir) < CYCLE_TURN
            };
            free && room.can_browse(owner) && stays()
        });
        if pushed
            && let Some((owner, was)) = &mut cycles
            && room.points_in(&place, *owner, from, dir)
        {
            *was = dir;
        } else if pushed {
            let nearest = room.nearest(&place, None, 0.0, from, dir);
            let owner = nearest.map(|(thing, _)| room.holder_of(thing).unwrap_or(thing));
            let owner = owner.filter(|&owner| room.can_browse(owner));
            cycles = owner.map(|owner| (owner, dir)).or(cycles);
        }
        if let Some((owner, _)) = last.filter(|last| cycles.is_none_or(|own| own.0 != last.0)) {
            // It stops at a whole one.
            room.browse(owner, 0.0, 0.0, 0.0);
        }
        if let Some((owner, _)) = cycles {
            room.browse(
                owner,
                if pushed { now.stick.y } else { 0.0 },
                if pushed { now.notches } else { 0.0 },
                actions.seconds,
            );
            if let Some(shown) = room.shown_in_box(owner) {
                if gripped {
                    room.browse(owner, 0.0, 0.0, 0.0);
                    taken = Some(shown);
                } else {
                    controls.cycles = cycles;
                    room.raise(owner);
                    room.renderer.pointed = Some(shown);
                    let to = room
                        .pose(&place, shown)
                        .at(room.things[shown].object.bounds().middle());
                    return Some(Pointer { from, to, on: None, icon: None });
                }
            }
        }
        if pulled && let Some((thing, _)) = room.nearest(&place, None, 0.0, from, dir) {
            if let Some(owner) = room
                .holder_of(thing)
                .filter(|&owner| room.can_browse(owner))
            {
                room.show_in_box(owner, thing);
                controls.browse = Some(owner);
                return None;
            }
            if room.is_box(thing) && !room.on_shelf(thing) {
                if room.hits_lid(&place, thing, from, dir) {
                    room.turn_lid(thing);
                }
                pulled = false;
            }
        }
        let setup = room.setup(&place, from, dir).filter(|_| lamp.is_none());
        if pulled && setup.is_some() {
            self.ui.setup = setup;
            self.redraw();
            return None;
        }
        let seat = room.hit_seat(&place, from, dir);
        if pulled && seat.is_some() {
            controls.seat = Some(room.change_seat());
            self.redraw();
            return None;
        }
        let door = room.hit_door(&place, from, dir);
        if pulled && lamp.is_none() && door.is_some() {
            room.go_through_door();
            return None;
        }
        let seat = seat.or(door);
        let goes = seat.is_some() && lamp.is_none();
        let lamp = lamp.or(seat);
        let nearest = room.nearest(&place, None, GRIP_MARGIN, from, dir);
        if let Some(thing) = taken.or(nearest.map(|(thing, _)| thing).filter(|_| gripped)) {
            let home = room.take_up(&place, thing);
            let object = room.things[thing].object;
            let held = room.pose(&place, thing);
            let grab = Grab::new(&aim, &held, object.pivot);
            let grab = match object.grab {
                Hold::Upright => grab,
                Hold::Free => grab.free(),
                Hold::Hand => {
                    controls.take(room, &place, thing, controls.active, &palm, home);
                    return None;
                }
            };
            let (press, reach) = (Press::TAKES, Reach::default());
            controls.grab = Some(Distant {
                thing,
                grab,
                zone: None,
                home,
                press,
                reach,
            });
            room.things[thing].fall = None;
        }
        if let Some(Distant {
            thing,
            grab,
            zone,
            home,
            press,
            reach,
        }) = &mut controls.grab
        {
            let slides = room.slides(*thing);
            let away = if slides {
                push(now.stick.y, actions) * PUSH_SPEED
            } else {
                0.0
            };
            grab.adjust(push(now.stick.x, actions) * TURN_SPEED, away.exp());
            let mut held = grab.follow(&aim);
            let object = room.things[*thing].object;
            if room.mixed && object.role == Role::Screen {
                room.place = Some(held);
                room.things[*thing].pose = None;
            } else {
                let near = room.drop_zone(&place, *thing, &held);
                if near.is_none() && object.rests {
                    let turned = place.rotation.inverse() * held.rotation;
                    held = room.keep_above(&place, held, object.foot(turned));
                }
                if !slides {
                    let zone = near.map(|(_, _, pose)| pose);
                    let hand = Reaching {
                        aim,
                        stick: now.stick,
                        turn: 0.0,
                        home: *home,
                        press: *press,
                    };
                    held = reach.follow(room, &place, *thing, held, zone, &hand);
                }
                let near = near.filter(|_| !reach.out);
                *zone = near.map(|(owner, flipped, _)| (owner, flipped));
                room.things[*thing].pose = Some(held);
            }
            let to = held.at(object.pivot);
            return Some(Pointer { from, to, on: None, icon: None });
        }
        let key = room.hit_key(&place, from, dir);
        let latch = latch.and_then(|(owner, _)| {
            let lock = room.things[owner].object.zone.as_ref()?.lock.as_ref()?;
            Some((owner, render::PointedPart::Node(lock.node.as_deref()?)))
        });
        let key_part = key.map(|(key, _)| (room.index(Role::Keys), render::PointedPart::Key(key)));
        room.renderer.pointed_part = key_part.or(latch);
        // The trigger's before the grip's.
        let has_part = room.renderer.pointed_part.is_some();
        room.renderer.pointed = nearest.map(|(thing, _)| thing).filter(|_| !has_part);
        // It would tint what is read.
        room.renderer.pointed = room
            .renderer
            .pointed
            .filter(|&thing| !room.has_open_book(thing));
        let hit = |screen| {
            let (distance, uv) = room.panel(&place, screen).hit(from, dir)?;
            Some((screen, distance, uv))
        };
        let on = match controls.held {
            Some(screen) => hit(screen),
            None => [
                hit(Screen::Ui),
                hit(Screen::Emulator).filter(|_| room.picture && room.void.is_none()),
            ]
            .into_iter()
            .flatten()
            .filter(|(_, _, uv)| lamp.is_none() && inside(*uv))
            .filter(|&(screen, distance, _)| {
                !room.hidden(&place, screen.role(), distance, from, dir)
                    && key.is_none_or(|(_, key)| key > distance)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1)),
        };
        let on_nothing = on.is_none() && lamp.is_none() && key.is_none();
        if creates[controls.active] && on_nothing && !controls.has_mouse(room) {
            let thing = nearest.map(|(thing, _)| thing);
            if let Some((dir, design)) = room.create(&place, thing, from, dir) {
                self.ui.open_create(dir, design);
                self.redraw();
            }
        }
        let mut pos = on.map_or(controls.pos, |(screen, _, uv)| room.pixel(screen, uv));
        if controls.held.is_some() && !controls.dragging {
            let (x, y) = (pos.0 - controls.pos.0, pos.1 - controls.pos.1);
            controls.dragging = x.hypot(y) > SLOP;
            if !controls.dragging {
                pos = controls.pos;
            }
        }
        if let Some(screen) = controls.held {
            if !hand.down {
                controls.held = None;
                self.xr_touch(input, screen, TouchPhase::Ended, pos);
            } else if pos != controls.pos {
                self.xr_touch(input, screen, TouchPhase::Moved, pos);
            }
        } else if let Some((screen, _, _)) = on
            && pulled
            && controls.finger.is_none()
        {
            controls.held = Some(screen);
            controls.dragging = false;
            self.xr_touch(input, screen, TouchPhase::Started, pos);
        }
        controls.pos = pos;
        let on = match on {
            Some((screen, distance, _)) => Some((distance, room.panel(&place, screen).rotation)),
            None if lamp.is_some() => lamp.map(|distance| {
                let towards = Quat::from_rotation_arc(Vec3::Z, -dir);
                (distance, towards)
            }),
            None => room.hit_key(&place, from, dir).map(|(key, distance)| {
                let key = room.renderer.keys()[key].pose.rotation;
                let up = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                (
                    distance,
                    room.pose_of(&place, Role::Keys).rotation * key * up,
                )
            }),
        };
        let icon = if controls.held.is_some() || key.is_some() {
            None
        } else if let Some((drawer, _)) = drawer {
            Some(Icon::turning(room.drawers[drawer].1))
        } else if let Some(is_on) = light {
            Some(Icon::switching(is_on))
        } else if ejects {
            Some(Icon::Eject)
        } else if goes {
            Some(Icon::GoTo)
        } else if lamp.is_some() {
            None
        } else if let Some(setup) = setup {
            Some(Icon::changing(setup))
        } else {
            room.icon(&place, from, dir)
        };
        let distance = on
            .map(|(distance, _)| distance)
            .or(nearest.map(|(_, distance)| distance));
        let to = from + dir * distance.unwrap_or(BEAM_LENGTH);
        Some(Pointer {
            from,
            to,
            on: on.map(|(_, rotation)| (to, rotation)),
            icon,
        })
    }

    /// What the fingertips do to the phone and the keyboard. They have to
    /// come from above: one that is behind or beside a thing does not touch it.
    fn touch_things(
        &mut self,
        room: &Room,
        controls: &mut Controls,
        input: &mut Input,
        actions: &Actions,
    ) {
        let Some(place) = room.place else {
            return;
        };
        let phone = room.panel(&place, Screen::Ui);
        let keyboard = room.pose_of(&place, Role::Keys);
        for (i, now) in actions.hands.iter().enumerate() {
            let last = std::mem::replace(&mut controls.tips[i], now.tip);
            controls.dots[i] = now.tip;
            let Some(tip) = now.tip else {
                if let Some(finger) = controls.finger.take_if(|finger| finger.hand == i) {
                    self.xr_touch(input, Screen::Ui, TouchPhase::Cancelled, finger.pos);
                }
                continue;
            };

            if let Some(window) = room.window()
                && let Some(last) = last
                && let (uv, height) = window.find(tip)
                && height <= 0.0
                && window.find(last).1 > 0.0
                && inside(uv)
            {
                self.ui.emulator_keys = true;
            }
            let (uv, height) = phone.find(tip);
            if let Some(mut finger) = controls.finger.take_if(|finger| finger.hand == i) {
                finger.deepest = finger.deepest.max(-height);
                let along = ((uv - finger.start) * phone.size).length();
                if finger.offset.is_none() && along > TIP_SLOP + finger.deepest.min(SLANT) {
                    finger.offset = Some(uv - finger.start);
                }
                let back = finger.offset.is_none() && height > RETREAT - finger.deepest;
                if height > LIFT || back || !inside(uv) {
                    self.xr_touch(input, Screen::Ui, TouchPhase::Ended, finger.pos);
                } else {
                    if let Some(offset) = finger.offset {
                        let pos = room.pixel(Screen::Ui, uv - offset);
                        if pos != finger.pos {
                            finger.pos = pos;
                            self.xr_touch(input, Screen::Ui, TouchPhase::Moved, pos);
                        }
                    }
                    controls.finger = Some(finger);
                }
            } else if height <= 0.0
                && let Some((from, above)) = last.map(|last| phone.find(last))
                && above > 0.0
                && let start = from.lerp(uv, above / (above - height))
                && inside(start)
                && controls.finger.is_none()
                && controls.held.is_none()
                && controls.keys[i].is_none()
            {
                let pos = room.pixel(Screen::Ui, start);
                controls.finger = Some(Finger {
                    hand: i,
                    pos,
                    start,
                    deepest: -height,
                    offset: None,
                });
                self.xr_touch(input, Screen::Ui, TouchPhase::Started, pos);
            }
            if let Some(finger) = controls.finger.as_ref().filter(|f| f.hand == i) {
                let at = finger.offset.map_or(finger.start, |_| uv);
                controls.dots[i] = Some(phone.at(at));
                continue;
            }

            if room.void.is_some() {
                continue;
            }
            let tip = keyboard.find(tip);
            let keys = room.renderer.keys();
            if let Some(key) = controls.keys[i] {
                let on = keys
                    .get(key)
                    .is_some_and(|key| key.is_at(tip) && key.height(tip) <= LIFT);
                if !on {
                    controls.keys[i] = None;
                    self.xr_key(room, key, false);
                }
            } else if let Some(last) = last.map(|last| keyboard.find(last))
                && let Some(key) = keys.iter().position(|key| {
                    key.is_at(tip) && key.height(tip) <= 0.0 && key.height(last) > 0.0
                })
            {
                controls.keys[i] = Some(key);
                self.xr_key(room, key, true);
            }
        }
    }

    /// Slide the mouse towards `to` on what it is on, and the emulator's with it.
    fn slide_mouse(&mut self, room: &mut Room, place: &Pose, to: Vec3) {
        let index = room.index(Role::Mouse);
        let mouse = room.rest(place, index);
        room.things[index].fall = None;
        let at = scene::slide(place.find(mouse.position), place.find(to), room.mixed);
        let position = place.at(at);
        let moved = mouse.find(position) * MOUSE_COUNTS;
        self.move_mouse(moved.x as f64, moved.z as f64);
        room.things[index].pose = Some(Pose { position, ..mouse });
    }

    /// Go to the setup picker's place or back, or have it show another thing.
    fn update_void(&mut self, xr: &Device, room: &mut Room, controls: &mut Controls) -> Result<()> {
        let last = room.void.as_ref().map(|void| (void.place, void.shown));
        if self.ui.setup == last.map(|(_, shown)| shown) {
            return Ok(());
        }
        room.void = None;
        self.redraw();
        let Some(setup) = self.ui.setup else {
            room.renderer.clear_shown();
            return Ok(());
        };
        if last.is_none() {
            self.release_keys(room, controls);
            controls.put_back(room);
            room.save_places();
            controls.slide = None;
            controls.plays = false;
        }
        let place = last.map(|(place, _)| place).or(room.head).or(room.place);
        let void = Void::new(place.unwrap_or(Pose::IDENTITY), setup);
        room.renderer.show(xr, void.objects())?;
        room.void = Some(void);
        Ok(())
    }

    /// Let go of the keyboard's keys that the hands have down.
    fn release_keys(&mut self, room: &Room, controls: &mut Controls) {
        for held in &mut controls.keys {
            if let Some(key) = held.take() {
                self.xr_key(room, key, false);
            }
        }
    }

    /// Follow the settings, and draw what is out of date.
    fn refresh_room(
        &mut self,
        xr: &Device,
        room: &mut Room,
        controls: &mut Controls,
        crt: &Crt,
        input: &mut Input,
    ) -> Result<()> {
        if crate::settings::get().keyboard != room.keyboard_model {
            self.release_keys(room, controls);
        }
        self.update_void(xr, room, controls)?;
        if let Some((dir, design)) = self.ui.designed.take()
            && let Err(e) = room.design(xr, dir, &design, room.create_at)
        {
            self.ui.error(&format!("{e:#}"));
        }
        if let Some(file) = self.ui.created.take() {
            if !room.bring_back(&disks::id(&file)) {
                self.loader.create(file);
            }
        }
        for disk in std::mem::take(&mut self.created) {
            if let Err(e) = room.add_disk(xr, &disk) {
                disks::remove(&disk);
                self.ui.error(&format!("{e:#}"));
            }
        }
        if let Ok(document) = room.documents.try_recv() {
            let path = document.path.clone();
            if let Err(e) = room.add_document(xr, document) {
                tracing::warn!("{}: {e:#}", path.display());
            }
        }
        room.running = self.ui.playing.clone();
        room.update_library(xr);
        room.update_books(xr);
        if let Some(error) = room.failed.take() {
            self.ui.error(&error);
        }
        self.update_window(xr, room)?;
        let seat = room.seat();
        if room.update_scene(xr)? {
            room.summon_window();
            room.seated = false;
            if room.seat() != seat {
                controls.seat = Some(room.seat());
            }
            controls.put_back(room);
            room.tidy();
            controls.slide = None;
            controls.plays = false;
            self.redraw();
        }
        room.renderer.update_quality(xr)?;
        let brightness = crate::settings::get().room_brightness;
        if brightness != room.brightness {
            room.brightness = brightness;
            self.redraw();
        }
        if std::mem::take(&mut self.redraw) {
            self.draw_room(room, crt, input)?;
        }
        Ok(())
    }
}
