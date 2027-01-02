//! The dialog in the air, over what it is about.

use super::*;
use crate::pages::DIALOG_WIDTH;

/// Pixels of a point.
const SCALE: f32 = 1.5;
const MAX_HEIGHT: f32 = 1100.0;
/// How wide it is, in metres, at `DISTANCE` from the eyes. It looks as large further away or nearer.
const WIDTH: f32 = 0.3;
const DISTANCE: f32 = 0.8;
/// The nearest it gets to the eyes.
const NEAREST: f32 = 0.25;
/// Between it and what it is over.
const GAP: f32 = 0.03;
/// How far in front of what would hide it, as a part of the way there.
const CLEAR: f32 = 0.95;
/// Where it is looked for what would hide it, across and down: a shelf is thin.
const PROBES: (usize, usize) = (6, 50);

pub(super) struct FloatingDialog {
    pose: Pose,
    /// Which one it is, see `VrPages::in_room`, while it is seen.
    shown: Option<u32>,
    pub(super) target: Target,
    /// What of `target` it takes up, from the top left.
    pub(super) size: (u32, u32),
    renderer: egui_wgpu::Renderer,
}

/// One of `size` pixels at `pose`.
fn panel(pose: &Pose, size: (u32, u32)) -> Panel {
    pose.panel(&Panel {
        center: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        size: Vec2::new(WIDTH, WIDTH * size.1 as f32 / size.0 as f32),
    })
}

impl FloatingDialog {
    fn new(xr: &Device) -> Result<Self> {
        let size = ((DIALOG_WIDTH * SCALE) as u32, (MAX_HEIGHT * SCALE) as u32);
        Ok(Self {
            pose: Pose::IDENTITY,
            shown: None,
            target: Target::new(xr, size)?,
            size,
            renderer: egui_wgpu::Renderer::new(&xr.device, FORMAT, Default::default()),
        })
    }

    fn draw(&mut self, xr: &Device, jobs: &[egui::ClippedPrimitive], mut textures: egui::TexturesDelta) -> Result<()> {
        for (id, deltas) in &textures.set {
            for delta in deltas {
                self.renderer.update_texture(&xr.device, &xr.queue, *id, delta);
            }
        }
        let free = std::mem::take(&mut textures.free);
        textures.clear();
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.target.size.0, self.target.size.1],
            pixels_per_point: SCALE,
        };
        let Self { target, renderer, .. } = self;
        let drawn = target.draw(|view| {
            let mut encoder = xr.device.create_command_encoder(&Default::default());
            let extra = renderer.update_buffers(&xr.device, &xr.queue, &mut encoder, jobs, &screen);
            {
                let mut pass = begin_pass(&mut encoder, view, wgpu::Color::BLACK);
                renderer.render(&mut pass, jobs, &screen);
            }
            xr.queue.submit(extra.into_iter().chain([encoder.finish()]));
        });
        for id in &free {
            renderer.free_texture(id);
        }
        drawn
    }
}

impl Room {
    /// Where the dialog is, while it is seen.
    pub(super) fn dialog(&self) -> Option<Panel> {
        let dialog = self.dialog.as_ref().filter(|dialog| dialog.shown.is_some())?;
        self.void.is_none().then(|| panel(&dialog.pose, dialog.size))
    }

    /// Keep the dialog before the eyes when those are moved `by`.
    pub(super) fn move_dialog(&mut self, by: &Pose) {
        if let Some(dialog) = &mut self.dialog {
            dialog.pose = by.put(&dialog.pose);
        }
    }

    /// How far along a ray the window or the dialog is, whatever is before it.
    pub(super) fn ray_to_pane(&self, ray: Ray) -> Option<f32> {
        let dialog = self.dialog().and_then(|panel| panel.hit(ray)).filter(|(_, uv)| inside(*uv));
        let both = self.ray_to_window(ray).into_iter().chain(dialog);
        both.map(|(distance, _)| distance).min_by(f32::total_cmp)
    }

    /// The middle of `thing`, as high as its highest corner.
    pub(super) fn top_of(&self, place: &Pose, thing: ThingId) -> Vec3 {
        let object = self.things[thing].object;
        let (pose, bounds) = (self.pose(place, thing), object.bin.unwrap_or_else(|| object.bounds()));
        let x = [bounds.min.x, bounds.max.x];
        let corners = x.into_iter().flat_map(|x| [bounds.min.y, bounds.max.y].map(|y| (x, y)));
        let corners = corners.flat_map(|(x, y)| [bounds.min.z, bounds.max.z].map(|z| Vec3::new(x, y, z)));
        let top = corners.map(|corner| pose.at(corner).y).max_by(f32::total_cmp);
        let middle = pose.at(bounds.middle());
        middle.with_y(top.unwrap_or(middle.y))
    }

