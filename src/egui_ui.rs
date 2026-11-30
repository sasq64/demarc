//! The Bevy side of the egui UI in [`retro_ui`]: feeds it the app's messages
//! and state, and turns what it returns back into messages.

use bevy::{camera::visibility::RenderLayers, prelude::*};
use bevy_egui::{
    EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext, egui,
};
use retro_ui::fuzzy_list::SortOrder;
use retro_ui::{Hud, Picker};

use crate::config::Args;
use crate::egui_settings::SettingsState;
use crate::emu_file::{Award, EmuFile};
use crate::headless::{HeadlessTarget, camera_target};
use crate::ui::{FuzzyListSelect, SetHudText, ShowFuzzyList, UiState};

use resvg::tiny_skia;
use resvg::usvg::{self, Tree};

pub struct EguiUiPlugin;

static ICON_SVG: &[u8] = include_bytes!("../files/coupdecoeur.svg");
static STAR_SVG: &[u8] = include_bytes!("../files/viewingtip.svg");

/// Rasterize an SVG (from bytes) into an egui::ColorImage at the given
/// pixel size. `target_size` is in physical pixels.
pub(crate) fn rasterize_svg(
    svg_bytes: &[u8],
    target_size: [u32; 2],
) -> anyhow::Result<egui::ColorImage> {
    let opt = usvg::Options::default();

    // If your SVG uses system fonts (text elements), you need a fontdb.
    // Skip this if your SVG is pure vector shapes.
    // let mut fontdb = usvg::fontdb::Database::new();
    // fontdb.load_system_fonts();

    let tree = Tree::from_data(svg_bytes, &opt)?;

    let [w, h] = target_size;
    let mut pixmap =
        tiny_skia::Pixmap::new(w, h).ok_or_else(|| anyhow::anyhow!("invalid pixmap dimensions"))?;

    // Scale the SVG's own viewBox size to fit target_size.
    let svg_size = tree.size();
    let transform =
        tiny_skia::Transform::from_scale(w as f32 / svg_size.width(), h as f32 / svg_size.height());

    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // tiny_skia::Pixmap stores premultiplied RGBA — egui::ColorImage
    // wants straight (non-premultiplied) RGBA, so unpremultiply per pixel.
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for px in pixmap.pixels() {
        let a = px.alpha();
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let unpremul = |c: u8| ((c as u32 * 255) / a as u32) as u8;
            rgba.extend_from_slice(&[
                unpremul(px.red()),
                unpremul(px.green()),
                unpremul(px.blue()),
                a,
            ]);
        }
    }

    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        &rgba,
    ))
}

/// Call once (e.g. lazily on first frame, or in app init) and cache the handle.
fn load_icon_texture(
    ctx: &egui::Context,
    name: &str,
    pixels: &[u8],
) -> anyhow::Result<egui::TextureHandle> {
    let image = rasterize_svg(pixels, [64, 64])?;
    Ok(ctx.load_texture(name, image, egui::TextureOptions::LINEAR))
}

fn setup_egui(mut contexts: EguiContexts, mut done: Local<bool>) -> Result {
    if *done {
        return Ok(());
    }
    let font = std::fs::read(newsys::system_dir().join("font.ttf"))?;
    retro_ui::apply_style(contexts.ctx_mut()?, font);
    *done = true;
    Ok(())
}

pub(crate) fn theme_path(theme: &str) -> std::path::PathBuf {
    let path = std::path::PathBuf::from(theme);
    if path.is_file() {
        return path;
    }
    newsys::system_dir()
        .join("themes")
        .join(format!("{theme}.toml"))
}

/// Loads `--theme`, and loads it again whenever the file's mtime changes.
fn reload_theme(
    mut contexts: EguiContexts,
    args: Res<Args>,
    time: Res<Time<Real>>,
    mut next_check: Local<f32>,
    mut loaded: Local<Option<std::time::SystemTime>>,
) -> Result {
    let Some(theme) = &args.theme else {
        return Ok(());
    };
    let now = time.elapsed_secs();
    if now < *next_check {
        return Ok(());
    }
    *next_check = now + 0.5;
    let path = theme_path(theme);
    let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
        if loaded.is_none() {
            warn!("Theme {} not found", path.display());
            *loaded = Some(std::time::SystemTime::UNIX_EPOCH);
        }
        return Ok(());
    };
    if *loaded == Some(modified) {
        return Ok(());
    }
    *loaded = Some(modified);
    match std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|src| retro_ui::Theme::from_toml(&src))
    {
        Ok(t) => {
            info!("Theme {} loaded", path.display());
            let dir = path.parent().unwrap_or(std::path::Path::new("."));
            let fonts = t.fonts().map(|name| {
                let file = dir.join(name?);
                std::fs::read(&file)
                    .inspect_err(|e| warn!("Font {}: {e}", file.display()))
                    .ok()
            });
            let ctx = contexts.ctx_mut()?;
            retro_ui::set_fonts(ctx, fonts);
            retro_ui::set_theme(ctx, t);
        }
        Err(e) => warn!("Theme {}: {e}", path.display()),
    }
    Ok(())
}

