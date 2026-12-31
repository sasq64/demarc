//! What the window and the headset both have around the app.

use super::*;

pub(super) struct VrSession {
    pub(super) room: Room,
    pub(super) crt: Crt,
    pub(super) controls: Controls,
    pub(super) input: Input,
    pub(super) pace: Pace,
    pub(super) sound: sound::Sound,
    /// The picture shows in the next frame, see `Settings::black_frames`.
    pub(super) lit: bool,
}

impl VrSession {
    /// Have `app` draw with the device of `xr`.
    pub(super) fn new(app: &mut VrApp, xr: &Device) -> Result<Self> {
        let room = Room::new(xr)?;
        let gfx = Gfx::new(xr.device.clone(), xr.queue.clone(), FORMAT, UI_PIXELS, UI_SCALE);
        let crt = Crt::new(xr, &gfx);
        app.player.gfx = Some(gfx);
        Ok(Self {
            room,
            crt,
            controls: Controls::default(),
            input: Input::new(),
            pace: Pace::default(),
            sound: Default::default(),
            lit: true,
        })
    }

    /// Do what `actions` has. Comes before the frame is drawn.
    pub(super) fn act(&mut self, app: &mut VrApp, actions: &Actions) -> Vec<Pointer> {
        let Self { room, controls, input, .. } = self;
        let pointers = app.controls(room, controls, input, actions);
        self.sound.update(&app.player.audio, room.heard(actions.head), room.shapes.is_hall());
        if let Some(head) = &actions.head {
            app.player.redraw |= room.pick_level(head);
        }
        pointers
    }

    /// Get the frame after the one at `time` ready. Comes after that is handed in. Whether the
    /// real room came or went.
    pub(super) fn advance(&mut self, app: &mut VrApp, xr: &Device, time: i64, period: i64) -> Result<bool> {
        self.lit = app.advance(&mut self.pace, time, period);
        let Self { room, crt, controls, input, .. } = self;
        let mixed = room.mixed;
        app.refresh_room(xr, room, controls, crt, input)?;
        Ok(room.mixed != mixed)
    }
}
