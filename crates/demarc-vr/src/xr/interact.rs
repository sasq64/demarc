//! What the hands do to the things and the screens.

use super::*;
use crate::load::Boot;

/// The cartridges in `objects.json`.
const BBS: &str = "csdb";
const RETRO_REPLAY: &str = "retroreplay";

/// What an emulator's mouse counts when the one on the table moves a metre.
const MOUSE_COUNTS: f32 = 6000.0;
/// And in a second with the stick pushed all the way.
const MOUSE_STICK_COUNTS: f32 = 500.0;

/// How much of its size a full push of the stick gives the picture in a second, and the least and
/// the most it can have of what fits.
const SIZE_SPEED: f32 = 0.25;
/// The port of the core that the joystick is in.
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

/// How far a fingertip goes along the phone before it drags, and as far as it is in, up to
/// `SLANT`: nothing stops it at the glass, and it does not go in straight.
const TIP_SLOP: f32 = 0.008;
const SLANT: f32 = 0.015;
/// How far a tap has to come back out before it is over.
const RETREAT: f32 = 0.008;

impl VrApp {
    /// Back, as the keyboard's Escape.
    fn xr_back(&mut self) {
        self.player.ui.emulator_keys = false;
        let escape = PhysicalKey::Code(KeyCode::Escape);
        self.ui_key(escape, &Key::Named(NamedKey::Escape), true, false);
        self.player.redraw();
    }

