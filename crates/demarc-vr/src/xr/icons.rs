//! The icons where the beam ends, for what the trigger or the stick does there.

use ab_glyph::{Font, FontRef};
use wgpu::util::DeviceExt;

use super::*;

const PIXELS: u32 = 64;
/// Of the glyph, without the edge.
const GLYPH_PIXELS: f32 = 48.0;
const EDGE: f32 = 4.0;
/// How large one is at a distance of a metre, and at least.
const SIZE: f32 = 0.04;
const MIN_SIZE: f32 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Icon {
    GoTo,
    Open,
    Close,
    Eject,
    Power,
    LightOn,
    LightOff,
    Browse,
    Resize,
    Monitor,
    Keyboard,
    Mouse,
    Joystick,
    Trash,
    Settings,
    Import,
}

impl Icon {
    const ALL: [Self; 16] = [
        Self::GoTo,
        Self::Open,
        Self::Close,
        Self::Eject,
        Self::Power,
        Self::LightOn,
        Self::LightOff,
        Self::Browse,
        Self::Resize,
        Self::Monitor,
        Self::Keyboard,
        Self::Mouse,
        Self::Joystick,
        Self::Trash,
        Self::Settings,
        Self::Import,
    ];

    /// For a click on what `is_open`.
    pub(super) fn turning(is_open: bool) -> Self {
        if is_open { Self::Close } else { Self::Open }
    }

    /// For a click on a light that `is_on`.
    pub(super) fn switching(is_on: bool) -> Self {
        if is_on { Self::LightOff } else { Self::LightOn }
    }

    /// For a click that opens the setup picker.
    pub(super) fn changing(setup: Setup) -> Self {
        match setup {
            Setup::Monitor(_) => Self::Monitor,
            Setup::Keyboard(_) => Self::Keyboard,
        }
    }

    /// In our own font, which has no joystick.
    fn glyph(self) -> Option<char> {
        match self {
            Self::GoTo => Some('\u{f0583}'),
            Self::Open => Some('\u{f011d}'),
            Self::Close => Some('\u{f0120}'),
            Self::Eject => Some('\u{f01ea}'),
            Self::Power => Some('\u{f0425}'),
            Self::LightOn => Some('\u{f06e8}'),
            Self::LightOff => Some('\u{f0e4f}'),
            Self::Browse => Some('\u{f1206}'),
            Self::Resize => Some('\u{f01be}'),
            Self::Monitor => Some('\u{f0379}'),
            Self::Keyboard => Some('\u{f030c}'),
            Self::Mouse => Some('\u{f037d}'),
            Self::Trash => Some('\u{f06cc}'),
            Self::Settings => Some('\u{f0493}'),
            Self::Import => Some('\u{f02fa}'),
            Self::Joystick => None,
        }
    }

    /// How much of each pixel it covers.
    fn cover(self) -> Vec<f32> {
        match self.glyph() {
            Some(c) => glyph(c),
            None => joystick(),
        }
    }

    /// Where it is drawn at `center`, for an eye at `eye`.
    pub(super) fn panel(center: Vec3, eye: Vec3) -> Panel {
        let size = (center.distance(eye) * SIZE).max(MIN_SIZE);
        let rotation = floating::facing(center, eye).rotation;
        Panel { center, rotation, size: Vec2::splat(size) }
    }
}

/// `c`, as large as fits, in the middle.
fn glyph(c: char) -> Vec<f32> {
    let mut cover = vec![0.0; (PIXELS * PIXELS) as usize];
    let font = FontRef::try_from_slice(crate::FONT).expect("our own font");
    let outline = |scale: f32| font.outline_glyph(font.glyph_id(c).with_scale(scale));
    let Some(whole) = outline(GLYPH_PIXELS) else { return cover };
    let bounds = whole.px_bounds();
    let scale = GLYPH_PIXELS * GLYPH_PIXELS / bounds.width().max(bounds.height());
    let Some(outline) = outline(scale) else { return cover };
    let bounds = outline.px_bounds();
    let left = ((PIXELS as f32 - bounds.width()) / 2.0) as u32;
    let top = ((PIXELS as f32 - bounds.height()) / 2.0) as u32;
    outline.draw(|x, y, amount| {
        let (x, y) = (x + left, y + top);
        if x < PIXELS && y < PIXELS {
            cover[(y * PIXELS + x) as usize] = amount.min(1.0);
        }
    });
    cover
}

