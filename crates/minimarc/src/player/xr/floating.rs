//! A window in the air with a terminal in it.

use super::*;
use crate::player::terminal::{self, Layout};

/// In metres.
const WIDTH: f32 = 0.8;
/// Where its middle starts, from the head: over the monitor.
const START: Vec3 = Vec3::new(0.0, 0.38, -0.85);
/// How far up or down it the trigger pulls for the system's keyboard to come or go, of its height.
const SWIPE: f32 = 0.15;
/// How many lines the stick scrolls in a second.
const SCROLL_SPEED: f32 = 40.0;
const FILE: &str = "window.json";

pub(super) struct Floating {
    pub(super) pose: Pose,
    /// There is a terminal in it.
    pub(super) shown: bool,
    pub(super) target: Target,
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
    /// Lines to scroll that are not a whole one yet.
    scroll: f32,
}

/// What the active hand does with it.
pub(super) enum Hold {
    Carry(Grab, Press),
    /// The trigger was pulled that far down it.
    Press(f32),
}

/// `at`, turned to `head`.
pub(super) fn facing(at: Vec3, head: Vec3) -> Pose {
    let to = head - at;
    let yaw = to.x.atan2(to.z);
    let pitch = -to.y.atan2(to.x.hypot(to.z));
    Pose {
        position: at,
        rotation: Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch),
        scale: 1.0,
    }
}

impl Floating {
    fn new(xr: &Device, gfx: &Gfx) -> Result<Self> {
        let (width, height) = terminal::WINDOW.pixels();
        let size = (width as u32, height as u32);
        let texture = create_frame_texture(&gfx.device, size.0, size.1);
        let whole: Vec<u8> = [0.0f32, 0.0, 1.0, 1.0].iter().flat_map(|v| v.to_ne_bytes()).collect();
        let crop = gfx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("window"),
            size: whole.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gfx.queue.write_buffer(&crop, 0, &whole);
        let group = create_bind_group(&gfx.device, &gfx.bind_layout, &texture, &gfx.sampler, &crop);
        Ok(Self {
            pose: Pose::IDENTITY,
            shown: false,
            target: Target::new(xr, size)?,
            texture,
            group,
            scroll: 0.0,
        })
    }

    fn panel(&self) -> Panel {
        let (width, height) = terminal::WINDOW.pixels();
        Panel {
            center: self.pose.position,
            rotation: self.pose.rotation,
            size: Vec2::new(WIDTH, WIDTH * height as f32 / width as f32),
        }
    }

    /// Show `pixels`, of which those `rows` have changed.
    fn draw(&mut self, gfx: &Gfx, layout: &Layout, pixels: &[u32], rows: std::ops::Range<usize>) -> Result<()> {
        let (width, _) = layout.pixels();
        gfx.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d { x: 0, y: rows.start as u32, z: 0 },
                ..self.texture.as_image_copy()
            },
            frame_bytes(&pixels[rows.start * width..rows.end * width]),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width as u32 * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: width as u32,
                height: rows.len() as u32,
                depth_or_array_layers: 1,
            },
        );
        self.target.draw(|view| {
            let mut encoder = gfx.device.create_command_encoder(&Default::default());
            {
                let mut pass = begin_pass(&mut encoder, view, wgpu::Color::BLACK);
                pass.set_pipeline(&gfx.plain_pipeline);
                pass.set_bind_group(0, &self.group, &[]);
                pass.draw(0..3, 0..1);
            }
            gfx.queue.submit([encoder.finish()]);
        })
    }
}

impl Room {
    /// Where the window is, while it is seen.
    pub(super) fn window(&self) -> Option<Panel> {
        let window = self.floating.as_ref().filter(|window| window.shown)?;
        self.void.is_none().then(|| window.panel())
    }

    /// How far along a ray the window is, and where on it, whatever is before it.
    pub(super) fn ray_to_window(&self, from: Vec3, dir: Vec3) -> Option<(f32, Vec2)> {
        self.window()?.hit(from, dir).filter(|(_, uv)| inside(*uv))
    }

    fn hit_window(&self, place: &Pose, from: Vec3, dir: Vec3) -> Option<(f32, Vec2)> {
        let hit = self.ray_to_window(from, dir)?;
        let nearest = self.nearest(place, None, 0.0, from, dir);
        nearest.is_none_or(|(_, distance)| distance > hit.0).then_some(hit)
    }

