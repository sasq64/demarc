//! The window: the VICE libretro core through the lottes CRT shader, with the
//! picker drawn over it.

use retro_core::libretro;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use tracing::info;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceId, ElementState, KeyEvent, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::window::{Window, WindowId};

use retro_core::audio::{AudioSink, rate_adjust, smooth_fill};
use retro_core::backend::{Backend, VideoFrame, frame_bytes};
use retro_core::retro_emu::RetroCoreThreaded;
use retro_core::{dylib_name, find_core};

use crate::load::{Demo, Loaded, Loader, Picture, Platform};
use crate::media::{self, Media};
use crate::roms::{MissingRoms, Pick, RomKind};
use crate::stars::Stars;
use crate::ui::{Button, Ui};
use database::emu_file::EmuFile;
use release_io::workfile::WorkFile;

const WINDOW_SIZE: (u32, u32) = (720, 576);

/// How far a finger has to travel, in logical pixels, before it is a pan or a
/// vertical drag. Past egui's `max_click_dist`, so a pan never clicks.
const PAN_SLOP: f64 = 12.0;
/// How far a finger travels to arm the next demo, or quitting, in millimetres.
const NEXT_DIST: f32 = 20.0;
/// The finger the mouse is on the emulator.
const MOUSE_FINGER: u64 = u64::MAX;
/// How far a finger has to travel, in physical pixels, before it is a swipe,
/// and how long it may take to get there.
const SWIPE_DIST: f64 = 80.0;
const SWIPE_TIME: Duration = Duration::from_millis(500);
/// Phone text is read at arm's length on a small screen.
const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));
const UI_ZOOM: f32 = if MOBILE { 2.0 } else { 1.0 };
/// Window height in logical pixels past which the UI stops growing with it.
const UI_MAX_HEIGHT: f32 = if MOBILE { 600.0 } else { f32::INFINITY };
/// A second headset tap within this skips to the next release.
const DOUBLE_TAP: Duration = Duration::from_millis(400);
/// Core frames a key is held at least, see `App::flush_keys`; also what makes
/// a tap shorter than a frame land.
const MIN_KEY_FRAMES: u64 = 4;

// -------------------------------------------------------------------------
// Keyboard
// -------------------------------------------------------------------------

/// winit physical key → libretro keycode, for the keys a C64 has (or that VICE
/// maps onto one).
fn key_table() -> &'static [(KeyCode, libretro::retro_key)] {
    use KeyCode::*;
    use libretro::*;
    &[
        (Backspace, RETROK_BACKSPACE),
        (Tab, RETROK_TAB),
        (Enter, RETROK_RETURN),
        (NumpadEnter, RETROK_RETURN),
        (Escape, RETROK_ESCAPE),
        (Space, RETROK_SPACE),
        (Quote, RETROK_QUOTE),
        (Comma, RETROK_COMMA),
        (Minus, RETROK_MINUS),
        (Period, RETROK_PERIOD),
        (Slash, RETROK_SLASH),
        (Digit0, RETROK_0),
        (Digit1, RETROK_1),
        (Digit2, RETROK_2),
        (Digit3, RETROK_3),
        (Digit4, RETROK_4),
        (Digit5, RETROK_5),
        (Digit6, RETROK_6),
        (Digit7, RETROK_7),
        (Digit8, RETROK_8),
        (Digit9, RETROK_9),
        (Semicolon, RETROK_SEMICOLON),
        (Equal, RETROK_EQUALS),
        (BracketLeft, RETROK_LEFTBRACKET),
        (Backslash, RETROK_BACKSLASH),
        (BracketRight, RETROK_RIGHTBRACKET),
        (Backquote, RETROK_BACKQUOTE),
        (KeyA, RETROK_a),
        (KeyB, RETROK_b),
        (KeyC, RETROK_c),
        (KeyD, RETROK_d),
        (KeyE, RETROK_e),
        (KeyF, RETROK_f),
        (KeyG, RETROK_g),
        (KeyH, RETROK_h),
        (KeyI, RETROK_i),
        (KeyJ, RETROK_j),
        (KeyK, RETROK_k),
        (KeyL, RETROK_l),
        (KeyM, RETROK_m),
        (KeyN, RETROK_n),
        (KeyO, RETROK_o),
        (KeyP, RETROK_p),
        (KeyQ, RETROK_q),
        (KeyR, RETROK_r),
        (KeyS, RETROK_s),
        (KeyT, RETROK_t),
        (KeyU, RETROK_u),
        (KeyV, RETROK_v),
        (KeyW, RETROK_w),
        (KeyX, RETROK_x),
        (KeyY, RETROK_y),
        (KeyZ, RETROK_z),
        (Delete, RETROK_DELETE),
        (Insert, RETROK_INSERT),
        (Home, RETROK_HOME),
        (End, RETROK_END),
        (PageUp, RETROK_PAGEUP),
        (PageDown, RETROK_PAGEDOWN),
        (ArrowUp, RETROK_UP),
        (ArrowDown, RETROK_DOWN),
        (ArrowLeft, RETROK_LEFT),
        (ArrowRight, RETROK_RIGHT),
        (F1, RETROK_F1),
        (F2, RETROK_F2),
        (F3, RETROK_F3),
        (F4, RETROK_F4),
        (F5, RETROK_F5),
        (F6, RETROK_F6),
        (F7, RETROK_F7),
        (F8, RETROK_F8),
        (F9, RETROK_F9),
        (F10, RETROK_F10),
        (F11, RETROK_F11),
        (F12, RETROK_F12),
        (ShiftLeft, RETROK_LSHIFT),
        (ShiftRight, RETROK_RSHIFT),
        (ControlLeft, RETROK_LCTRL),
        (ControlRight, RETROK_RCTRL),
        (AltLeft, RETROK_LALT),
        (AltRight, RETROK_RALT),
        (SuperLeft, RETROK_LSUPER),
        (SuperRight, RETROK_RSUPER),
        (CapsLock, RETROK_CAPSLOCK),
    ]
}

fn retro_key(key: KeyCode) -> Option<libretro::retro_key> {
    let (_, code) = key_table().iter().find(|(k, _)| *k == key)?;
    Some(*code)
}

/// A key as `overrides.toml` names it: a `KeyCode` name, or a lone letter or digit.
pub(crate) fn key_by_name(key: &str) -> Option<libretro::retro_key> {
    let name = match key {
        c if c.len() == 1 && c.as_bytes()[0].is_ascii_digit() => format!("Digit{c}"),
        c if c.len() == 1 && c.as_bytes()[0].is_ascii_alphabetic() => {
            format!("Key{}", c.to_ascii_uppercase())
        }
        name => name.to_string(),
    };
    let (_, code) = key_table().iter().find(|(k, _)| format!("{k:?}") == name)?;
    Some(*code)
}