/// The icon textures for `ctx`, rasterized and uploaded on first use. Each
/// window's context has its own texture manager, so they cannot be shared.
fn icons(ctx: &egui::Context) -> Option<(egui::TextureId, egui::TextureId)> {
    let key = egui::Id::new("icons");
    let pair = match ctx.data(|d| d.get_temp::<(egui::TextureHandle, egui::TextureHandle)>(key)) {
        Some(pair) => pair,
        None => {
            let heart = load_icon_texture(ctx, "heart_icon", ICON_SVG).ok()?;
            let star = load_icon_texture(ctx, "star_icon", STAR_SVG).ok()?;
            ctx.data_mut(|d| d.insert_temp(key, (heart.clone(), star.clone())));
            (heart, star)
        }
    };
    Some((pair.0.id(), pair.1.id()))
}

#[derive(Resource, Default)]
pub struct HudState {
    hud: Hud,
    picker: Picker<EmuFile>,
    /// How many dialogs (`crate::egui_settings`, `crate::shader_dialog`) are up.
    /// Counted rather than a flag so closing one dialog while another is still
    /// open does not hand the keyboard back to the emulated machine.
    open_dialogs: u32,
}

impl HudState {
    /// The search box text, when the list currently open is `id`'s.
    pub fn list_query(&self, id: usize) -> Option<&str> {
        self.picker.query(id)
    }

    /// Source id of the highlighted row in list `id`, while it is open.
    pub fn list_selected_item(&self, id: usize) -> Option<usize> {
        self.picker.selected_item(id)
    }

    /// Told by a dialog as it opens and closes. Each dialog reports each
    /// transition once, so the count only has to survive a stray close.
    pub fn set_settings_open(&mut self, open: bool) {
        self.open_dialogs = if open {
            self.open_dialogs + 1
        } else {
            self.open_dialogs.saturating_sub(1)
        };
    }

    pub fn take_title_click(&mut self) -> Option<retro_ui::TitleClick> {
        self.picker.take_title_click()
    }

    pub fn take_order_click(&mut self) -> Option<SortOrder> {
        self.picker.take_order_click()
    }

    pub fn close_list(&mut self) {
        self.picker.show_list = false;
    }
}

/// The modifier keys held *right now*, read from Bevy rather than from egui.
/// egui only learns about a modifier through the key events it is fed, so one
/// pressed here and released while another window had focus stays "held" for
/// good -- and every exact-match lookup against [`egui::Modifiers::NONE`] then
/// quietly stops matching, which is what leaves the picker unable to see a
/// plain arrow key again. Bevy clears its keyboard state outright on
/// [`KeyboardFocusLost`](bevy::input::keyboard::KeyboardFocusLost), so this
/// answer recovers by itself.
pub(crate) fn live_modifiers(keys: &ButtonInput<KeyCode>) -> egui::Modifiers {
    let held = |a, b| keys.pressed(a) || keys.pressed(b);
    let alt = held(KeyCode::AltLeft, KeyCode::AltRight);
    let ctrl = held(KeyCode::ControlLeft, KeyCode::ControlRight);
    let shift = held(KeyCode::ShiftLeft, KeyCode::ShiftRight);
    let mac_cmd = cfg!(target_os = "macos") && held(KeyCode::SuperLeft, KeyCode::SuperRight);
    egui::Modifiers {
        alt,
        ctrl,
        shift,
        mac_cmd,
        // What "the" modifier is: Cmd on macOS, Ctrl everywhere else.
        command: if cfg!(target_os = "macos") {
            mac_cmd
        } else {
            ctrl
        },
    }
}