    /// Put the window in front of the head, over the monitor.
    pub(super) fn summon_window(&mut self) {
        let head = self.head.unwrap_or(Pose::IDENTITY);
        if let Some(window) = &mut self.floating {
            window.pose = facing(head.upright().at(START), head.position);
        }
    }

    pub(super) fn save_window(&self) {
        if let Some(window) = self.floating.as_ref().filter(|window| window.shown)
            && let Some(file) = self.file(FILE)
            && let Err(e) = std::fs::write(&file, written_place(Some(window.pose)))
        {
            tracing::warn!("{}: {e}", file.display());
        }
    }
}

impl App {
    /// Have the window show the terminal, if that is to be in one.
    pub(super) fn update_window(&mut self, xr: &Device, room: &mut Room) -> Result<()> {
        let terminal = self.terminal.as_mut().filter(|terminal| terminal.floats());
        let (Some(terminal), Some(gfx)) = (terminal, self.gfx.as_ref()) else {
            if let Some(window) = &mut room.floating {
                window.shown = false;
            }
            return Ok(());
        };
        if room.floating.is_none() {
            room.floating = Some(Floating::new(xr, gfx)?);
        }
        let opens = room.floating.as_ref().is_some_and(|window| !window.shown);
        if opens {
            room.summon_window();
        }
        let head = room.head.unwrap_or(Pose::IDENTITY);
        let file = room.file(FILE).filter(|_| opens).and_then(|file| std::fs::read(file).ok());
        let Some(window) = &mut room.floating else { return Ok(()) };
        if let Some(pose) = file.and_then(|file| read_place(&file, head.position)) {
            window.pose = pose;
        }
        let rows = terminal.draw();
        let rows = if opens { Some(0..terminal.layout.pixels().1) } else { rows };
        if let Some(rows) = rows {
            window.draw(gfx, terminal.layout, terminal.pixels(), rows)?;
            window.shown = true;
        }
        Ok(())
    }

    /// What the active hand, at `aim`, does with the window, if it is at that.
    pub(super) fn point_at_window(
        &mut self,
        room: &mut Room,
        controls: &mut Controls,
        actions: &Actions,
        aim: &Pose,
        (pulled, gripped): (bool, bool),
    ) -> Option<Pointer> {
        let Some(panel) = room.window() else {
            controls.window = None;
            return None;
        };
        let place = room.place?;
        let (from, dir) = (aim.position, aim.rotation * Vec3::NEG_Z);
        let stick = push(actions.hands[controls.active].stick.y, actions);
        let on = |(distance, _): (f32, Vec2)| {
            let to = from + dir * distance;
            Pointer { from, to, on: Some((to, panel.rotation)), icon: None }
        };
        let busy = controls.is_busy();
        let hit = match &mut controls.window {
            Some(Hold::Carry(grab, _)) => {
                grab.adjust(0.0, (stick * PUSH_SPEED).exp());
                let to = grab.follow(aim).position;
                let head = room.head.unwrap_or(Pose::IDENTITY);
                if let Some(window) = &mut room.floating {
                    window.pose = facing(to, head.position);
                }
                return Some(Pointer { from, to, on: None, icon: None });
            }
            Some(Hold::Press(start)) => {
                let hit = panel.hit(from, dir);
                if !controls.hands[controls.active].down {
                    let down = hit.map_or(0.0, |(_, uv)| uv.y - *start);
                    if down.abs() > SWIPE {
                        self.ui.soft_keyboard = down < 0.0;
                    }
                    controls.window = None;
                }
                return hit.map(on);
            }
            None if busy => return None,
            None => room.hit_window(&place, from, dir)?,
        };
        if gripped && let Some(window) = &room.floating {
            controls.window = Some(Hold::Carry(Grab::new(aim, &window.pose, Vec3::ZERO), Press::TAKES));
        } else if pulled {
            self.ui.emulator_keys = true;
            controls.window = Some(Hold::Press(hit.1.y));
        }
        if let (Some(window), Some(terminal)) = (&mut room.floating, &mut self.terminal) {
            window.scroll += stick * SCROLL_SPEED;
            let lines = window.scroll.trunc();
            window.scroll -= lines;
            terminal.scroll(lines as i32);
        }
        room.renderer.pointed = None;
        Some(on(hit))
    }
}