    fn xr_touch(&mut self, input: &mut Input, screen: Screen, phase: TouchPhase, pos: (f64, f64)) {
        let touch = Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: pos.into(),
            force: None,
            id: 0,
        };
        if screen == Screen::Dialog {
            input.touch(self.pages.dialog_ctx(), screen, &touch);
            self.player.redraw();
            return;
        }
        // The keyboard follows the last click, but not one on the key bar.
        if phase == TouchPhase::Started && self.player.ui.key_at(pos.0, pos.1).is_none() {
            self.player.ui.emulator_keys = screen == Screen::Emulator;
            if screen != Screen::Dialog {
                self.pages.stop_typing(&mut self.player.ui);
            }
        }
        let for_ui = match screen {
            Screen::Ui => self.touch.ui_touch(&mut self.player, &touch),
            _ => None,
        };
        match for_ui {
            Some(touch) => input.touch(&self.player.ui.ctx, screen, &touch),
            None => self.touch.touch(&mut self.player, touch),
        }
        self.sync();
        self.player.redraw();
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
            self.player.ui.emulator_keys = true;
        }
        if self.terminal_room_key(code, down) || self.cartridge_room_key(code, down) {
            return;
        }
        if self.player.core.is_some() {
            self.player.press(code, down, self.player.mods());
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
        self.player.set_pad(joypad, changed);
    }

    /// Show which of the keyboard's keys are down, whoever pressed them.
    fn move_keys(&self, room: &mut Room, controls: &Controls, seconds: f32) {
        let Some(gfx) = self.player.gfx.as_ref() else {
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
        let typed: Vec<_> = self.player.input.keys_down.keys().map(|key| own(*key)).collect();
        room.renderer.move_keys(&gfx.queue, seconds, |i, key| {
            if controls.keys.contains(&Some(i)) || typed.contains(&key.code) {
                key.travel
            } else if key.code == libretro::RETROK_CAPSLOCK && self.player.input.shift_lock {
                key.travel / 2.0
            } else {
                0.0
            }
        });
    }

    /// Turn what the controllers or hands do into touches and keys.
    pub(super) fn controls(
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
        self.clicks = clicks;
        self.sync();
        self.player.live = controls.has_joystick(room);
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
        if let Some(gfx) = self.player.gfx.as_ref() {
            room.renderer.press_mouse(&gfx.queue, clicks);
            let pad = JOYSTICK_IDS.map(|id| self.joypad >> id & 1 != 0);
            room.renderer
                .move_joystick(&gfx.queue, actions.seconds, pad);
            let leds = self.player
                .core
                .as_ref()
                .map_or(0, |core| retro_core::backend::leds(Backend::state(core)).1);
            room.renderer.light_leds(&gfx.queue, leds);
            room.renderer.move_switch(&gfx.queue, actions.seconds, self.player.is_on());
        }
        room.advance_falls(actions.seconds);
        room.advance_books(actions.seconds);
        room.advance_racks(actions.seconds);
        let drawers = room.advance_drawers(actions.seconds);
        if let Some(gfx) = self.player.gfx.as_ref() {
            room.renderer.slide_drawers(&gfx.queue, &drawers);
        }
        let (turned, loaded) = room.advance_slots(actions.seconds);
        if !turned.is_empty() {
            self.player.set_first(room.first_disk());
        }
        for owner in turned {
            let Thing { object, slot, .. } = &room.things[owner];
            if let Some(lock) = object.zone.as_ref().and_then(|zone| zone.lock.as_ref())
                && let Some(node) = &lock.node
                && let Some(gfx) = self.player.gfx.as_ref()
            {
                room.renderer
                    .turn_part(&gfx.queue, owner, node, lock.turn(slot.shut));
            }
        }
        for (file, image, flipped) in loaded {
            self.insert_disk(file, image, flipped);
        }
        let cartridge = room.cartridge();
        self.put_cartridge(cartridge == Some(BBS));
        let retro_replay = cartridge == Some(RETRO_REPLAY);
        if retro_replay != std::mem::replace(&mut self.retro_replay, retro_replay)
            && self.player.booted
            && room.keyboard_model == Keyboard::C64
        {
            self.power_on(room);
        }
        if room.second_disk() != self.player.second.as_ref() {
            self.player.set_second(room.second_disk().cloned());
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
                room.hits(&place, Role::Screen, aim.ray())
            })
        };
        let begins = || !last[active] && room.picture && points();
        let sizes = pushed[active] && free && (controls.sizes || begins());
        if sizes {
            room.stretch_picture(now.stick * actions.seconds * SIZE_SPEED);
            self.player.redraw();
        } else if controls.sizes {
            room.save_sizes();
        }
        controls.sizes = sizes;
    }

    /// Do what a click on `control` does.
    fn work(&mut self, room: &mut Room, controls: &mut Controls, control: Control) {
        match control {
            Control::Lamp => room.lamp ^= true,
            Control::Light(light) => room.lights[light - 1] ^= true,
            Control::Drawer(drawer) => room.drawers[drawer].1 ^= true,
            Control::Latch(owner) => room.things[owner].slot.toggle(),
            Control::Power => self.switch_power(room),
            Control::Trash => {
                if let Some((place, bin)) = room.place.zip(room.things.find(|thing| thing.object.bin.is_some())) {
                    room.dialog_at = room.top_of(&place, bin);
                }
                self.pages.open_dialog(Dialog::confirm("Empty Trash?", PageRequest::EmptyTrash));
            }
            Control::Note(note, Click::Settings) => {
                if let Some(place) = room.place {
                    room.dialog_at = room.pose(&place, note).position;
                }
                self.pages.open_settings();
            }
            Control::Note(_, Click::Import) => {
                #[cfg(target_os = "android")]
                crate::roms::pick(crate::roms::Pick::Disks);
                #[cfg(not(target_os = "android"))]
                self.player.ui.message("Import works in the headset only");
            }
            Control::Seat(to) => controls.seat = Some(room.change_seat(to)),
            Control::Door => room.go_through_door(),
        }
        self.player.redraw();
    }

    /// The power switch of the computer in the room.
    fn switch_power(&mut self, room: &Room) {
        if self.player.is_on() {
            self.player.power_off();
            self.sync();
        } else if !self.shows_cartridge() {
            self.power_on(room);
        }
    }

    fn power_on(&mut self, room: &Room) {
        self.player.set_first(room.first_disk());
        self.player.boot(Boot::new(room.keyboard_model.platform(), self.retro_replay));
        self.sync();
        self.player.ui.emulator_keys = true;
    }

    /// A floppy with `file` on it went into a drive that reads this side of its disk `image`: the release
    /// starts with that, or changes to it when it is the one running. A machine without a release only has it in its drive.
    fn insert_disk(&mut self, file: EmuFile, image: PathBuf, flipped: bool) {
        if self.player.booted {
            return;
        }
        let index = |file: &EmuFile| disks::index(file, &image, flipped);
        if let Some(index) = self.player.ui.playing.as_ref().and_then(index)
            && let Some(core) = self.player.core.as_mut()
        {
            if index < core.get_number_of_disks() {
                core.set_disk(index);
                self.player.disk = index;
                self.player.show_disk();
            }
            return;
        }
        self.player.side = index(&file).unwrap_or(0);
        self.player.picked = true;
        self.player.load(file);
    }

    pub(super) fn point(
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
                    room.hit_key(&place, aim.ray())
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
        let pointer = self.point_at_dialog(room, controls, input, &aim, pulled);
        if pointer.is_some() {
            return pointer;
        }
        let pointer = self.point_at_window(room, controls, actions, &aim, (pulled, gripped));
        if pointer.is_some() || controls.window.is_some() {
            return pointer;
        }
        let down = controls.hands[controls.active].down;
        let palm = Pose {
            position: now.palm.unwrap_or(aim.position),
            ..aim
        };
        let ray = aim.ray();
        let hit = room.pick(&place, ray, !busy);
        // What the trigger works by itself.
        match hit {
            Some((Hit::Control(control), _)) if pulled && !control.is_way() => {
                pulled = false;
                self.work(room, controls, control);
            }
            Some((Hit::Page(thing, right), _)) if pulled => {
                pulled = false;
                if let Some(paper) = &mut room.things[thing].paper {
                    paper.book.turn(right);
                }
            }
            _ => {}
        }
        if pulled && room.hits(&place, Role::Joystick, ray) {
            let joystick = room.index(Role::Joystick);
            controls.plays = !room.things[joystick].carried;
        }
        if controls.plays {
            return None;
        }
        let mouse = room.index(Role::Mouse);
        if pulled && room.drawer_of(mouse).is_none() && room.hits(&place, Role::Mouse, ray) {
            controls.slide = Some(Grab::new(
                &aim,
                &room.pose_of(&place, Role::Mouse),
                Vec3::ZERO,
            ));
        }
        if let Some(slide) = &controls.slide {
            self.slide_mouse(room, &place, slide.follow(&aim).position);
            let by = Vec2::new(push(now.stick.x, actions), -push(now.stick.y, actions)) * MOUSE_STICK_COUNTS;
            self.player.move_mouse(by.x as f64, by.y as f64);
            return None;
        }
        let mut taken = None;
        if let Some(owner) = controls.browse {
            let shown = room
                .shown_in_box(owner)
                .filter(|_| down && room.can_browse(owner));
            if grips[controls.active] && shown.is_some() {
                (taken, controls.browse) = (shown, None);
            } else if let Some(shown) = shown {
                room.browse(owner, now.stick.y, now.notches, actions.seconds);
                room.raise(owner);
                room.renderer.pointed = Some(shown);
                let to = room
                    .pose(&place, shown)
                    .at(room.things[shown].object.bounds().middle());
                return Some(Pointer { from: ray.from, to, on: None, icon: None });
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
                room.points_in(&place, owner, ray) || was.angle_between(ray.dir) < CYCLE_TURN
            };
            free && room.can_browse(owner) && stays()
        });
        if pushed
            && let Some((owner, was)) = &mut cycles
            && room.points_in(&place, *owner, ray)
        {
            *was = ray.dir;
        } else if pushed {
            let nearest = room.nearest(&place, None, 0.0, ray);
            let owner = nearest.map(|(thing, _)| room.holder_of(thing).unwrap_or(thing));
            let owner = owner.filter(|&owner| room.can_browse(owner));
            cycles = owner.map(|owner| (owner, ray.dir)).or(cycles);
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
                    if creates[controls.active] && room.is_box(owner) && !controls.has_mouse(room) {
                        self.open_create(room, &place, Some(shown), ray);
                    }
                    controls.cycles = cycles;
                    room.raise(owner);
                    room.renderer.pointed = Some(shown);
                    let to = room
                        .pose(&place, shown)
                        .at(room.things[shown].object.bounds().middle());
                    return Some(Pointer { from: ray.from, to, on: None, icon: None });
                }
            }
        }
        if pulled && let Some((thing, _)) = room.nearest(&place, None, 0.0, ray) {
            if let Some(owner) = room
                .holder_of(thing)
                .filter(|&owner| room.can_browse(owner))
            {
                room.show_in_box(owner, thing);
                controls.browse = Some(owner);
                return None;
            }
            if let Some(owner) = room.opened_by(thing) {
                if room.hits_lid(&place, owner, ray) {
                    room.turn_lid(owner);
                }
                pulled = false;
            }
        }
        let setup = room.setup(&place, ray);
        if pulled && setup.is_some() {
            self.player.ui.setup = setup;
            self.player.redraw();
            return None;
        }
        if pulled && let Some((Hit::Control(control), _)) = hit {
            self.work(room, controls, control);
            return None;
        }
        let nearest = room.nearest(&place, None, GRIP_MARGIN, ray);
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
            return Some(Pointer { from: ray.from, to, on: None, icon: None });
        }
        room.renderer.pointed_part = match hit {
            Some((Hit::Key(key), _)) => Some((room.index(Role::Keys), render::PointedPart::Key(key))),
            Some((Hit::Control(Control::Latch(owner)), _)) => {
                let lock = room.things[owner].object.zone.as_ref().and_then(|zone| zone.lock.as_ref());
                lock.and_then(|lock| Some((owner, render::PointedPart::Node(lock.node.as_deref()?))))
            }
            _ => None,
        };
        // The trigger's before the grip's.
        let has_part = room.renderer.pointed_part.is_some();
        let ejected = match hit {
            Some((Hit::Control(Control::Latch(owner)), _)) => room.things[owner].slot.holds(),
            _ => None,
        };
        room.renderer.pointed = ejected.or(nearest.map(|(thing, _)| thing)).filter(|_| !has_part);
        // It would tint what is read.
        room.renderer.pointed = room
            .renderer
            .pointed
            .filter(|&thing| !room.has_open_book(thing));
        let on = match (controls.held, hit) {
            (Some(screen), _) => {
                let hit = room.panel(&place, screen).hit(ray);
                hit.map(|(distance, uv)| (screen, distance, uv))
            }
            (None, Some((Hit::Screen(screen, uv), distance))) => Some((screen, distance, uv)),
            _ => None,
        };
        let on_nothing = on.is_none() && matches!(hit, None | Some((Hit::Screen(..) | Hit::Thing, _)));
        if creates[controls.active] && on_nothing && !controls.has_mouse(room) {
            let thing = nearest.map(|(thing, _)| thing);
            self.open_create(room, &place, thing, ray);
        }
        self.press_screen(room, controls, input, on.map(|(screen, _, uv)| (screen, uv)), pulled);
        let on = match (on, hit) {
            (Some((screen, distance, _)), _) => Some((distance, room.panel(&place, screen).rotation)),
            (None, None | Some((Hit::Screen(..) | Hit::Thing, _))) => None,
            (None, Some((Hit::Key(key), distance))) => {
                let key = room.renderer.keys()[key].pose.rotation;
                let up = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                Some((distance, room.pose_of(&place, Role::Keys).rotation * key * up))
            }
            (None, Some((_, distance))) => Some((distance, Quat::from_rotation_arc(Vec3::Z, -ray.dir))),
        };
        let icon = match hit {
            _ if controls.held.is_some() => None,
            Some((Hit::Key(_) | Hit::Page(..), _)) => None,
            Some((Hit::Control(control), _)) => room.control_icon(control),
            None | Some((Hit::Screen(..) | Hit::Thing, _)) => setup.map(Icon::changing).or_else(|| room.icon(&place, ray)),
        };
        let distance = on
            .map(|(distance, _)| distance)
            .or(nearest.map(|(_, distance)| distance));
        let to = ray.at(distance.unwrap_or(BEAM_LENGTH));
        Some(Pointer {
            from: ray.from,
            to,
            on: on.map(|(_, rotation)| (to, rotation)),
            icon,
        })
    }

    /// Have the trigger of the active hand press what it is `on`, and where.
    pub(super) fn press_screen(
        &mut self,
        room: &Room,
        controls: &mut Controls,
        input: &mut Input,
        on: Option<(Screen, Vec2)>,
        pulled: bool,
    ) {
        let down = controls.hands[controls.active].down;
        let mut pos = on.map_or(controls.pos, |(screen, uv)| room.pixel(screen, uv));
        if controls.held.is_some() && !controls.dragging {
            let (x, y) = (pos.0 - controls.pos.0, pos.1 - controls.pos.1);
            controls.dragging = x.hypot(y) > SLOP;
            if !controls.dragging {
                pos = controls.pos;
            }
        }
        if let Some(screen) = controls.held {
            if !down {
                controls.held = None;
                self.xr_touch(input, screen, TouchPhase::Ended, pos);
            } else if pos != controls.pos {
                self.xr_touch(input, screen, TouchPhase::Moved, pos);
            }
        } else if let Some((screen, _)) = on
            && pulled
            && controls.finger.is_none()
        {
            controls.held = Some(screen);
            controls.dragging = false;
            self.xr_touch(input, screen, TouchPhase::Started, pos);
        }
        controls.pos = pos;
    }

    /// What the fingertips do to the phone, the dialog and the keyboard. They have to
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
        let dialog = room.dialog().map(|_| Screen::Dialog);
        let has_ui = room.void.is_some() || room.is_there(room.index(Role::Ui));
        let ui = has_ui.then_some(Screen::Ui);
        let keyboard = room.pose_of(&place, Role::Keys);
        for (i, now) in actions.hands.iter().enumerate() {
            let last = std::mem::replace(&mut controls.tips[i], now.tip);
            controls.dots[i] = now.tip;
            let Some(tip) = now.tip else {
                if let Some(finger) = controls.finger.take_if(|finger| finger.hand == i) {
                    self.xr_touch(input, finger.screen, TouchPhase::Cancelled, finger.pos);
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
                self.player.ui.emulator_keys = true;
            }
            if let Some(mut finger) = controls.finger.take_if(|finger| finger.hand == i) {
                let (screen, panel) = (finger.screen, room.panel(&place, finger.screen));
                let (uv, height) = panel.find(tip);
                finger.deepest = finger.deepest.max(-height);
                let along = ((uv - finger.start) * panel.size).length();
                if finger.offset.is_none() && along > TIP_SLOP + finger.deepest.min(SLANT) {
                    finger.offset = Some(uv - finger.start);
                }
                let back = finger.offset.is_none() && height > RETREAT - finger.deepest;
                if height > LIFT || back || !inside(uv) {
                    self.xr_touch(input, screen, TouchPhase::Ended, finger.pos);
                } else {
                    if let Some(offset) = finger.offset {
                        let pos = room.pixel(screen, uv - offset);
                        if pos != finger.pos {
                            finger.pos = pos;
                            self.xr_touch(input, screen, TouchPhase::Moved, pos);
                        }
                    }
                    controls.finger = Some(finger);
                }
            } else if controls.finger.is_none()
                && controls.held.is_none()
                && controls.keys[i].is_none()
                && let Some(last) = last
            {
                let touched = dialog.into_iter().chain(ui).find_map(|screen| {
                    let panel = room.panel(&place, screen);
                    let ((uv, height), (from, above)) = (panel.find(tip), panel.find(last));
                    let start = from.lerp(uv, above / (above - height));
                    (height <= 0.0 && above > 0.0 && inside(start)).then_some((screen, start, height))
                });
                if let Some((screen, start, height)) = touched {
                    let pos = room.pixel(screen, start);
                    controls.finger = Some(Finger { screen, hand: i, pos, start, deepest: -height, offset: None });
                    self.xr_touch(input, screen, TouchPhase::Started, pos);
                }
            }
            if let Some(finger) = controls.finger.as_ref().filter(|f| f.hand == i) {
                let panel = room.panel(&place, finger.screen);
                let at = finger.offset.map_or(finger.start, |_| panel.find(tip).0);
                controls.dots[i] = Some(panel.at(at));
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

    /// Open the dialog that makes a thing, or changes `thing`, over it.
    fn open_create(&mut self, room: &mut Room, place: &Pose, thing: Option<ThingId>, ray: Ray) {
        if let Some((path, design)) = room.create(place, thing, ray) {
            room.dialog_at = thing.map_or(place.at(room.create_at), |thing| room.top_of(place, thing));
            self.pages.open_create(path, design);
            self.player.redraw();
        }
    }

    /// Slide the mouse towards `to` on what it is on, and the emulator's with it.
    fn slide_mouse(&mut self, room: &mut Room, place: &Pose, to: Vec3) {
        let index = room.index(Role::Mouse);
        let mouse = room.rest(place, index);
        room.things[index].fall = None;
        let at = room.shapes.slide(place.find(mouse.position), place.find(to), room.mixed);
        let position = place.at(at);
        let moved = mouse.find(position) * MOUSE_COUNTS;
        self.player.move_mouse(moved.x as f64, moved.z as f64);
        room.things[index].pose = Some(Pose { position, ..mouse });
    }

    /// Let go of the keyboard's keys that the hands have down.
    pub(super) fn release_keys(&mut self, room: &Room, controls: &mut Controls) {
        for held in &mut controls.keys {
            if let Some(key) = held.take() {
                self.xr_key(room, key, false);
            }
        }
    }
}