/// The character a key types, if it types exactly one.
fn typed_char(key: &Key) -> Option<char> {
    let Key::Character(s) = key else { return None };
    let mut chars = s.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// The bit of Android's meta state `code` holds.
fn meta_bit(code: KeyCode) -> i32 {
    match code {
        KeyCode::AltLeft => 0x10,
        KeyCode::AltRight => 0x20,
        KeyCode::ShiftLeft => 0x40,
        KeyCode::ShiftRight => 0x80,
        _ => 0,
    }
}

/// `meta` with the bits that say "either side" added.
fn full_meta(meta: i32) -> i32 {
    let alt = if meta & 0x30 != 0 { 0x02 } else { 0 };
    let shift = if meta & 0xc0 != 0 { 0x01 } else { 0 };
    meta | alt | shift
}

/// The Android keycode of a letter key, going by the letter winit fell back to.
fn letter_keycode(key: &Key) -> Option<i32> {
    let c = typed_char(key)?;
    c.is_ascii_lowercase().then(|| 29 + (c as i32 - 'a' as i32))
}

/// What a built-in keyboard types. It can be device 0 (the Unihertz Titan 2
/// Elite), which android-activity refuses a key map for.
#[cfg(target_os = "android")]
fn builtin_char(keycode: i32, meta: i32) -> Option<char> {
    use jni::JavaVM;
    use jni::objects::JValue;

    let app = crate::web::app()?;
    let result = (|| -> jni::errors::Result<i32> {
        // SAFETY: the pointer stays valid for as long as the activity.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread()?;
        let call = env.call_static_method(
            "android/view/KeyCharacterMap",
            "load",
            "(I)Landroid/view/KeyCharacterMap;",
            &[JValue::Int(0)],
        );
        if call.is_err() {
            let _ = env.exception_clear();
        }
        let map = call?.l()?;
        env.call_method(
            &map,
            "get",
            "(II)I",
            &[JValue::Int(keycode), JValue::Int(meta)],
        )?
        .i()
    })();
    let c = result.ok().filter(|&c| c > 0)?;
    char::from_u32(c as u32)
}

#[cfg(not(target_os = "android"))]
fn builtin_char(_keycode: i32, _meta: i32) -> Option<char> {
    None
}

/// The keys a C64 needs that a compact keyboard does not have: Alt picks a
/// digit, Shift+Alt the function key above it.
fn alt_key(key: KeyCode, shift: bool) -> Option<libretro::retro_key> {
    use KeyCode::*;
    use libretro::*;
    let i = match key {
        KeyQ => 0,
        KeyW => 1,
        KeyE => 2,
        KeyR => 3,
        KeyS => 4,
        KeyD => 5,
        KeyF => 6,
        KeyZ => 7,
        KeyX => 8,
        KeyC => 9,
        _ => return None,
    };
    let fkeys = [
        RETROK_ESCAPE,
        RETROK_F1,
        RETROK_F2,
        RETROK_F3,
        RETROK_F4,
        RETROK_F5,
        RETROK_F6,
        RETROK_F7,
    ];
    if shift {
        fkeys.get(i).copied()
    } else {
        Some(RETROK_0 + i as retro_key)
    }
}

/// The punctuation the other Alt combos reach, as the C64 key at that place
/// plus whether shift is part of the symbol. VICE's default keymap is
/// positional and has no entry for RETROK_DOLLAR and friends, so a shifted
/// symbol has to arrive as a genuine shifted keypress.
fn alt_symbol(key: KeyCode) -> Option<(libretro::retro_key, bool)> {
    use KeyCode::*;
    use libretro::*;
    Some(match key {
        KeyP => (RETROK_4, true),          // $
        KeyJ => (RETROK_3, true),          // #
        KeyL => (RETROK_2, true),          // "
        KeyN => (RETROK_COMMA, false),     // ,
        KeyM => (RETROK_PERIOD, false),    // .
        KeyO => (RETROK_MINUS, false),     // +
        KeyI => (RETROK_EQUALS, false),    // -
        KeyH => (RETROK_SEMICOLON, false), // :
        KeyK => (RETROK_QUOTE, false),     // ;
        KeyU => (RETROK_BACKQUOTE, false), // the C64's own left-arrow key
        _ => return None,
    })
}

// -------------------------------------------------------------------------
// Rendering
// -------------------------------------------------------------------------

const CRT_WGSL: &str = include_str!("crt.wgsl");

const FRAGMENT: &str = "fragment_normal";

/// Gap, in points, between the key bar and the soft keyboard.
const KEYBOARD_MARGIN: f32 = 16.0;

/// The C64's screen inside the core's frame; zooming pushes the border out.
const C64_SCREEN: (f32, f32) = (320.0, 200.0);

/// Border lines above the screen in VICE's 272 line PAL frame (37 below).
const PAL_TOP_BORDER: f32 = 35.0;

/// Texels of screen edge also zoomed away, so the shader's blur does not
/// bring the border colour back in.
const ZOOM_INSET: f32 = 0.5;

/// How far apart two fingers have to spread or close, as a ratio, to zoom.
const PINCH: f64 = 1.4;
/// How much a zoomed Amiga frame is enlarged in portrait.
const AMIGA_PORTRAIT_ZOOM: f32 = 1.25;
/// Mouse units per physical pixel a finger moves on an Amiga.
const MOUSE_SPEED: f64 = 1.0;

/// Where the picture lands in a window of `win` pixels, at display aspect
/// `aspect`: as large as fits, centred, aspect preserved.
fn fit_rect(win: (f32, f32), aspect: f32) -> (f32, f32, f32, f32) {
    let (win_w, win_h) = win;
    let aspect = if aspect > 0.0 { aspect } else { win_w / win_h };
    let (mut w, mut h) = (win_w, win_w / aspect);
    if h > win_h {
        h = win_h;
        w = win_h * aspect;
    }
    (
        ((win_w - w) * 0.5).floor(),
        ((win_h - h) * 0.5).floor(),
        w.floor().max(1.0),
        h.floor().max(1.0),
    )
}

/// `rect` on a page `dx` pixels right of the window `win`, cut back to what is
/// inside both, and the uv offset and scale of the
/// part of the picture left.
fn clip_rect(
    win: (f32, f32),
    rect: (f32, f32, f32, f32),
    dx: f32,
) -> ((f32, f32, f32, f32), [f32; 4]) {
    let (x, y, w, h) = rect;
    let x = x + dx;
    let (x0, y0) = (x.max(dx).max(0.0), y.max(0.0));
    let (x1, y1) = ((x + w).min(win.0 + dx.min(0.0)), (y + h).min(win.1));
    let (cw, ch) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let crop = [(x0 - x) / w, (y0 - y) / h, cw / w, ch / h];
    ((x0, y0, cw, ch), crop)
}

struct Gfx {
    window: Arc<Window>,
    instance: wgpu::Instance,
    /// None while the app is in the background on Android.
    surface: Option<wgpu::Surface<'static>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bind_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    crop: wgpu::Buffer,
    /// The border pushed off the screen's short sides.
    zoomed: bool,
    /// Zoom enlarges the frame rather than cropping a C64's border.
    plain_zoom: bool,
    /// Showing a picture, which zooms to cover the window.
    picture: bool,
    /// Display aspect the frame is presented at.
    aspect: f32,
    /// Whether `texture` holds a frame of the core that is running.
    has_frame: bool,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    stars: Stars,
}

/// The size of what is drawn on. An iOS window's inner size is its safe area,
/// but the view covers the screen.
fn surface_size(window: &Window) -> PhysicalSize<u32> {
    if cfg!(target_os = "ios") {
        window.outer_size()
    } else {
        window.inner_size()
    }
}

impl Gfx {
    fn new(window: Arc<Window>, ctx: &egui::Context) -> Result<Self> {
        let size = surface_size(&window);
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env()
                .with_display_handle(Box::new(window.clone())),
        );
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::default(),
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("c64"),
                required_limits:
                    wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            }))?;

        let caps = surface.get_capabilities(&adapter);
        // The shader outputs linear light and lets the target encode it.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: Default::default(),
        };
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("crt"),
            source: wgpu::ShaderSource::Wgsl(CRT_WGSL.into()),
        });

        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lottes"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lottes"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(FRAGMENT),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(FRAGMENT),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frame"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let texture = create_frame_texture(&device, 1, 1);
        let crop = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("crop"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = create_bind_group(&device, &bind_layout, &texture, &sampler, &crop);

        let egui_state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(device.limits().max_texture_dimension_2d as usize),
        );
        let egui_renderer = egui_wgpu::Renderer::new(&device, format, Default::default());
        let stars = Stars::new(&device, format);

        Ok(Self {
            window,
            instance,
            surface: Some(surface),
            device,
            queue,
            config,
            pipeline,
            bind_layout,
            sampler,
            texture,
            bind_group,
            crop,
            zoomed: false,
            picture: false,
            plain_zoom: false,
            aspect: 0.0,
            has_frame: false,
            egui_state,
            egui_renderer,
            stars,
        })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
    }

    /// A new surface for the resumed activity. The device and the egui
    /// renderer stay, since the egui context won't send its textures again.
    fn resume(&mut self) -> Result<()> {
        self.surface = Some(self.instance.create_surface(self.window.clone())?);
        self.resize(surface_size(&self.window));
        Ok(())
    }

    fn upload(&mut self, width: u32, height: u32, pixels: &[u32]) {
        self.has_frame = true;
        if self.texture.width() != width || self.texture.height() != height {
            self.texture = create_frame_texture(&self.device, width, height);
            self.bind_group = create_bind_group(
                &self.device,
                &self.bind_layout,
                &self.texture,
                &self.sampler,
                &self.crop,
            );
        }
        self.queue.write_texture(
            self.texture.as_image_copy(),
            frame_bytes(&pixels[..(width * height) as usize]),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Run one egui frame over `ui`, and return what it wants drawn along with
    /// the entry the user picked.
    fn run_ui(&mut self, ui: &mut Ui) -> (UiFrame, Option<EmuFile>) {
        let scale = self.window.scale_factor() as f32;
        let height = (self.config.height as f32 / scale).min(UI_MAX_HEIGHT);
        retro_ui::set_scale(&ui.ctx, height, scale, UI_ZOOM);
        let mut input = self.egui_state.take_egui_input(&self.window);
        // Android's focus event comes before there is an egui state to take it.
        input.focused = self.window.has_focus();
        input.safe_area_insets = Some(egui::SafeAreaInsets(
            self.safe_area() / ui.ctx.pixels_per_point(),
        ));
        let ppp = ui.ctx.pixels_per_point();
        let bar = ui.key_bar_height() * ppp;
        let (frame_rect, _) = self.frame_rect(bar, 0.0);
        let portrait = self.config.height > self.config.width;
        ui.bar_top = (portrait && self.has_frame).then(|| (frame_rect.1 + frame_rect.3) / ppp);
        let ctx = ui.ctx.clone();
        let mut picked = None;
        let mut output = ctx.run_ui(input, |egui_ui| {
            // egui may run this twice.
            let pick = ui.draw(egui_ui.ctx());
            picked = pick.or(picked.take());
        });
        let next = NEXT_DIST / 25.4 * screen_dpi(scale) - PAN_SLOP as f32 * scale;
        ui.set_next_width((next / self.config.width as f32).min(1.0));
        let dx = (ui.emulator_pos() * self.config.width as f32).round();
        let (frame_rect, frame_crop) = self.frame_rect(bar, dx);
        // The soft keyboard covers the picker's buttons.
        if MOBILE {
            let ime = &mut output.platform_output.ime;
            if !ui.soft_keyboard {
                *ime = None;
            } else if ime.is_none() {
                // Asked for by a swipe, with no text field to focus.
                *ime = Some(egui::output::IMEOutput {
                    purpose: Default::default(),
                    rect: egui::Rect::NOTHING,
                    cursor_rect: egui::Rect::NOTHING,
                    should_interrupt_composition: false,
                });
            }
        }
        self.egui_state
            .handle_platform_output(&self.window, output.platform_output);
        let repaint = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.repaint_delay.is_zero());
        let frame = UiFrame {
            repaint: repaint || ui.scrolling(),
            stars: if ui.has_list() {
                1.0 - ui.scroll_pos()
            } else {
                0.0
            },
            show_frame: self.has_frame && frame_rect.0 < self.config.width as f32,
            frame_rect,
            frame_crop,
            jobs: ctx.tessellate(output.shapes, output.pixels_per_point),
            textures: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        };
        (frame, picked)
    }

    /// Where the frame goes, in pixels: in portrait, high enough that the key
    /// bar, `bar` pixels tall, fits under it above the soft keyboard. With
    /// the uv crop of what the window edges cut off when zoomed, or moved `dx`
    /// sideways.
    fn frame_rect(&self, bar: f32, dx: f32) -> ((f32, f32, f32, f32), [f32; 4]) {
        let win = (self.config.width as f32, self.config.height as f32);
        let portrait = win.1 > win.0;
        let (mut x, mut y, mut w, mut h) = fit_rect(win, self.aspect);
        let tex = (self.texture.width() as f32, self.texture.height() as f32);
        if self.zoomed && self.has_frame && self.picture {
            let scale = (win.0 / w).max(win.1 / h);
            (w, h) = (w * scale, h * scale);
            (x, y) = ((win.0 - w) * 0.5, (win.1 - h) * 0.5);
        } else if self.zoomed && self.has_frame && self.plain_zoom {
            let scale = if portrait {
                AMIGA_PORTRAIT_ZOOM
            } else {
                (win.0 / w).max(win.1 / h)
            };
            (w, h) = (w * scale, h * scale);
            (x, y) = ((win.0 - w) * 0.5, (win.1 - h) * 0.5);
        } else if self.zoomed && self.has_frame && tex.0 > C64_SCREEN.0 && tex.1 > C64_SCREEN.1 {
            let aspect = w / h;
            if portrait {
                let left = (tex.0 - C64_SCREEN.0) * 0.5 + ZOOM_INSET;
                let scale = win.0 / (C64_SCREEN.0 - 2.0 * ZOOM_INSET);
                (w, x) = (tex.0 * scale, -left * scale);
                h = w / aspect;
                y = (win.1 - h) * 0.5;
            } else {
                let top = if tex.1 == 272.0 {
                    PAL_TOP_BORDER
                } else {
                    (tex.1 - C64_SCREEN.1) * 0.5
                } + ZOOM_INSET;
                let scale = win.1 / (C64_SCREEN.1 - 2.0 * ZOOM_INSET);
                (h, y) = (tex.1 * scale, -top * scale);
                w = h * aspect;
                x = (win.0 - w) * 0.5;
            }
        }
        if portrait {
            let margin = KEYBOARD_MARGIN * self.window.scale_factor() as f32;
            let bottom = win.1 - self.safe_area().bottom - margin - bar;
            y = y.min((bottom - h).floor()).max(0.0);
        }
        clip_rect(win, (x, y, w, h), dx)
    }

    /// Physical pixels on each side covered by the camera cutout, rounded
    /// corners or (in portrait) the soft keyboard: `MiniActivity` pads the
    /// content view by them. On iOS: the notch and the home indicator.
    fn safe_area(&self) -> egui::epaint::MarginF32 {
        #[cfg(target_os = "android")]
        {
            use winit::platform::android::WindowExtAndroid;
            let r = self.window.content_rect();
            let px = |v: i32| v.max(0) as f32;
            return egui::epaint::MarginF32 {
                left: px(r.left),
                top: px(r.top),
                right: px(self.config.width as i32 - r.right),
                bottom: px(self.config.height as i32 - r.bottom),
            };
        }
        #[cfg(target_os = "ios")]
        if let (Ok(inner), Ok(outer)) = (self.window.inner_position(), self.window.outer_position())
        {
            let (inner_size, outer_size) = (self.window.inner_size(), self.window.outer_size());
            let left = (inner.x - outer.x) as f32;
            let top = (inner.y - outer.y) as f32;
            return egui::epaint::MarginF32 {
                left,
                top,
                right: outer_size.width as f32 - inner_size.width as f32 - left,
                bottom: outer_size.height as f32 - inner_size.height as f32 - top,
            };
        }
        #[allow(unreachable_code)]
        Default::default()
    }

    /// Whether the frame was presented.
    fn render(&mut self, mut ui: UiFrame) -> bool {
        // Before anything that can bail out: egui panics over a delta that is
        // dropped unapplied, and a skipped frame's textures are still current.
        for (id, deltas) in &ui.textures.set {
            for delta in deltas {
                self.egui_renderer
                    .update_texture(&self.device, &self.queue, *id, delta);
            }
        }
        let free = std::mem::take(&mut ui.textures.free);
        ui.textures.clear();
        let presented = self.draw(&ui);
        for id in &free {
            self.egui_renderer.free_texture(id);
        }
        presented
    }

    fn draw(&mut self, ui: &UiFrame) -> bool {
        use wgpu::CurrentSurfaceTexture as Acquired;
        let Some(surface) = &self.surface else {
            return false;
        };
        let frame = match surface.get_current_texture() {
            Acquired::Success(frame) | Acquired::Suboptimal(frame) => frame,
            Acquired::Timeout | Acquired::Occluded => return false,
            _ => {
                surface.configure(&self.device, &self.config);
                return false;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let crop: Vec<u8> = ui.frame_crop.iter().flat_map(|v| v.to_ne_bytes()).collect();
        self.queue.write_buffer(&self.crop, 0, &crop);
        if ui.stars > 0.0 {
            self.stars
                .update(&self.queue, self.config.width, self.config.height);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: ui.pixels_per_point,
        };
        let extra = self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &ui.jobs,
            &screen,
        );
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("screen"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            let weight = |w: f32| {
                let w = w as f64;
                wgpu::Color {
                    r: w,
                    g: w,
                    b: w,
                    a: w,
                }
            };
            if ui.stars > 0.0 {
                pass.set_blend_constant(weight(ui.stars));
                self.stars.draw(&mut pass);
            }
            if ui.show_frame {
                let (x, y, w, h) = ui.frame_rect;
                pass.set_viewport(x, y, w, h, 0.0, 1.0);
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
            // Sets its own viewport.
            self.egui_renderer.render(&mut pass, &ui.jobs, &screen);
        }
        self.queue
            .submit(extra.into_iter().chain([encoder.finish()]));
        self.queue.present(frame);
        true
    }
}

/// What one egui frame left to draw.
struct UiFrame {
    /// egui wants the next frame at once, e.g. a list still scrolling.
    repaint: bool,
    /// How bright the stars are.
    stars: f32,
    /// Whether the emulator frame is in view.
    show_frame: bool,
    /// Where the emulator frame goes, in pixels.
    frame_rect: (f32, f32, f32, f32),
    /// uv offset and scale of the part of the frame shown.
    frame_crop: [f32; 4],
    jobs: Vec<egui::ClippedPrimitive>,
    textures: egui::TexturesDelta,
    pixels_per_point: f32,
}

fn create_frame_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("frame"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // libretro pixels are gamma-encoded: sampling decodes them to linear.
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn create_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
    sampler: &wgpu::Sampler,
    crop: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let view = texture.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lottes"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: crop.as_entire_binding(),
            },
        ],
    })
}