/// Replaces what egui believes is held -- both the running state and the
/// modifiers stamped on the key events still queued for this frame -- with
/// `mods`, so everything drawn afterwards resolves its shortcuts against the
/// live keyboard instead of a stuck one.
fn sync_modifiers(i: &mut egui::InputState, mods: egui::Modifiers) {
    i.modifiers = mods;
    for event in &mut i.events {
        if let egui::Event::Key { modifiers, .. } = event {
            *modifiers = mods;
        }
    }
}

/// 18 rows in the picker instead of 26.
const LAUNCHER_ZOOM: f32 = 1.45;
const DECK_SETTINGS_ZOOM: f32 = 2.0;

pub(crate) fn update_ui(
    mut contexts: EguiContexts,
    mut state: ResMut<HudState>,
    time: Res<Time>,
    mut selected: MessageWriter<FuzzyListSelect>,
    keys: Res<ButtonInput<KeyCode>>,
    camera: Single<&Camera, With<PrimaryEguiContext>>,
    settings: Res<crate::demarc_settings::DemarcSettings>,
    dialog: Option<Res<SettingsState<crate::demarc_settings::DemarcSettings>>>,
    emus: Query<&crate::emulator::Emulator>,
    app: Res<crate::config::AppSettings>,
    views: Query<(&crate::emulator::Emulator, &crate::frontend::EmuView)>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if let (Some(size), Some(factor)) =
        (camera.logical_target_size(), camera.target_scaling_factor())
    {
        let zoom = if settings.zoom_launcher && state.picker.is_open() {
            LAUNCHER_ZOOM
        } else if dialog.is_some_and(|d| d.is_open()) && crate::on_steam_deck() {
            DECK_SETTINGS_ZOOM
        } else {
            1.0
        };
        retro_ui::set_scale(ctx, size.y, factor, zoom);
    }
    // Before anything reads this frame's keys, the dialogs drawn after this
    // system included.
    if emus.iter().all(|e| e.core.is_none()) {
        retro_ui::paint_screen(ctx);
    }
    let mods = live_modifiers(&keys);
    ctx.input_mut(|i| sync_modifiers(i, mods));
    state.hud.show(
        ctx,
        time.elapsed_secs(),
        crate::emu_file::bytes_in_progress(),
        app.record.then(|| {
            emus.iter()
                .filter_map(|e| e.sink.recording_time())
                .max()
                .unwrap_or_default()
        }),
    );
    if app.show_leds
        && let Some(core) = views
            .iter()
            .find(|(emu, view)| !emu.is_crossfade && view.index == app.current_emu)
            .and_then(|(emu, _)| emu.core.as_ref())
    {
        draw_leds(ctx, core.state());
    }
    if let Some(picked) = draw_picker(ctx, &mut state.picker) {
        selected.write(FuzzyListSelect {
            id: picked.id,
            item: picked.item,
            text: picked.text,
            alt: picked.alt,
            emu_file: picked.data,
        });
    }
    Ok(())
}

fn draw_leds(ctx: &egui::Context, state: u64) {
    let (count, mask) = retro_core::backend::leds(state);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("leds"),
    ));
    let size = egui::vec2(18.0, 7.0);
    let origin = ctx.content_rect().left_bottom() + egui::vec2(16.0, -16.0 - size.y);
    const COLORS: [(u8, u8, u8); 3] = [(255, 60, 60), (60, 255, 60), (255, 220, 40)];
    for (i, &(r, g, b)) in COLORS.iter().enumerate().take(count) {
        let rect = egui::Rect::from_min_size(origin + egui::vec2(i as f32 * 26.0, 0.0), size);
        if mask & (1 << i) != 0 {
            let glow = egui::Shadow {
                offset: [0, 0],
                blur: 12,
                spread: 2,
                color: egui::Color32::from_rgba_unmultiplied(r, g, b, 140),
            };
            painter.add(glow.as_shape(rect, 2));
            painter.rect_filled(rect, 2, egui::Color32::from_rgb(r, g, b));
        } else {
            painter.rect_filled(rect, 2, egui::Color32::from_rgb(r / 5, g / 5, b / 5));
        }
    }
}