    /// How far along a ray the first thing is that would hide the dialog.
    fn ray_to_any(&self, place: &Pose, ray: Ray) -> Option<f32> {
        let thing = self.nearest(place, None, 0.0, ray).filter(|(thing, _)| !self.things[*thing].carried);
        let inner = ray.within(place);
        let blocks = self.shapes.blocks.iter().filter(|_| !self.mixed);
        let blocks = blocks.filter_map(|block| scene::hit_box(block.min, block.max, 0.0, inner));
        let window = self.ray_to_window(ray).map(|(distance, _)| distance);
        let all = blocks.map(|distance| distance * place.scale).chain(thing.map(|(_, distance)| distance)).chain(window);
        all.min_by(f32::total_cmp)
    }

    /// Have the dialog over `dialog_at`, turned to the eyes. What would hide it has it come closer, and as much
    /// smaller.
    fn place_dialog(&mut self) {
        let Some((place, dialog)) = self.place.zip(self.dialog.as_ref()) else { return };
        let head = self.head.unwrap_or(Pose::IDENTITY).position;
        let (width, height) = dialog.size;
        let scale = self.dialog_at.distance(head) / DISTANCE;
        let up = GAP + WIDTH * height as f32 / width as f32 / 2.0 * scale;
        let whole = Pose { scale, ..floating::facing(self.dialog_at + Vec3::Y * up, head) };
        let panel = panel(&whole, dialog.size);
        let part = |i: usize, n: usize| i as f32 / (n - 1) as f32;
        let probes = (0..PROBES.0 * PROBES.1).map(|i| Vec2::new(part(i % PROBES.0, PROBES.0), part(i / PROBES.0, PROBES.1)));
        let free = probes.filter_map(|uv| {
            let to = panel.at(uv) - head;
            let hit = self.ray_to_any(&place, Ray::new(head, to.normalize_or(Vec3::NEG_Z)))?;
            Some(hit / to.length() * CLEAR)
        });
        let least = NEAREST / whole.position.distance(head).max(NEAREST);
        let part = free.fold(1.0, f32::min).max(least);
        let pose = Pose { position: head.lerp(whole.position, part), scale: scale * part, ..whole };
        if let Some(dialog) = &mut self.dialog {
            dialog.pose = pose;
        }
    }
}

impl VrApp {
    /// Have the room show the dialog that is open, if one is.
    pub(super) fn draw_dialog(&mut self, xr: &Device, room: &mut Room, input: &mut Input) -> Result<()> {
        let open = self.pages.in_room();
        if open.is_none() {
            if let Some(dialog) = &mut room.dialog {
                dialog.shown = None;
            }
            return Ok(());
        }
        if room.dialog.is_none() {
            room.dialog = Some(FloatingDialog::new(xr)?);
        }
        let Some(dialog) = &mut room.dialog else { return Ok(()) };
        let opens = dialog.shown != open;
        if opens {
            input.clear_dialog();
        }
        let ctx = self.pages.dialog_ctx().clone();
        ctx.set_pixels_per_point(SCALE);
        let mut size = egui::Vec2::ZERO;
        let raw = input.take_dialog(egui::vec2(DIALOG_WIDTH, MAX_HEIGHT));
        let output = ctx.run_ui(raw, |ui| {
            let drawn = self.pages.draw_in_room(&mut self.player.ui, ui.ctx());
            if drawn != egui::Vec2::ZERO {
                size = drawn;
            }
        });
        let root = output.viewport_output.get(&egui::ViewportId::ROOT);
        self.player.redraw |= root.is_some_and(|root| root.repaint_delay.is_zero());
        let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
        dialog.draw(xr, &jobs, output.textures_delta)?;
        let now = self.pages.in_room();
        if now != open {
            dialog.shown = now;
            return Ok(());
        }
        let height = ((size.y * SCALE).round() as u32).clamp(1, dialog.target.size.1);
        let grown = height as i32 - dialog.size.1 as i32;
        dialog.size.1 = height;
        dialog.shown = open;
        if opens {
            room.place_dialog();
        } else if grown != 0 {
            // Its top stays.
            let down = WIDTH / dialog.size.0 as f32 * grown as f32 / 2.0;
            dialog.pose.position = dialog.pose.at(Vec3::NEG_Y * down);
        }
        Ok(())
    }

    /// What the active hand, at `aim`, does with the dialog, if it is at that.
    pub(super) fn point_at_dialog(
        &mut self,
        room: &mut Room,
        controls: &mut Controls,
        input: &mut Input,
        aim: &Pose,
        pulled: bool,
    ) -> Option<Pointer> {
        let holds = controls.held == Some(Screen::Dialog);
        let Some(panel) = room.dialog() else {
            if holds {
                controls.held = None;
            }
            return None;
        };
        if controls.is_busy() && !holds {
            return None;
        }
        let ray = aim.ray();
        let hit = panel.hit(ray).filter(|(_, uv)| holds || inside(*uv));
        if hit.is_none() && !holds {
            return None;
        }
        self.press_screen(room, controls, input, hit.map(|(_, uv)| (Screen::Dialog, uv)), pulled);
        room.renderer.pointed = None;
        let to = ray.at(hit.map_or(BEAM_LENGTH, |(distance, _)| distance));
        Some(Pointer { from: ray.from, to, on: hit.map(|_| (to, panel.rotation)), icon: None })
    }
}