// -------------------------------------------------------------------------
// Audio
// -------------------------------------------------------------------------

/// Sink fill, in samples, the drift control steers between. Under the lower
/// one the core runs ahead rather than let the ring run dry.
const AUDIO_BUF: (usize, usize) = (3000, 18000);

/// How long the picture is held back, to meet the sound from a speaker.
const VIDEO_DELAY: Duration = Duration::from_millis(240);
/// The frames of `VIDEO_DELAY` the core's thread may run ahead, its slack for
/// frames that take too long.
const QUEUE: usize = 4;

/// Frames per frame of delay added back once there is no input to show.
const DELAY_RAMP: usize = 5;

/// The output latency `VIDEO_DELAY` was tuned with: the phone's speaker.
const SPEAKER_LATENCY: Duration = Duration::from_millis(220);
const MAX_EXTRA_DELAY: Duration = Duration::from_secs(1);

/// The video delay in frames of `frame_time`, with the output this late.
fn delay_frames(frame_time: Duration, latency: Duration) -> usize {
    let extra = latency.saturating_sub(SPEAKER_LATENCY).min(MAX_EXTRA_DELAY);
    ((VIDEO_DELAY + extra).as_secs_f64() / frame_time.as_secs_f64()).round() as usize
}

/// How many frames are usually `queued` when one is taken: a slow core leaves
/// fewer than it may. Stays at `waiting` until the average is clear of it.
fn settle(waiting: usize, avg: &mut f64, queued: usize) -> usize {
    *avg = *avg * 0.98 + queued as f64 * 0.02;
    if (*avg - waiting as f64).abs() > 0.75 {
        avg.round() as usize
    } else {
        waiting
    }
}

// -------------------------------------------------------------------------
// Touch
// -------------------------------------------------------------------------

/// Whether `device` is a touchpad rather than the screen. winit reports its
/// touches in pad coordinates as if on the screen; the Titan's keyboard is one.
#[cfg(target_os = "android")]
fn is_touchpad(device: DeviceId) -> bool {
    use jni::JavaVM;
    use jni::objects::JValue;

    const TOUCHSCREEN: i32 = 0x1002;
    const TOUCHPAD: i32 = 0x0010_0008;
    // winit keeps the Android id private; its Debug is `DeviceId(DeviceId(6))`.
    let Ok(id) = format!("{device:?}")
        .trim_start_matches("DeviceId(")
        .trim_end_matches(')')
        .parse::<i32>()
    else {
        return false;
    };
    let Some(app) = crate::web::app() else {
        return false;
    };
    let result = (|| -> jni::errors::Result<i32> {
        // SAFETY: the pointer stays valid for as long as the activity.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread()?;
        let call = env.call_static_method(
            "android/view/InputDevice",
            "getDevice",
            "(I)Landroid/view/InputDevice;",
            &[JValue::Int(id)],
        );
        if call.is_err() {
            let _ = env.exception_clear();
        }
        let input = call?.l()?;
        if input.is_null() {
            return Ok(0);
        }
        env.call_method(&input, "getSources", "()I", &[])?.i()
    })();
    let sources = result.unwrap_or(0);
    let touchpad = sources & TOUCHPAD == TOUCHPAD && sources & TOUCHSCREEN != TOUCHSCREEN;
    tracing::info!("Touch device {id}: sources {sources:#x}, touchpad {touchpad}");
    touchpad
}

#[cfg(not(target_os = "android"))]
fn is_touchpad(_device: DeviceId) -> bool {
    false
}

/// Physical pixels per inch.
#[cfg(target_os = "android")]
fn screen_dpi(scale: f32) -> f32 {
    use jni::JavaVM;
    static DPI: std::sync::OnceLock<f32> = std::sync::OnceLock::new();

    let nominal = 160.0 * scale;
    let Some(app) = crate::web::app() else {
        return nominal;
    };
    *DPI.get_or_init(|| {
        let result = (|| -> jni::errors::Result<f32> {
            // SAFETY: the pointer stays valid for as long as the activity.
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
            let mut env = vm.attach_current_thread()?;
            let class = "android/content/res/Resources";
            let sig = "()Landroid/content/res/Resources;";
            let res = env.call_static_method(class, "getSystem", sig, &[])?.l()?;
            let sig = "()Landroid/util/DisplayMetrics;";
            let metrics = env.call_method(&res, "getDisplayMetrics", sig, &[])?.l()?;
            env.get_field(&metrics, "xdpi", "F")?.f()
        })();
        tracing::info!("Screen dpi: {result:?}, nominal {nominal}");
        result.ok().filter(|dpi| *dpi >= 1.0).unwrap_or(nominal)
    })
}

#[cfg(not(target_os = "android"))]
fn screen_dpi(scale: f32) -> f32 {
    160.0 * scale
}

/// What the finger that counts is doing.
#[derive(Clone, Copy)]
enum Gesture {
    None,
    /// Down and still: a swipe, a tap or a long press to be.
    Swipe {
        id: u64,
        start: (f64, f64),
        began: Instant,
    },
    /// Holding `key` down: a key bar key, or a swipe's cursor key.
    Key {
        id: u64,
        key: libretro::retro_key,
        button: Option<Button>,
    },
    /// On a key bar button that acts when lifted over it.
    Button {
        id: u64,
        button: Button,
        over: bool,
    },
    /// Moving the mouse on an Amiga; a tap opens or closes the key bar.
    Pointer {
        id: u64,
        start: (f64, f64),
        began: Instant,
    },
    /// On the open picker.
    Nav {
        id: u64,
        start: (f64, f64),
    },
    /// Going up or down the emulator, see [`App::vertical_swipe`].
    Vertical {
        id: u64,
        start: (f64, f64),
    },
    /// Scrolling between folders, or the picker and the emulator.
    Pan {
        id: u64,
        last_x: f64,
        /// Where egui is told the finger stays, so its list does not scroll.
        y: f64,
    },
}

impl Gesture {
    fn id(self) -> Option<u64> {
        match self {
            Gesture::None => None,
            Gesture::Swipe { id, .. }
            | Gesture::Key { id, .. }
            | Gesture::Button { id, .. }
            | Gesture::Pointer { id, .. }
            | Gesture::Nav { id, .. }
            | Gesture::Vertical { id, .. }
            | Gesture::Pan { id, .. } => Some(id),
        }
    }

    /// The key bar button shown held.
    fn held(self) -> Option<Button> {
        match self {
            Gesture::Key { button, .. } => button,
            Gesture::Button { button, over, .. } => over.then_some(button),
            _ => None,
        }
    }