/// A ball on a stick on a base with a button.
fn joystick() -> Vec<f32> {
    let block = |at: Vec2, center: Vec2, half: Vec2, corner: f32| {
        ((at - center).abs() - half + corner).max(Vec2::ZERO).length() - corner
    };
    pixels()
        .map(|at| {
            let ball = at.distance(Vec2::new(32.0, 17.0)) - 9.0;
            let stick = block(at, Vec2::new(32.0, 32.0), Vec2::new(3.0, 12.0), 0.0);
            let base = block(at, Vec2::new(32.0, 48.5), Vec2::new(22.0, 7.5), 4.0);
            let button = block(at, Vec2::new(17.5, 37.5), Vec2::new(5.0, 2.0), 1.0);
            (0.5 - ball.min(stick).min(base).min(button)).clamp(0.0, 1.0)
        })
        .collect()
}

/// The middle of each.
fn pixels() -> impl Iterator<Item = Vec2> {
    (0..PIXELS * PIXELS).map(|i| Vec2::new((i % PIXELS) as f32, (i / PIXELS) as f32) + 0.5)
}

/// `cover`, grown by `EDGE`.
fn grown(cover: &[f32]) -> Vec<f32> {
    let reach = EDGE as i32;
    let side = PIXELS as i32;
    let near = |x: i32, y: i32| {
        let around = (-reach..=reach).flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)));
        around
            .filter(|(dx, dy)| (0..side).contains(&(x + dx)) && (0..side).contains(&(y + dy)))
            .map(|(dx, dy)| {
                let fade = (EDGE - (dx as f32).hypot(dy as f32)).clamp(0.0, 1.0);
                cover[((y + dy) * side + x + dx) as usize] * fade
            })
            .fold(0.0, f32::max)
    };
    (0..side * side).map(|i| near(i % side, i / side)).collect()
}

pub(super) struct Icons([Target; Icon::ALL.len()]);

impl Icons {
    pub(super) fn new(xr: &Device) -> Result<Self> {
        let shader = xr.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("icon"),
            source: wgpu::ShaderSource::Wgsl(include_str!("icon.wgsl").into()),
        });
        let pipeline = xr.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("icon"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                targets: &[Some(FORMAT.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let mut targets = Vec::new();
        for icon in Icon::ALL {
            let mut target = Target::new(xr, (PIXELS, PIXELS))?;
            draw(xr, &pipeline, icon, &mut target)?;
            targets.push(target);
        }
        let targets = targets.try_into();
        Ok(Self(targets.map_err(|_| anyhow::anyhow!("not all icons"))?))
    }

    pub(super) fn target(&self, icon: Icon) -> &Target {
        &self.0[icon as usize]
    }
}

fn draw(xr: &Device, pipeline: &wgpu::RenderPipeline, icon: Icon, target: &mut Target) -> Result<()> {
    let cover = icon.cover();
    let both = cover.iter().zip(grown(&cover));
    let bytes: Vec<_> = both.flat_map(|(a, b)| [*a, b].map(|v| (v * 255.0) as u8)).collect();
    let texture = xr.device.create_texture_with_data(
        &xr.queue,
        &wgpu::TextureDescriptor {
            label: Some("icon"),
            size: wgpu::Extent3d { width: PIXELS, height: PIXELS, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        Default::default(),
        &bytes,
    );
    let group = xr.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("icon"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
        }],
    });
    target.draw(|view| {
        let mut encoder = xr.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin_pass(&mut encoder, view, wgpu::Color::TRANSPARENT);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        xr.queue.submit([encoder.finish()]);
    })
}