fn draw_picker(
    ctx: &egui::Context,
    picker: &mut Picker<EmuFile>,
) -> Option<retro_ui::Picked<EmuFile>> {
    let (heart_id, star_id) = icons(ctx)?;
    let colors = retro_ui::theme(ctx).picker.clone();
    picker.show(ctx, |job, source, id| {
        let mut cdc = 0;
        let mut vt = false;
        let mut winner = 0;
        let mut nominee = 0;
        let mut cached = false;
        if let Some(emu_file) = source.get_data(id) {
            cdc = emu_file.cdc();
            for award in emu_file.get_wins() {
                match award {
                    Award::ViewingTip => vt = true,
                    _ => winner += 1,
                }
            }
            for award in emu_file.get_nominees() {
                match award {
                    Award::ViewingTip => vt = true,
                    _ => nominee += 1,
                }
            }
            cached = emu_file.is_cached();
        }
        let font = job
            .sections
            .first()
            .map(|s| s.format.font_id.clone())
            .unwrap_or_default();
        if cached {
            job.append(
                "\u{f409}",
                10.0,
                egui::TextFormat::simple(font.clone(), colors.cached),
            );
        }

        for _ in 0..winner {
            job.append(
                " \u{f4cf}",
                0.0,
                egui::TextFormat::simple(font.clone(), colors.award_winner),
            );
        }
        for _ in 0..nominee {
            job.append(
                " \u{f4cf}",
                0.0,
                egui::TextFormat::simple(font.clone(), colors.award_nominee),
            );
        }
        let mut x = if winner > 0 || nominee > 0 {
            20.0
        } else {
            10.0
        };
        let mut images = Vec::new();
        for _ in 0..cdc {
            images.push((heart_id, x));
            x += 12.0;
        }
        if vt {
            images.push((star_id, x + 12.0));
        }
        images
    })
}

fn spawn_toast(
    mut state: ResMut<HudState>,
    time: Res<Time>,
    mut reader: MessageReader<SetHudText>,
) {
    for msg in reader.read() {
        info!("MSG: {}", msg.text);
        state.hud.set_text(
            msg.location,
            &msg.text,
            time.elapsed_secs(),
            msg.delay,
            msg.duration,
        );
    }
}

fn open_fuzzy_list(mut state: ResMut<HudState>, mut reader: MessageReader<ShowFuzzyList>) {
    for msg in reader.read() {
        state.picker.open(
            msg.id,
            msg.source.clone(),
            msg.prompt.as_deref(),
            msg.selected,
            &msg.title,
            msg.title_select,
            msg.keep_open,
        );
    }
}

fn sync_ui_state(hud: Res<HudState>, mut ui: ResMut<UiState>) {
    ui.set_if_neq(UiState {
        modal: hud.picker.is_open() || hud.open_dialogs > 0,
    });
}

fn setup_ui_camera(
    mut commands: Commands,
    headless: Option<Res<HeadlessTarget>>,
    args: Res<Args>,
    mut egui: ResMut<EguiGlobalSettings>,
) {
    // Camera for full res UI on top of screen.
    let mut camera = commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        camera_target(headless.as_deref()),
        RenderLayers::layer(2),
    ));
    // In DJ mode the cue window's camera hosts egui instead (see `crate::dj`).
    if !crate::dj::enabled(&args) {
        camera.insert(PrimaryEguiContext);
        // No window to take keyboard focus, so injected keys go to it directly.
        if headless.is_some() {
            let ui = camera.id();
            egui.enable_focused_non_window_context_updates = false;
            commands.insert_resource(bevy_egui::input::FocusedNonWindowEguiContext(ui));
        }
    }
}

impl Plugin for EguiUiPlugin {
    fn build(&self, app: &mut App) {
        // Bindless egui loses the device on WARP (D3D12 software rendering).
        let egui = EguiPlugin {
            bindless_mode_array_size: None,
            ..default()
        };
        app.add_plugins((egui, crate::ui_shader::UiShaderPlugin));
        // `EguiPlugin::build` has already run and inserted the resource, so this
        // lands before any camera is spawned in `Startup`.
        app.world_mut()
            .resource_mut::<EguiGlobalSettings>()
            .auto_create_primary_context = false;
        app.add_systems(
            EguiPrimaryContextPass,
            (
                setup_egui,
                reload_theme,
                crate::ui_shader::update_shaders,
                update_ui,
            )
                .chain(),
        )
        .add_message::<SetHudText>()
        .add_message::<ShowFuzzyList>()
        .add_message::<FuzzyListSelect>()
        .add_systems(Startup, setup_ui_camera)
        .add_systems(PreUpdate, sync_ui_state)
        .add_systems(
            Update,
            (
                spawn_toast.run_if(on_message::<SetHudText>),
                open_fuzzy_list.run_if(on_message::<ShowFuzzyList>),
            ),
        )
        .insert_resource(HudState::default())
        .insert_resource(UiState::default());
    }
}