    fn warp(self) -> bool {
        matches!(
            self,
            Gesture::Button {
                button: Button::Warp,
                ..
            }
        )
    }
}

/// The cursor key a movement of `(dx, dy)` means, once it is long enough.
fn swipe_key(dx: f64, dy: f64) -> Option<libretro::retro_key> {
    use libretro::*;
    if dx.hypot(dy) < SWIPE_DIST {
        return None;
    }
    Some(if dx.abs() > dy.abs() {
        if dx > 0.0 { RETROK_RIGHT } else { RETROK_LEFT }
    } else if dy > 0.0 {
        RETROK_DOWN
    } else {
        RETROK_UP
    })
}

// -------------------------------------------------------------------------
// App
// -------------------------------------------------------------------------

#[derive(Default)]
struct Stat {
    sum: Duration,
    max: Duration,
    n: u32,
}

impl Stat {
    fn add(&mut self, d: Duration) {
        self.sum += d;
        self.max = self.max.max(d);
        self.n += 1;
    }
}

impl std::fmt::Display for Stat {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let avg = ms(self.sum) / self.n.max(1) as f64;
        write!(f, "{avg:.1}/{:.1}ms", ms(self.max))
    }
}

/// Timings logged every few seconds when `MINIMARC_PERF` is set.
#[derive(Default)]
struct Perf {
    latency: Duration,
    since: Option<Instant>,
    last_tick: Option<Instant>,
    ticks: u32,
    gap_max: Duration,
    /// `frames_stepped` at `since`.
    stepped: u64,
    ui: Stat,
    render: Stat,
    audio_min: Option<usize>,
}

impl Perf {
    fn tick(&mut self, stepped: u64, cpu: f32) {
        let now = Instant::now();
        if let Some(last) = self.last_tick {
            self.gap_max = self.gap_max.max(now - last);
        }
        self.last_tick = Some(now);
        self.ticks += 1;
        let since = *self.since.get_or_insert(now);
        let secs = (now - since).as_secs_f64();
        if secs >= 5.0 {
            let per_sec = |n: u32| n as f64 / secs;
            info!(
                "perf: ticks {:.1}/s, core {:.1}/s {:.0}%, draws {:.1}/s ui {} render {}, \
                 max gap {:.1}ms, audio min {:?}, latency {:?}",
                per_sec(self.ticks),
                stepped.saturating_sub(self.stepped) as f64 / secs,
                cpu * 100.0,
                per_sec(self.render.n),
                self.ui,
                self.render,
                self.gap_max.as_secs_f64() * 1000.0,
                self.audio_min,
                self.latency
            );
            *self = Perf {
                since: Some(now),
                stepped,
                last_tick: Some(now),
                ..Default::default()
            };
        }
    }
}

pub struct App {
    core: Option<RetroCoreThreaded>,
    /// What is shown in place of a core.
    picture: Option<Picture>,
    platform: Platform,
    /// The release `core` is running, kept for the temp dir it may sit in.
    work: Option<WorkFile>,
    core_frames: u64,
    ui: Ui,
    loader: Loader,
    gfx: Option<Gfx>,
    audio: AudioSink,
    /// Smoothed fill of `audio`, see `smooth_fill`.
    audio_fill: f64,
    /// Frames waiting out `VIDEO_DELAY`, oldest first.
    frames: VecDeque<VideoFrame>,
    /// How many frames the core's thread may run ahead, see `QUEUE`.
    queue: usize,
    /// What `settle` found of the queue.
    waiting: usize,
    queue_avg: f64,
    alt: bool,
    shift: bool,
    ctrl: bool,
    /// Android's meta state, which winit does not pass on.
    meta: i32,
    /// What each held physical key sent, so its release cancels that key even
    /// if the modifiers changed in between, and the shift it forced on the C64.
    pressed: HashMap<KeyCode, (libretro::retro_key, Option<bool>)>,
    /// Key changes not yet given to the core, see `flush_keys`.
    key_queue: VecDeque<(libretro::retro_key, bool, u16)>,
    /// The core frame each key the core has down went down on.
    keys_down: HashMap<libretro::retro_key, u64>,
    last_key_frame: Option<u64>,
    /// Every finger currently down and where, so a second one can veto the
    /// swipe.
    touches: Vec<(u64, (f64, f64))>,
    /// Fingers that came down on the picker, which are egui's until lifted.
    ui_touches: Vec<u64>,
    cursor: (f64, f64),
    /// The mouse button went down on the emulator.
    mouse_touch: bool,
    /// The release being loaded was picked, so scroll to it once it shows.
    picked: bool,
    /// Letting go of the quit strip asked for it.
    quit: bool,
    /// Scroll to the emulator at its first frame.
    reveal: bool,
    /// Whether each touch device seen is a touchpad, see [`is_touchpad`].
    touchpads: HashMap<DeviceId, bool>,
    /// How far apart two fingers started, while they may still pinch.
    pinch: Option<f64>,
    gesture: Gesture,
    /// The finger holding a mouse button on the key bar, apart from `gesture`
    /// so another finger can move the mouse meanwhile.
    mouse: Option<(u64, Button)>,
    /// The core frame a tap's left click ends on.
    click: Option<u64>,
    /// Mouse movement not yet a whole mouse unit.
    mouse_rest: (f64, f64),
    /// Frames since the picture was last undelayed, see `DELAY_RAMP`.
    idle_frames: usize,
    frame_time: Duration,
    next_frame: Instant,
    disk: u32,
    /// A headset tap waiting to see if a second one follows.
    tap_at: Option<Instant>,
    perf: Option<Perf>,
}

impl App {
    /// An app browsing the databases at `dbs`; only the first must exist.
    pub fn new(dbs: Vec<PathBuf>) -> Self {
        let ui = Ui::new();
        let loader = Loader::new();
        loader.load_db(dbs);
        Self {
            core: None,
            picture: None,
            platform: Platform::C64,
            work: None,
            core_frames: 0,
            ui,
            loader,
            gfx: None,
            audio: AudioSink::default(),
            audio_fill: 0.0,
            frames: VecDeque::new(),
            queue: 0,
            waiting: QUEUE,
            queue_avg: QUEUE as f64,
            alt: false,
            shift: false,
            ctrl: false,
            pressed: HashMap::new(),
            key_queue: VecDeque::new(),
            keys_down: HashMap::new(),
            last_key_frame: None,
            touches: Vec::new(),
            ui_touches: Vec::new(),
            cursor: (0.0, 0.0),
            mouse_touch: false,
            picked: false,
            quit: false,
            reveal: false,
            meta: 0,
            touchpads: HashMap::new(),
            mouse: None,
            click: None,
            pinch: None,
            gesture: Gesture::None,
            mouse_rest: (0.0, 0.0),
            idle_frames: usize::MAX,
            frame_time: Duration::from_secs_f64(1.0 / 50.0),
            next_frame: Instant::now(),
            disk: 0,
            tap_at: None,
            perf: std::env::var_os("MINIMARC_PERF").map(|_| Perf::default()),
        }
    }

    fn press(&mut self, key: libretro::retro_key, down: bool, mods: u16) {
        // atari800 only looks at the right hand ones.
        let key = match key {
            libretro::RETROK_LSHIFT if self.platform == Platform::AtariXl => {
                libretro::RETROK_RSHIFT
            }
            libretro::RETROK_LCTRL if self.platform == Platform::AtariXl => libretro::RETROK_RCTRL,
            key => key,
        };
        self.key_queue.push_back((key, down, mods));
        self.flush_keys();
    }

    /// Act on what the loader threads have finished.
    fn poll_loader(&mut self) {
        match crate::roms::take_picked() {
            Some((Pick::Roms(kind), _)) => {
                let name = kind.name();
                match kind.import() {
                    Ok(0) => self
                        .ui
                        .message(format!("No new {name} found in the picked files")),
                    Ok(_) => self.ui.message(format!("{name} successfully imported")),
                    Err(e) => self.ui.error(&format!("Could not import {name}: {e:#}")),
                }
            }
            Some((Pick::Local, 0)) => self.ui.message("Could not copy the picked files"),
            Some((Pick::Local, _)) => {
                self.ui.reload_local();
                self.ui.message("Successfully imported to Local");
            }
            None => {}
        }
        while let Some(loaded) = self.loader.poll() {
            let (demo, result) = match loaded {
                Loaded::Db(dbs) => (false, dbs.and_then(|dbs| self.ui.set_db(dbs))),
                Loaded::Demo(_, demo) => (true, demo.and_then(|demo| self.start(demo))),
            };
            if let Err(e) = result {
                tracing::error!("{e:#}");
                if !demo {
                    self.ui.error(&format!("{e:#}"));
                    self.ui.open();
                    continue;
                }
                self.unload();
                self.ui.load_error(&format!("{e:#}"));
                if std::mem::take(&mut self.picked) {
                    self.ui.close();
                }
                match e.downcast_ref::<MissingRoms>() {
                    Some(missing) if cfg!(target_os = "android") => {
                        self.ui.message_import(rom_message(missing), missing.kind)
                    }
                    Some(missing) => self.ui.message(rom_message(missing)),
                    None => {}
                }
            }
        }
    }

    /// Drop the running core and the key and touch state that went with it.
    fn unload(&mut self) {
        self.cancel_touch();
        self.pressed.clear();
        self.key_queue.clear();
        self.keys_down.clear();
        self.last_key_frame = None;
        self.reveal = false;
        self.click = None;
        self.core = None;
        self.picture = None;
        self.work = None;
        self.ui.clear_load_error();
        self.ui.paused = false;
        self.ui.touch_input = false;
        self.ui.amiga = false;
        self.ui.dos = false;
        self.ui.spectrum = false;
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.has_frame = false;
        }
    }

    /// Replace the running core with one booting `demo`.
    fn start(&mut self, demo: Demo) -> Result<()> {
        let Demo {
            platform,
            work,
            events,
            info,
            picture,
        } = demo;
        // One core at a time: Android loads it in place, so the old instance
        // has to be gone before the new one starts.
        self.unload();
        if let Some(picture) = picture {
            if let Some(gfx) = self.gfx.as_mut() {
                gfx.zoomed &= gfx.picture;
            }
            self.platform = platform;
            self.picture = Some(picture);
            self.ui.paused = true;
            self.frame_time = Duration::from_secs_f64(1.0 / ilbm::CYCLE_FPS);
            self.work = Some(work);
            self.reveal = std::mem::take(&mut self.picked);
            self.ui.info(&info);
            return Ok(());
        }
        let mut core = load_core(platform, &work)?;
        if let Platform::Tracker(_) = platform {
            // Park the tracker's pointer in the corner, out of the way.
            Backend::add_mouse_motion(&mut core, 10000.0, 10000.0);
        }
        self.platform = platform;
        self.ui.amiga = matches!(platform, Platform::Amiga | Platform::AtariSt);
        self.ui.dos = platform == Platform::Dos;
        self.ui.spectrum = platform == Platform::Spectrum;
        self.ui.atari_xl = platform == Platform::AtariXl;
        if let Some(gfx) = self.gfx.as_mut() {
            let plain_zoom = matches!(
                platform,
                Platform::Amiga
                    | Platform::Dos
                    | Platform::AtariSt
                    | Platform::AtariXl
                    | Platform::Spectrum
            );
            gfx.zoomed &= gfx.plain_zoom == plain_zoom && !gfx.picture;
            gfx.plain_zoom = plain_zoom;
            gfx.picture = false;
        }
        let fps = if core.fps() > 1.0 { core.fps() } else { 50.0 };
        self.frame_time = Duration::from_secs_f64(1.0 / fps);
        core.send_events(&events);
        self.audio.set_low_water(AUDIO_BUF.0);
        core.set_audio_out(self.audio.out());
        self.core_frames = 0;
        self.audio_fill = 0.0;
        self.frames.clear();
        self.queue = 0;
        self.waiting = QUEUE;
        self.queue_avg = QUEUE as f64;
        self.disk = 0;
        self.core = Some(core);
        self.work = Some(work);
        self.reveal = std::mem::take(&mut self.picked);
        self.ui.info(&info);
        Ok(())
    }

    fn mods(&self) -> u16 {
        use libretro::*;
        let mut out = RETROKMOD_NONE;
        // Alt only selects a key here, and a shift held with it picks a
        // function key, so neither reaches the core as a modifier.
        if self.shift && !self.alt {
            out |= RETROKMOD_SHIFT;
        }
        if self.ctrl {
            out |= RETROKMOD_CTRL;
        }
        out as u16
    }

    fn mods_with(&self, shift: Option<bool>) -> u16 {
        let bit = libretro::RETROKMOD_SHIFT as u16;
        match shift {
            Some(true) => self.mods() | bit,
            Some(false) => self.mods() & !bit,
            None => self.mods(),
        }
    }

    /// The key to send for `code`, typing `text`, and the shift it needs.
    fn key_for(
        &self,
        code: KeyCode,
        text: Option<char>,
    ) -> Option<(libretro::retro_key, Option<bool>)> {
        if self.alt {
            return alt_key(code, self.shift)
                .map(|key| (key, None))
                .or_else(|| alt_symbol(code).map(|(key, shifted)| (key, shifted.then_some(true))));
        }
        // A C64 has one Ctrl and no right shift.
        if code == KeyCode::ShiftRight {
            return Some((libretro::RETROK_LCTRL, None));
        }
        let char_key = match self.platform {
            Platform::Dos | Platform::AtariSt | Platform::AtariXl => release_io::dos::char_key,
            Platform::Spectrum => release_io::spectrum::char_key,
            _ => release_io::c64::char_key,
        };
        if !self.ctrl
            && let Some((key, shifted)) = text.and_then(char_key)
        {
            return Some((key, Some(shifted)));
        }
        retro_key(code).map(|key| (key, None))
    }

    /// Modifiers are tracked here rather than taken from `ModifiersChanged`,
    /// which never arrives.
    fn key(&mut self, code: KeyCode, text: Option<char>, down: bool) {
        // The touchpad is over the keyboard, so typing drags fingers across it
        // and the lift of such a finger may never arrive. Drop the gesture and
        // everything it was waiting for rather than leave a cursor key down.
        self.cancel_touch();
        match code {
            KeyCode::AltLeft | KeyCode::AltRight => {
                self.alt = down;
                // Alt is a prefix, not a key, so a shift held across it has to
                // be lifted and put back.
                if down {
                    self.send(KeyCode::ShiftLeft, None, false);
                } else if self.shift {
                    self.send(KeyCode::ShiftLeft, None, true);
                }
                return;
            }
            KeyCode::ShiftLeft => self.shift = down,
            KeyCode::ShiftRight => self.ctrl = down,
            KeyCode::Backspace if down && self.alt && self.shift => {
                if let Some(core) = self.core.as_mut() {
                    core.reset();
                }
                return;
            }
            _ => {}
        }
        self.send(code, text, down);
    }

    fn send(&mut self, code: KeyCode, text: Option<char>, down: bool) {
        let held = self.shift && !self.alt;
        if !down {
            if let Some((key, shift)) = self.pressed.remove(&code) {
                self.press(key, false, self.mods_with(shift));
                if shift.is_some_and(|want| want != held) {
                    self.press(libretro::RETROK_LSHIFT, held, self.mods());
                }
            }
        } else if !self.pressed.contains_key(&code)
            && let Some((key, shift)) = self.key_for(code, text)
        {
            let shift = shift.filter(|&want| want != held);
            self.pressed.insert(code, (key, shift));
            let mods = self.mods_with(shift);
            if let Some(want) = shift {
                self.press(libretro::RETROK_LSHIFT, want, mods);
            }
            self.press(key, true, mods);
        }
    }

    /// Hand queued key changes to the core, a frame apart: VICE only sees a
    /// shift that was down before the key, and the soft keyboard sends shift,
    /// key and both releases at once. A release also waits until its key has
    /// been down for `MIN_KEY_FRAMES`, or the C64 never scans it.
    fn flush_keys(&mut self) {
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let now = self.core_frames;
        while let Some(&(key, down, mods)) = self.key_queue.front() {
            // The core may be in the middle of the frame counted.
            if self.last_key_frame.is_some_and(|at| now < at + 2) {
                break;
            }
            if down {
                self.keys_down.insert(key, now);
            } else if let Some(&at) = self.keys_down.get(&key) {
                if at + MIN_KEY_FRAMES > now {
                    break;
                }
                self.keys_down.remove(&key);
            }
            self.key_queue.pop_front();
            core.press_key(key, down, mods);
            self.last_key_frame = Some(now);
        }
    }

    /// With `touch_input` a swipe is a cursor key, otherwise a sideways one
    /// scrolls to the picker. A tap or a long press opens or closes the key
    /// bar; keys are held for as long as the finger is on them. A second
    /// finger cancels a swipe and blocks another until the screen is clear:
    /// the touchpad sits on the keyboard, so typing drags fingers across it.
    fn touch(&mut self, t: Touch) {
        let pos = (t.location.x, t.location.y);
        let mine = self.gesture.id() == Some(t.id);
        match self.touches.iter_mut().find(|(id, _)| *id == t.id) {
            Some(touch) => {
                let (dx, dy) = (pos.0 - touch.1.0, pos.1 - touch.1.1);
                touch.1 = pos;
                if mine
                    && self.fingers() == 1
                    && let Gesture::Pointer { .. } = self.gesture
                {
                    self.move_mouse(dx, dy);
                }
            }
            None if t.phase == TouchPhase::Started => {
                self.touches.push((t.id, pos));
            }
            None => {}
        }
        if let Some(start) = self.pinch {
            let gap = self.finger_gap();
            if gap > start * PINCH || gap * PINCH < start {
                self.pinch = None;
                if let Some(gfx) = self.gfx.as_mut() {
                    gfx.zoomed = if gfx.picture {
                        !gfx.zoomed
                    } else {
                        gap > start
                    };
                }
            }
        }
        match t.phase {
            TouchPhase::Started if matches!(self.gesture, Gesture::Pan { .. }) => {}
            TouchPhase::Started => {
                let id = t.id;
                if let Some(button) = self.ui.key_at(pos.0, pos.1)
                    && matches!(button, Button::MouseLeft | Button::MouseRight)
                {
                    self.mouse = Some((id, button));
                    self.update_mouse_buttons();
                } else if let Some(button) = self.ui.key_at(pos.0, pos.1) {
                    let gesture = match button.key() {
                        Some(key) => {
                            self.press(key, true, self.mods());
                            Gesture::Key {
                                id,
                                key,
                                button: Some(button),
                            }
                        }
                        None => Gesture::Button {
                            id,
                            button,
                            over: true,
                        },
                    };
                    self.set_gesture(gesture);
                } else if self.ui.amiga && self.ui.touch_input {
                    match self.gesture {
                        Gesture::None if self.fingers() == 1 => {
                            self.gesture = Gesture::Pointer {
                                id,
                                start: pos,
                                began: Instant::now(),
                            };
                        }
                        _ => {
                            // A pinch ends the pointer drag until all fingers lift.
                            if let Gesture::Pointer { .. } = self.gesture {
                                self.gesture = Gesture::None;
                            }
                            self.pinch = (self.fingers() == 2).then(|| self.finger_gap());
                        }
                    }
                } else if self.fingers() == 1 {
                    let began = Instant::now();
                    self.set_gesture(Gesture::Swipe {
                        id,
                        start: pos,
                        began,
                    });
                } else {
                    if let Gesture::Swipe { .. } | Gesture::Vertical { .. } = self.gesture {
                        self.gesture = Gesture::None;
                    }
                    self.pinch = (self.fingers() == 2).then(|| self.finger_gap());
                }
            }
            TouchPhase::Moved if mine => match self.gesture {
                Gesture::Button { id, button, .. } => {
                    let over = self.ui.key_at(pos.0, pos.1) == Some(button);
                    self.gesture = Gesture::Button { id, button, over };
                }
                Gesture::Pan { id, last_x, y } => self.pan(id, pos.0, last_x, y),
                Gesture::Swipe { id, start, .. } if !self.ui.touch_input => {
                    self.try_pan(id, start, pos);
                    if matches!(self.gesture, Gesture::None)
                        && (pos.1 - start.1).abs() >= (pos.0 - start.0).abs()
                    {
                        self.gesture = Gesture::Vertical { id, start };
                    }
                }
                Gesture::Swipe { id, start, began } if began.elapsed() <= SWIPE_TIME => {
                    if let Some(key) = swipe_key(pos.0 - start.0, pos.1 - start.1) {
                        self.press(key, true, self.mods());
                        self.gesture = Gesture::Key {
                            id,
                            key,
                            button: None,
                        };
                    }
                }
                _ => {}
            },
            TouchPhase::Moved => {}
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.touches.retain(|&(id, _)| id != t.id);
                self.pinch = None;
                if self.mouse.is_some_and(|(id, _)| id == t.id) {
                    self.release_mouse();
                }
                if !mine {
                    return;
                }
                let gesture = self.gesture;
                let next = self.ui.next_armed();
                self.set_gesture(Gesture::None);
                if t.phase == TouchPhase::Cancelled {
                    return;
                }
                match gesture {
                    Gesture::Button {
                        button, over: true, ..
                    } => {
                        self.bar_button(button);
                        if button.closes_bar() && !self.ui.touch_input {
                            self.ui.keys_open = false;
                        }
                    }
                    Gesture::Pan { .. } if next => self.skip(1),
                    Gesture::Swipe { .. } => self.tap(),
                    Gesture::Vertical { start, .. } => self.vertical_swipe(start, pos),
                    Gesture::Pointer { start, began, .. }
                        if began.elapsed() <= SWIPE_TIME
                            && (pos.0 - start.0).hypot(pos.1 - start.1) < SWIPE_DIST =>
                    {
                        self.tap()
                    }
                    _ => {}
                }
            }
        }
    }

    /// Distance between the first two fingers down.
    fn finger_gap(&self) -> f64 {
        let mouse = self.mouse.map(|(id, _)| id);
        let mut it = self.touches.iter().filter(|(id, _)| Some(*id) != mouse);
        match (it.next(), it.next()) {
            (Some((_, a)), Some((_, b))) => (a.0 - b.0).hypot(a.1 - b.1),
            _ => 0.0,
        }
    }

    /// Replace the gesture, letting go of the key the old one held.
    fn set_gesture(&mut self, gesture: Gesture) {
        match std::mem::replace(&mut self.gesture, gesture) {
            Gesture::Key { key, .. } => self.press(key, false, self.mods()),
            Gesture::Pan { .. } => {
                self.ui.pan_end();
                self.redraw();
            }
            _ => {}
        }
    }

    fn release_mouse(&mut self) {
        if self.mouse.take().is_some() {
            self.update_mouse_buttons();
        }
    }

    /// Fingers down, not counting one holding a mouse button.
    fn fingers(&self) -> usize {
        let mouse = self.mouse.map(|(id, _)| id);
        self.touches
            .iter()
            .filter(|(id, _)| Some(*id) != mouse)
            .count()
    }

    fn update_mouse_buttons(&mut self) {
        let held = self.mouse.map(|(_, b)| b);
        let left = self.click.is_some() || held == Some(Button::MouseLeft);
        let right = held == Some(Button::MouseRight);
        if let Some(core) = self.core.as_mut() {
            Backend::set_mouse_buttons(core, left, right, false);
        }
    }

    fn move_mouse(&mut self, dx: f64, dy: f64) {
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let x = self.mouse_rest.0 + dx * MOUSE_SPEED;
        let y = self.mouse_rest.1 + dy * MOUSE_SPEED;
        self.mouse_rest = (x.fract(), y.fract());
        Backend::add_mouse_motion(core, x.trunc() as f32, y.trunc() as f32);
    }

    fn bar_locked(&self) -> bool {
        self.ui.touch_input && self.ui.keys_open
    }

    /// With the key bar locked open, a tap clicks or presses a key instead.
    fn tap(&mut self) {
        if !self.bar_locked() {
            self.toggle_keys();
        } else if self.ui.amiga {
            self.click = Some(self.core_frames + MIN_KEY_FRAMES);
            self.update_mouse_buttons();
        } else {
            let key = match self.platform {
                Platform::C64 | Platform::Spectrum => libretro::RETROK_SPACE,
                _ => libretro::RETROK_RETURN,
            };
            self.press(key, true, self.mods());
            self.press(key, false, self.mods());
        }
    }

    /// Let go of the button a tap pressed.
    fn end_click(&mut self) {
        if self.click.is_some_and(|until| self.core_frames >= until) {
            self.click = None;
            self.update_mouse_buttons();
        }
    }

    fn toggle_keys(&mut self) {
        self.ui.keys_open = !self.ui.keys_open;
        self.ui.soft_keyboard = false;
    }

    /// A swipe up shows the soft keyboard, one down hides it.
    fn vertical_swipe(&mut self, start: (f64, f64), pos: (f64, f64)) {
        let dy = pos.1 - start.1;
        if dy.abs() < SWIPE_DIST || dy.abs() < (pos.0 - start.0).abs() {
            return;
        }
        self.ui.soft_keyboard = dy < 0.0;
        // Asked for again, as the system may have hidden it meanwhile.
        if MOBILE
            && self.ui.soft_keyboard
            && let Some(gfx) = self.gfx.as_ref()
        {
            gfx.window.set_ime_allowed(true);
        }
        self.redraw();
    }

    fn toggle_pause(&mut self) {
        self.ui.paused = !self.ui.paused;
    }

    /// A finger held still past `SWIPE_TIME` is a long press.
    fn check_long_press(&mut self) {
        if let Gesture::Swipe { began, .. } = self.gesture
            && began.elapsed() >= SWIPE_TIME
        {
            self.gesture = Gesture::None;
            if !self.bar_locked() {
                self.toggle_keys();
            }
        }
    }

    fn bar_button(&mut self, button: Button) {
        match button {
            Button::InputLock => self.ui.touch_input = !self.ui.touch_input,
            Button::Disk => {
                if let Some(core) = self.core.as_mut() {
                    let disks = core.get_number_of_disks();
                    if disks > 1 {
                        self.disk = (self.disk + 1) % disks;
                        core.set_disk(self.disk);
                    }
                    if disks > 0 {
                        let text = format!("\u{f09ef} #{}", self.disk + 1);
                        self.ui.status_for(&text, Duration::from_millis(1500));
                    }
                }
            }
            Button::Reset => {
                if let Some(core) = self.core.as_mut() {
                    core.reset();
                }
            }
            Button::Pause => self.toggle_pause(),
            Button::Stop => self.stop(),
            Button::Next => self.skip(1),
            Button::Prev => self.skip(-1),
            Button::Back => self.ui.open(),
            Button::Csdb => self.open_web(),
            Button::Favorite => self.ui.toggle_favorite(),
            _ => {}
        }
    }

    /// Show the running release's page, from its db's `release_url` template.
    fn open_web(&self) {
        let Some(work) = self.work.as_ref() else {
            return;
        };
        let template = work.get_meta_or("release_url", "");
        if template.is_empty() {
            return;
        }
        let url = template.replace("{id}", &work.get_meta_or("id", ""));
        crate::web::open(&url, &work.get_meta_or("release_css", ""));
    }

    /// Unload the running release and go back to the picker.
    fn stop(&mut self) {
        self.unload();
        self.ui.playing = None;
        self.ui.info("");
        self.ui.open();
    }

    fn media(&mut self, m: Media) {
        match m {
            Media::Tap if self.tap_at.take().is_some() => self.skip(1),
            Media::Tap => self.tap_at = Some(Instant::now()),
            Media::Toggle => self.toggle_pause(),
            Media::Next => self.skip(1),
            Media::Prev => self.skip(-1),
        }
    }

    /// Load the release `d` steps along the list the running one was picked from.
    fn skip(&mut self, d: isize) {
        if let Some(file) = self.ui.step(d) {
            self.load(file);
        }
    }

    fn load(&mut self, file: EmuFile) {
        self.ui.playing = Some(file.clone());
        self.ui.clear_load_error();
        self.loader.load_demo(file);
    }

    /// Whether there is anything on the emulator's page.
    fn has_page(&self) -> bool {
        self.core.is_some() || self.picture.is_some() || self.ui.load_failed
    }

    /// A sideways drag over the picker scrolls to a folder or the emulator.
    fn nav_touch(&mut self, t: &Touch) {
        let pos = (t.location.x, t.location.y);
        match t.phase {
            TouchPhase::Started => {
                if matches!(self.gesture, Gesture::Pan { .. }) {
                    return;
                }
                // Whatever the fingers did before the picker opened is over.
                self.cancel_touch();
                self.gesture = Gesture::Nav {
                    id: t.id,
                    start: pos,
                };
            }
            _ if self.gesture.id() != Some(t.id) => {}
            TouchPhase::Moved => match self.gesture {
                Gesture::Nav { id, start } => self.try_pan(id, start, pos),
                Gesture::Pan { id, last_x, y } => self.pan(id, pos.0, last_x, y),
                _ => {}
            },
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let panned = matches!(self.gesture, Gesture::Pan { .. });
                self.quit = panned && t.phase == TouchPhase::Ended && self.ui.quit_armed();
                self.set_gesture(Gesture::None);
            }
        }
    }

    fn can_pan(&self) -> bool {
        self.ui.has_list() && !self.ui.has_message() && !self.ui.has_menu()
    }

    /// Turn a finger that has moved far enough into a pan, or out of the way
    /// if it went up or down.
    fn try_pan(&mut self, id: u64, start: (f64, f64), pos: (f64, f64)) {
        let scale = self.gfx.as_ref().map_or(1.0, |g| g.window.scale_factor());
        let (dx, dy) = (pos.0 - start.0, pos.1 - start.1);
        if dx.hypot(dy) < PAN_SLOP * scale {
            return;
        }
        let running = self.has_page();
        if dx.abs() <= dy.abs() || !self.can_pan() || !self.ui.pan_start(dx, running) {
            self.set_gesture(Gesture::None);
            return;
        }
        self.gesture = Gesture::Pan {
            id,
            last_x: pos.0,
            y: pos.1,
        };
        self.redraw();
    }

    fn pan(&mut self, id: u64, x: f64, last_x: f64, y: f64) {
        let width = self.gfx.as_ref().map_or(WINDOW_SIZE.0, |g| g.config.width);
        self.ui.pan(x - last_x, width as f64);
        self.gesture = Gesture::Pan { id, last_x: x, y };
        self.redraw();
    }

    /// The left mouse button is a finger on the emulator. Whether `event` was
    /// that finger's.
    fn mouse_event(&mut self, event: &WindowEvent) -> bool {
        let (device_id, phase) = match event {
            WindowEvent::CursorMoved {
                device_id,
                position,
            } => {
                self.cursor = (position.x, position.y);
                (*device_id, TouchPhase::Moved)
            }
            WindowEvent::MouseInput {
                device_id,
                state,
                button: MouseButton::Left,
            } => match state {
                ElementState::Pressed => {
                    self.mouse_touch = !self.ui.takes_input();
                    (*device_id, TouchPhase::Started)
                }
                ElementState::Released => (*device_id, TouchPhase::Ended),
            },
            _ => return false,
        };
        if !self.mouse_touch {
            return false;
        }
        self.mouse_touch = phase != TouchPhase::Ended;
        self.touch(Touch {
            device_id,
            phase,
            location: self.cursor.into(),
            force: None,
            id: MOUSE_FINGER,
        });
        // A move still goes on to egui, which has to know where the mouse is.
        phase != TouchPhase::Moved
    }

    fn redraw(&self) {
        if let Some(gfx) = self.gfx.as_ref() {
            gfx.window.request_redraw();
        }
    }

    /// Scroll to a picked release once it has something to show.
    fn reveal(&mut self) {
        if self.reveal && self.gfx.as_ref().is_some_and(|g| g.has_frame) {
            self.reveal = false;
            self.ui.close_menu();
            self.cancel_touch();
            self.ui.close();
        }
    }

    fn cancel_touch(&mut self) {
        self.touches.clear();
        self.pinch = None;
        self.set_gesture(Gesture::None);
        self.release_mouse();
    }

    /// Step the core one frame and hand the result to the GPU. Without a
    /// surface (on Android, in the background) the core only plays its sound.
    fn step(&mut self) {
        if let Some(perf) = self.perf.as_mut() {
            let core = self.core.as_ref();
            perf.tick(
                core.map_or(0, |c| c.frames_stepped()),
                core.map_or(0.0, |c| c.cpu_load()),
            );
        }
        let Some(gfx) = self.gfx.as_ref() else {
            return;
        };
        let visible = gfx.surface.is_some();
        if visible {
            gfx.window.request_redraw();
            self.check_long_press();
        }
        // On Android every change of output can close the stream.
        if cfg!(target_os = "android") && self.audio.failed() {
            self.audio.deactivate();
            self.audio.activate();
        }
        self.poll_loader();
        for m in media::take() {
            self.media(m);
        }
        match crate::web::take() {
            Some(crate::web::Request::Open(path)) => self.ui.goto(path),
            Some(crate::web::Request::Run(file)) => {
                self.picked = true;
                self.load(file);
            }
            None => {}
        }
        if self.tap_at.is_some_and(|t| t.elapsed() >= DOUBLE_TAP) {
            self.tap_at = None;
            self.toggle_pause();
        }
        if let (Some(p), Some(gfx)) = (self.picture.as_mut(), self.gfx.as_mut())
            && visible
            && ((!self.ui.paused && p.advance()) || !gfx.has_frame)
        {
            gfx.picture = true;
            gfx.aspect = p.width as f32 / p.height as f32;
            gfx.upload(p.width, p.height, &p.pixels);
        }
        self.reveal();
        if let Some(core) = self.core.as_ref() {
            core.keep_alive(self.ui.paused);
            core.set_warp(self.gesture.warp());
        }
        if self.core.is_none() || self.ui.paused {
            return;
        }
        self.audio_fill = smooth_fill(self.audio_fill, self.audio.occupied_len());
        if let Some(perf) = self.perf.as_mut() {
            let n = self.audio.occupied_len();
            perf.latency = self.audio.latency();
            perf.audio_min = Some(perf.audio_min.map_or(n, |m| m.min(n)));
        }
        let adjust = rate_adjust(self.audio_fill, AUDIO_BUF.0, AUDIO_BUF.1);
        self.audio.set_adjust(adjust);

        self.idle_frames = if self.ui.touch_input || self.ui.soft_keyboard {
            0
        } else {
            self.idle_frames
                .saturating_add(1)
                .min(delay_frames(self.frame_time, self.audio.latency()) * DELAY_RAMP)
        };
        let delay = self.idle_frames / DELAY_RAMP;
        self.pull(delay);
        let (Some(core), Some(gfx)) = (self.core.as_ref(), self.gfx.as_mut()) else {
            return;
        };
        if !visible {
            self.frames.clear();
            return;
        }
        if let Some(frame) = self.frames.front() {
            gfx.aspect = core.aspect_ratio();
            gfx.upload(frame.width as u32, frame.height as u32, &frame.pixels);
        }
        self.reveal();
    }

    /// Take the next frame off the core's thread, leaving the one to show at
    /// the front of `frames`.
    fn pull(&mut self, delay: usize) {
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let queue = delay.clamp(1, QUEUE);
        // A queue that may grow does so by a frame left in it.
        let grows = queue > std::mem::replace(&mut self.queue, queue);
        core.set_latency(queue);
        let queued = core.queued_frames();
        let mut pulled = !grows && core.run();
        loop {
            if pulled {
                let frame = core.frame();
                if frame.width > 0 && frame.height > 0 {
                    self.frames.push_back(frame);
                }
            }
            if core.queued_frames() <= queue {
                break;
            }
            pulled = core.run();
            if !pulled {
                break;
            }
        }
        self.waiting = settle(self.waiting, &mut self.queue_avg, queued).min(queue);
        while self.frames.len() > delay.saturating_sub(self.waiting) + 1 {
            self.frames.pop_front();
        }
        // A DOS or ST program changes it with the video mode.
        if matches!(self.platform, Platform::Dos | Platform::AtariSt) && core.fps() > 1.0 {
            self.frame_time = Duration::from_secs_f64(1.0 / core.fps());
        }
        self.core_frames = core.frames_stepped();
        self.flush_keys();
        self.end_click();
    }

    /// Whether `event` was for the picker rather than the emulator.
    fn ui_event(&mut self, event: &WindowEvent) -> bool {
        if let WindowEvent::KeyboardInput {
            event:
                KeyEvent {
                    physical_key,
                    logical_key,
                    state,
                    repeat,
                    ..
                },
            ..
        } = event
        {
            let down = *state == ElementState::Pressed;
            if let PhysicalKey::Code(code) = physical_key {
                let bit = meta_bit(*code);
                self.meta = if down {
                    self.meta | bit
                } else {
                    self.meta & !bit
                };
            }
            if let Some(m) = media::from_key(logical_key) {
                if down && !repeat {
                    self.media(m);
                }
                return true;
            }
            // Android's Back has a logical key only.
            if *logical_key == Key::Named(NamedKey::BrowserBack)
                || *physical_key == PhysicalKey::Code(KeyCode::Escape)
            {
                if down && !repeat {
                    if self.ui.has_menu() {
                        self.ui.close_menu();
                        self.redraw();
                    } else if !self.ui.is_open() {
                        self.cancel_touch();
                        self.ui.open();
                    } else if self.has_page() {
                        self.cancel_touch();
                        self.ui.close();
                    }
                }
                return true;
            }
            if self.ui.is_open()
                && !self.ui.has_menu()
                && let PhysicalKey::Code(code @ (KeyCode::ArrowLeft | KeyCode::ArrowRight)) =
                    physical_key
            {
                if down && *code == KeyCode::ArrowLeft {
                    self.ui.back();
                } else if down {
                    self.ui.forward();
                }
                return true;
            }
        }
        if let WindowEvent::Touch(t) = event {
            if t.phase == TouchPhase::Started {
                self.ui_touches.retain(|id| *id != t.id);
                if !self.ui.takes_input() {
                    return false;
                }
                self.ui_touches.push(t.id);
            } else if !self.ui_touches.contains(&t.id) {
                return false;
            }
            let was = self.gesture;
            self.nav_touch(t);
            let mut t = *t;
            if let Gesture::Pan { id, y, .. } = match self.gesture {
                Gesture::Pan { .. } => self.gesture,
                _ => was,
            } && id == t.id
            {
                t.location.y = y;
            }
            if matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                self.ui_touches.retain(|id| *id != t.id);
            }
            if let Some(gfx) = self.gfx.as_mut() {
                let event = WindowEvent::Touch(t);
                let _ = gfx.egui_state.on_window_event(&gfx.window, &event);
            }
            return true;
        }
        // egui follows the mouse, and sees every release, whichever page it is on.
        let follow = matches!(
            event,
            WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseInput {
                    state: ElementState::Released,
                    ..
                }
        );
        if !self.ui.takes_input() && !follow {
            return false;
        }
        let input = matches!(
            event,
            WindowEvent::KeyboardInput { .. }
                | WindowEvent::CursorMoved { .. }
                | WindowEvent::CursorLeft { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::ModifiersChanged(_)
                | WindowEvent::Ime(_)
        );
        let mut event = event.clone();
        if let WindowEvent::KeyboardInput {
            device_id,
            event: key,
            ..
        } = &mut event
            && *device_id == DeviceId::dummy()
            && self.meta != 0
            && let Some(code) = letter_keycode(&key.logical_key)
            && let Some(c) = builtin_char(code, full_meta(self.meta))
        {
            key.logical_key = Key::Character(c.to_string().into());
            key.text = key.text.take().map(|_| c.to_string().into());
        }
        if let Some(gfx) = self.gfx.as_mut() {
            let _ = gfx.egui_state.on_window_event(&gfx.window, &event);
        }
        input
    }
}

fn quit(event_loop: &ActiveEventLoop) {
    #[cfg(target_os = "android")]
    crate::web::quit();
    // winit ignores an exit on iOS.
    if cfg!(target_os = "ios") {
        std::process::exit(0);
    }
    event_loop.exit();
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(gfx) = self.gfx.as_mut() {
            match gfx.resume() {
                Ok(()) if self.audio.failed() => {
                    self.audio.deactivate();
                    self.audio.activate();
                }
                Ok(()) => {}
                Err(e) => {
                    tracing::error!("Could not recreate the surface: {e:#}");
                    event_loop.exit();
                }
            }
            return;
        }
        let mut attrs = Window::default_attributes().with_title("demarc");
        // On iOS this would size the view, which should cover the screen.
        if !cfg!(target_os = "ios") {
            attrs = attrs.with_inner_size(PhysicalSize::new(WINDOW_SIZE.0, WINDOW_SIZE.1));
        }
        match event_loop
            .create_window(attrs)
            .map_err(anyhow::Error::from)
            .and_then(|window| Gfx::new(Arc::new(window), &self.ui.ctx))
        {
            Ok(gfx) => {
                self.gfx = Some(gfx);
                self.audio.activate();
                #[cfg(target_os = "ios")]
                keep_screen_on();
            }
            Err(e) => {
                eprintln!("Could not open a window: {e:#}");
                event_loop.exit();
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.cancel_touch();
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.surface = None;
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let WindowEvent::Touch(t) = &event
            && *self
                .touchpads
                .entry(t.device_id)
                .or_insert_with(|| is_touchpad(t.device_id))
        {
            return;
        }
        if self.mouse_event(&event) || self.ui_event(&event) {
            if std::mem::take(&mut self.quit) {
                quit(event_loop);
            }
            if let Some(gfx) = self.gfx.as_ref() {
                gfx.window.request_redraw();
            }
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gfx) = self.gfx.as_mut() {
                    gfx.resize(size);
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        logical_key,
                        state,
                        repeat: false,
                        ..
                    },
                ..
            } => self.key(
                code,
                typed_char(&logical_key),
                state == ElementState::Pressed,
            ),
            // The iOS soft keyboard only says which character it typed.
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Unidentified(_),
                        logical_key,
                        state,
                        repeat: false,
                        ..
                    },
                ..
            } if let Some(c) = typed_char(&logical_key) => {
                let code = match c {
                    '\n' => KeyCode::Enter,
                    ' ' => KeyCode::Space,
                    _ => KeyCode::F35,
                };
                self.key(code, Some(c), state == ElementState::Pressed);
            }
            WindowEvent::Touch(touch) => self.touch(touch),
            WindowEvent::Focused(false) => {
                self.meta = 0;
                self.cancel_touch();
            }
            WindowEvent::RedrawRequested => {
                if let Some(gfx) = self.gfx.as_mut() {
                    self.ui.key_held = self.mouse.map(|(_, b)| b).or(self.gesture.held());
                    let began = Instant::now();
                    let (frame, picked) = gfx.run_ui(&mut self.ui);
                    let drawn = Instant::now();
                    if frame.repaint {
                        gfx.window.request_redraw();
                    }
                    let stars = frame.stars > 0.0;
                    // Paced by the display; `step` starts it again if not shown.
                    if gfx.render(frame) && stars {
                        gfx.window.request_redraw();
                    }
                    if let Some(perf) = self.perf.as_mut() {
                        perf.ui.add(drawn - began);
                        perf.render.add(drawn.elapsed());
                    }
                    if let Some(file) = picked {
                        self.picked = true;
                        self.load(file);
                    }
                    if std::mem::take(&mut self.ui.shuffle_requested) {
                        // Shuffling a big list stalls this thread.
                        self.unload();
                        self.ui.info("");
                        if let Some(file) = self.ui.shuffle() {
                            self.picked = true;
                            self.load(file);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_frame {
            // Skip missed frames rather than trying to catch up on them.
            self.next_frame = (self.next_frame + self.frame_time).max(now);
            self.step();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

fn load_core(platform: Platform, work: &WorkFile) -> Result<RetroCoreThreaded> {
    let name = platform.core();
    let path = find_core(name).ok_or_else(|| {
        anyhow!(
            "could not find {} — set DEMARC_CORE_DIR, or run demarc once to \
             download it into the core cache",
            dylib_name(name)
        )
    })?;
    let system = platform.system_dir(work)?;
    info!("Core: {}", path.display());
    info!("System dir: {}", system.display());
    RetroCoreThreaded::new(&path, &system, Some(&work.path), work.get_all_meta(), false)
        .with_context(|| format!("could not start {}", path.display()))
}

// -------------------------------------------------------------------------
// Android entry point
// -------------------------------------------------------------------------

/// Files packaged in the APK (`android/app/src/main/assets/`), and where each
/// one is unpacked under the app's data directory. A core cannot read out of
/// the APK, and VICE looks for cartridge images in `<system dir>/vice/<machine>`.
/// iOS copies the same files out of its app bundle.
#[cfg(any(target_os = "android", target_os = "ios"))]
const ASSETS: [(&str, &str); 5] = [
    ("rr38ppal-auto.crt", "vice/C64/rr38ppal-auto.crt"),
    ("rr38ppal.crt", "vice/C64/rr38ppal.crt"),
    ("tar_v2_pal.crt", "vice/C64/tar_v2_pal.crt"),
    (DB_ASSET, DB_ASSET),
    (
        database::overrides::FILE_NAME,
        database::overrides::FILE_NAME,
    ),
];

fn rom_message(missing: &MissingRoms) -> String {
    let (needs, files) = match missing.kind {
        RomKind::Kickstart => ("Amiga demos need the Kickstart ROMs", "Kickstart files"),
        RomKind::Tos => ("Atari demos need a TOS ROM", "TOS images"),
    };
    let own = if cfg!(target_os = "android") {
        "\n".to_owned()
    } else {
        format!(
            "Copy your own {files} to\n{}",
            missing.kind.user_dir().display()
        )
    };
    format!("{needs}\nMissing: {}\n{own}", missing.names)
}

#[cfg(any(target_os = "android", target_os = "ios"))]
const DB_ASSET: &str = "csdb.txt";

/// The Demozoo releases, cut out of demozoo.txt by `scripts/run-android.sh`.
#[cfg(any(target_os = "android", target_os = "ios"))]
const DEMOZOO_DB: &str = "demozoo-mini.txt";

/// What Fuse does not have built in: the Scorpion, which it runs TR-DOS disks
/// on, and the Pentagon.
#[cfg(target_os = "android")]
const FUSE_ROMS: [&str; 7] = [
    "256s-0.rom",
    "256s-1.rom",
    "256s-2.rom",
    "256s-3.rom",
    "128p-0.rom",
    "128p-1.rom",
    "trdos.rom",
];

/// The drive skeletons and WHDLoad, unpacked into the system dir.
#[cfg(any(target_os = "android", target_os = "ios"))]
const AMIGA_ZIP: &str = "amiga.zip";

/// Write each of `assets`, as `read` gives it, to its place under `dir`.
/// Unconditionally, so a rebuilt app replaces whatever the last one left behind.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn install_assets<'a>(
    dir: &std::path::Path,
    assets: impl IntoIterator<Item = (&'a str, &'a str)>,
    mut read: impl FnMut(&str) -> Result<Vec<u8>>,
) -> Result<()> {
    for (name, dest) in assets {
        let data = read(name)?;
        let path = dir.join(dest);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, &data)?;
        info!("Installed {} ({} bytes)", path.display(), data.len());
    }
    Ok(())
}

#[cfg(target_os = "android")]
fn read_asset(app: &winit::platform::android::activity::AndroidApp, name: &str) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut asset = app
        .asset_manager()
        .open(&std::ffi::CString::new(name)?)
        .ok_or_else(|| anyhow!("no asset {name} in the APK"))?;
    let mut bytes = Vec::new();
    asset.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The drive skeletons out of the APK, and the Kickstarts out of
/// Amiga Forever when it is installed.
#[cfg(target_os = "android")]
fn install_amiga(
    app: &winit::platform::android::activity::AndroidApp,
    data: &std::path::Path,
) -> Result<()> {
    install_assets(data, [(AMIGA_ZIP, AMIGA_ZIP)], |name| read_asset(app, name))?;
    crate::amiga::unpack_zip(&data.join(AMIGA_ZIP), data)?;
    let apk = crate::amiga::package_path(app, crate::amiga::FOREVER_PACKAGE)
        .ok_or_else(|| anyhow!("{} is not installed", crate::amiga::FOREVER_PACKAGE))?;
    crate::amiga::install_kickstarts(&apk, &release_io::amiga::amiga_system_dir())?;
    Ok(())
}

/// What `android-activity`'s NativeActivity glue calls on its own thread, in
/// place of `main`. Declared `extern "Rust"` there, so no `extern "C"` here.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::event_loop::EventLoop;
    use winit::platform::android::EventLoopBuilderExtAndroid;

    retro_core::android::init_logging();
    crate::web::set_app(app.clone());
    // A dimmed screen throttles the CPU, and the demo with it.
    {
        use winit::platform::android::activity::WindowManagerFlags;
        app.set_window_flags(
            WindowManagerFlags::KEEP_SCREEN_ON,
            WindowManagerFlags::empty(),
        );
    }

    let run = || -> Result<()> {
        // The app's private data directory is the only writable place: the
        // core's system dir, the download cache and every temp dir go there.
        let data = app
            .internal_data_path()
            .ok_or_else(|| anyhow!("no internal data path"))?;
        let tmp = data.join("tmp");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp)?;
        // SAFETY: nothing else in the process reads the environment this early.
        unsafe { std::env::set_var("TMPDIR", &tmp) };
        // `adb shell setprop debug.minimarc.perf 1` turns the perf log on.
        let perf = std::process::Command::new("getprop")
            .arg("debug.minimarc.perf")
            .output();
        if perf.is_ok_and(|out| out.stdout.starts_with(b"1")) {
            // SAFETY: as above.
            unsafe { std::env::set_var("MINIMARC_PERF", "1") };
        }
        release_io::set_cache_dir(data.join("cache"));
        retro_core::set_system_dir(data.clone());
        install_assets(&data, ASSETS, |name| read_asset(&app, name))?;
        install_assets(
            &data,
            [
                (DEMOZOO_DB, DEMOZOO_DB),
                ("dos4gw.exe", "dos/dos4gw.exe"),
                // The empty floppy of hatari's hard drive boot.
                ("BOOT.ST", "hatari/BOOT.ST"),
            ],
            |name| read_asset(&app, name),
        )?;
        for rom in FUSE_ROMS {
            install_assets(&data, [(rom, &*format!("fuse/{rom}"))], |name| {
                read_asset(&app, name)
            })?;
        }
        if let Some(dir) = app.external_data_path()
            && let Err(e) = crate::roms::set_user_dir(dir)
        {
            tracing::warn!("No directory for ROMs: {e:#}");
        }
        if let Err(e) = install_amiga(&app, &data) {
            tracing::warn!("No Amiga: {e:#}");
        }
        if let Some(dir) = app.external_data_path() {
            let dir = dir.join("local");
            let _ = std::fs::create_dir_all(&dir);
            crate::ui::set_local_dir(dir);
        }

        let event_loop = EventLoop::builder().with_android_app(app).build()?;
        event_loop.run_app(&mut App::new(vec![
            data.join(DB_ASSET),
            data.join(DEMOZOO_DB),
        ]))?;
        Ok(())
    };
    // The panic hook has logged a panic already.
    if let Ok(Err(e)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        tracing::error!("{e:#}");
    }
    // Android keeps the process after the activity is gone and would call
    // this again in it, where the logger, winit and the core are all set up.
    std::process::exit(0);
}

// -------------------------------------------------------------------------
// iOS
// -------------------------------------------------------------------------

/// Point everything writable into the app's container and copy what the core
/// reads from its system dir out of the bundle (`scripts/run-ios.sh` puts it
/// there). Returns the databases to open.
#[cfg(target_os = "ios")]
pub fn ios_setup() -> Result<Vec<std::path::PathBuf>> {
    let bundle = std::env::current_exe()?
        .parent()
        .ok_or_else(|| anyhow!("no bundle directory"))?
        .to_owned();
    let home = std::env::var_os("HOME").ok_or_else(|| anyhow!("no HOME"))?;
    let home = std::path::PathBuf::from(home);
    let data = home.join("Library/Application Support");
    release_io::set_cache_dir(home.join("Library/Caches/releases"));
    retro_core::set_system_dir(data.clone());
    // The database is read in place.
    let assets = ASSETS.into_iter().filter(|(name, _)| *name != DB_ASSET);
    install_assets(&data, assets, |name| {
        std::fs::read(bundle.join(name)).with_context(|| format!("no {name} in the app bundle"))
    })?;
    play_audio();
    Ok(vec![bundle.join(DB_ASSET), bundle.join(DEMOZOO_DB)])
}

/// The default audio session is muted by the silent switch and stops in the
/// background.
#[cfg(target_os = "ios")]
fn play_audio() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    #[link(name = "AVFoundation", kind = "framework")]
    unsafe extern "C" {
        static AVAudioSessionCategoryPlayback: *const AnyObject;
    }
    let no_error = std::ptr::null_mut::<*mut AnyObject>();
    // SAFETY: plain AVAudioSession calls with valid arguments.
    unsafe {
        let session: *mut AnyObject = msg_send![class!(AVAudioSession), sharedInstance];
        let category: bool =
            msg_send![session, setCategory: AVAudioSessionCategoryPlayback, error: no_error];
        let active: bool = msg_send![session, setActive: true, error: no_error];
        if !(category && active) {
            tracing::warn!("could not set up the audio session");
        }
    }
}

/// A locked screen stops the demo.
#[cfg(target_os = "ios")]
fn keep_screen_on() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    // SAFETY: called from the event loop, which is the main thread.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
        let _: () = msg_send![app, setIdleTimerDisabled: true];
    }
}

#[cfg(test)]
#[path = "tests/player_tests.rs"]
mod tests;
