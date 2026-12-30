//! The egui side: the picker over the navigator tree, and the corner texts.

use std::time::{Duration, Instant};

use crate::pager::{Page, Pager};
use crate::roms::RomKind;
use crate::settings::Setup;
use database::emu_file::{EmuFile, FileSource, bytes_in_progress};
use database::playlists::Playlists;
use indexmap::IndexMap;
use navigator::{FAVORITES, IMPORT, LOCAL, Navigator, OpenStep, setup_navigator, setup_phone};
use retro_core::libretro;
use retro_ui::fuzzy_list::SortOrder;
use retro_ui::message_box::MessageBox;
use retro_ui::popup_menu::PopupMenu;
use retro_ui::{Hud, HudLocation, Picker, TitleClick};

#[cfg(feature = "quest")]
mod create;
#[cfg(feature = "quest")]
mod ssh;
#[cfg(feature = "quest")]
pub use ssh::SshRequest;

pub(crate) const FONT: &[u8] = include_bytes!("../../../system/font.ttf");

/// What a key bar button does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Option,
    Select,
    Start,
    F1,
    F3,
    F5,
    F7,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    MouseLeft,
    MouseRight,
    Tab,
    Esc,
    Space,
    Return,
    /// Toggles [`Ui::touch_input`].
    InputLock,
    /// The release's web page.
    Csdb,
    Disk,
    Reset,
    Pause,
    Warp,
    Prev,
    Next,
    Back,
    Stop,
    /// The heart left of the info text.
    Favorite,
}

/// The key bar's buttons.
const ROWS: [&[Button]; 2] = {
    use Button::*;
    [
        &[F1, F3, F5, F7, Space, Return, InputLock, Csdb],
        &[Disk, Stop, Reset, Pause, Warp, Prev, Next, Back],
    ]
};

const AMIGA_ROWS: [&[Button]; 2] = {
    use Button::*;
    [
        &[
            MouseLeft, MouseRight, Tab, Esc, Space, Return, InputLock, Csdb,
        ],
        ROWS[1],
    ]
};

const DOS_ROWS: [&[Button]; 2] = {
    use Button::*;
    [&[Esc, Tab, F1, F3, Space, Return, InputLock, Csdb], ROWS[1]]
};

const ATARI_XL_ROWS: [&[Button]; 2] = {
    use Button::*;
    [
        &[Option, Select, Start, Esc, Space, Return, InputLock, Csdb],
        ROWS[1],
    ]
};

const SPECTRUM_ROWS: [&[Button]; 2] = {
    use Button::*;
    [
        &[
            Digit1, Digit2, Digit3, Digit4, Space, Return, InputLock, Csdb,
        ],
        ROWS[1],
    ]
};

const BACK_COLOR: egui::Color32 = egui::Color32::from_rgb(0xff, 0xb8, 0x6c);
const WEB_COLOR: egui::Color32 = egui::Color32::from_rgb(0xa0, 0x80, 0xfc);

impl Button {
    /// Whether pressing it closes the key bar.
    pub fn closes_bar(self) -> bool {
        self == Button::Csdb || ROWS[1].contains(&self)
    }

    /// The key it holds down, if it is a key.
    pub fn key(self) -> Option<libretro::retro_key> {
        use libretro::*;
        Some(match self {
            Button::Option => RETROK_F2,
            Button::Select => RETROK_F3,
            Button::Start => RETROK_F4,
            Button::F1 => RETROK_F1,
            Button::F3 => RETROK_F3,
            Button::F5 => RETROK_F5,
            Button::F7 => RETROK_F7,
            Button::Digit1 => RETROK_1,
            Button::Digit2 => RETROK_2,
            Button::Digit3 => RETROK_3,
            Button::Digit4 => RETROK_4,
            Button::Space => RETROK_SPACE,
            Button::Return => RETROK_RETURN,
            Button::Esc => RETROK_ESCAPE,
            Button::Tab => RETROK_TAB,
            _ => return None,
        })
    }

    fn label(self, paused: bool, amiga: bool) -> &'static str {
        match self {
            Button::Option => "Op",
            Button::Select => "Se",
            Button::Start => "St",
            Button::F1 => "F1",
            Button::F3 => "F3",
            Button::F5 => "F5",
            Button::F7 => "F7",
            Button::Digit1 => "1",
            Button::Digit2 => "2",
            Button::Digit3 => "3",
            Button::Digit4 => "4",
            Button::MouseLeft => "\u{f037d}L",
            Button::MouseRight => "\u{f037d}R",
            Button::Tab => "\u{f0312}",
            Button::Esc => "󱊷",
            Button::Space => "󱁐",
            Button::Return => "󰌑",
            Button::InputLock if amiga => "",
            Button::InputLock => "󰁁",
            Button::Csdb => "󰖟",
            Button::Back => "",
            Button::Stop => "",
            Button::Disk => "󰉉",
            Button::Reset => "󰜉",
            Button::Pause if paused => "",
            Button::Pause => "",
            Button::Warp => "",
            Button::Next => "",
            Button::Prev => "",
            Button::Favorite => HEART_OUTLINE,
        }
    }
}
const OPEN: &str = "\u{f0770} Open...";
const ADD_FAVORITE: &str = "\u{f02d1} Add Favorite";
const WEBPAGE: &str = "\u{f059f} Goto Webpage";
const DELETE: &str = "\u{f1f8} Delete";
const CREATE: &str = "\u{f0c7} Create";
const CANCEL: &str = "\u{f073a} Cancel";
#[derive(Clone, Copy, PartialEq, Debug)]
enum MenuAction {
    Open,
    AddFavorite,
    Webpage,
    Delete,
    Create,
    Cancel,
}

impl MenuAction {
    fn label(self) -> &'static str {
        match self {
            MenuAction::Open => OPEN,
            MenuAction::AddFavorite => ADD_FAVORITE,
            MenuAction::Webpage => WEBPAGE,
            MenuAction::Delete => DELETE,
            MenuAction::Create => CREATE,
            MenuAction::Cancel => CANCEL,
        }
    }
}

const HEART: &str = "\u{f02d1}";
const HEART_OUTLINE: &str = "\u{f02d5}";
/// The heart's size over the info text's.
const HEART_SCALE: f32 = 2.0;
const ARROW: &str = "\u{f061}";
const POWER: &str = "󰈆";
const STRIP_ICON_SIZE: f32 = 40.0;
const QUIT_COLOR: egui::Color32 = egui::Color32::RED;
const KEY_SIZE: f32 = 26.0;
const HUD_SCALE: f32 = 0.35;
const ERROR_COLOR: egui::Color32 = egui::Color32::from_rgb(0xff, 0x80, 0x80);
/// Physical pixels from the top and right edges to the info text.
const INFO_MARGIN: f32 = 50.0;
const INFO_TIME: Duration = Duration::from_secs(5);
const FOREVER: Duration = Duration::from_secs(3600 * 24 * 365);
const BACK_ARROW: &str = "\u{f060}";
const SETTINGS_TEXT_SIZE: f32 = 36.0;
const SETTINGS_ROW_SIZE: f32 = 28.0;
const SETTINGS_SUB_SIZE: f32 = 20.0;
const SETTINGS_ROW_HEIGHT: f32 = (SETTINGS_ROW_SIZE + SETTINGS_SUB_SIZE) * 1.3 + 16.0;
const SETTINGS_FILL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(28, 23, 34, 242);

pub struct Ui {
    pub ctx: egui::Context,
    picker: Picker<EmuFile>,
    /// The list beside the current one while they scroll.
    other: Picker<EmuFile>,
    /// Stack positions of the lists in `other` and `picker`.
    other_pos: isize,
    shown_pos: isize,
    /// Scrolls between those two; its page is the side `picker` is on.
    lists: Pager,
    /// The pan moves `lists`, not `pager`.
    pan_lists: bool,
    pager: Pager,
    /// The emulator has a screen of its own, in VR, and no page here.
    pub one_page: bool,
    /// With `one_page`, whether the keyboard is the emulator's.
    pub emulator_keys: bool,
    hud: Hud,
    navigator: Navigator,
    start: Instant,
    /// Set by a tap on the search box, until a tap elsewhere, or a swipe up
    /// on the emulator.
    pub soft_keyboard: bool,
    /// How long the GPU takes in VR, for the settings.
    pub render_stats: String,
    /// Fingers on the emulator are cursor keys, or the mouse on an Amiga or ST.
    pub touch_input: bool,
    pub keys_open: bool,
    /// Where the key bar starts, in points, when it goes under the frame.
    pub bar_top: Option<f32>,
    /// The key bar button a finger is on.
    pub key_held: Option<Button>,
    key_rects: Vec<(Button, egui::Rect)>,
    pub paused: bool,
    /// An Amiga or Atari ST is running: the key bar has the mouse buttons.
    pub amiga: bool,
    pub dos: bool,
    pub spectrum: bool,
    pub atari_xl: bool,
    /// Shuffle was chosen in the picker; see [`Ui::shuffle`].
    pub shuffle_requested: bool,
    info_text: String,
    info_shown: bool,
    favorites: Option<Playlists>,
    /// The release last handed to the loader.
    pub playing: Option<EmuFile>,
    message: MessageBox,
    menu: PopupMenu,
    /// The entry `menu` is for, its item and the list it is in.
    menu_target: Option<(String, usize, EmuFile)>,
    menu_actions: Vec<MenuAction>,
    /// The entry to make a floppy of in the VR room.
    pub created: Option<EmuFile>,
    /// Where Open... goes once [`Ui::fetch_request`] is downloaded.
    pending_open: Option<Vec<String>>,
    /// A download Open... needs.
    pub fetch_request: Option<&'static str>,
    /// What Open... found to start.
    launch: Option<EmuFile>,
    /// What the message's button imports.
    import_kind: RomKind,
    /// The emulator's page shows why a load failed.
    pub load_failed: bool,
    /// The error text scrolls with the emulator's page.
    error_on_page: bool,
    /// The settings page, scrolled in over the picker.
    settings: Pager,
    pan_settings: bool,
    /// New Releases is reloaded once the settings page is gone.
    new_releases_dirty: bool,
    /// The day the downloaded databases last changed; None where they are
    /// not downloaded, which hides Update databases.
    pub db_updated: Option<Option<String>>,
    pub db_updating: bool,
    pub db_update_requested: bool,
    /// What the setup picker shows, while that is open. In VR it has the room.
    pub setup: Option<Setup>,
    /// The page that connects a terminal, while that is open.
    #[cfg(feature = "quest")]
    ssh: Option<ssh::Form>,
    #[cfg(feature = "quest")]
    pub ssh_request: Option<SshRequest>,
    /// There is a terminal.
    #[cfg(feature = "quest")]
    pub ssh_open: bool,
    /// The page that makes or changes a box or a holder, while that is open.
    #[cfg(feature = "quest")]
    create: Option<create::Form>,
    /// What it was left with, and the directory of the one to change.
    #[cfg(feature = "quest")]
    pub designed: Option<(Option<std::path::PathBuf>, crate::documents::library::Design)>,
}

/// The pages of [`Ui::lists`].
const LEFT: Page = Page::Picker;
const RIGHT: Page = Page::Emulator;
/// The page of [`Ui::settings`] with the settings in view.
const SETTINGS: Page = Page::Emulator;

/// How much of the UI the setup picker takes, from the top, in points.
pub const SETUP_HEIGHT: f32 = 160.0;

const BRIGHTNESS_STEP: i32 = 10;
const MAX_BRIGHTNESS: i32 = 150;

fn boxed(text: egui::RichText, min_size: egui::Vec2) -> egui::Button<'static> {
    egui::Button::new(text)
        .fill(egui::Color32::BLACK)
        .stroke(egui::Stroke::new(2.0, egui::Color32::WHITE))
        .corner_radius(6.0)
        .min_size(min_size)
}

/// A settings row with a button. Whether it was clicked.
fn button_row(ui: &mut egui::Ui, title: &str, sub: &str, enabled: bool) -> bool {
    let theme = retro_ui::theme::theme(ui.ctx());
    let colors = &theme.picker;
    let size = egui::vec2(ui.available_width(), SETTINGS_ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let row = egui::UiBuilder::new().max_rect(rect).layout(layout);
    ui.scope_builder(row, |ui| {
        let text = |text: &str, size: f32| {
            egui::RichText::new(text).font(retro_ui::picker_font(ui.ctx(), size))
        };
        let title = text(title, SETTINGS_ROW_SIZE).color(colors.text);
        let sub = text(sub, SETTINGS_SUB_SIZE).color(colors.info);
        let button = boxed(title, egui::vec2(0.0, SETTINGS_ROW_SIZE * 1.8));
        let clicked = ui.add_enabled(enabled, button).clicked();
        ui.add_space(12.0);
        ui.label(sub);
        clicked
    })
    .inner
}

/// A settings row with a button for each way to step the value: -1, 0 or 1.
#[cfg_attr(not(feature = "quest"), allow(dead_code))]
fn step_row(
    ui: &mut egui::Ui,
    signs: [&str; 2],
    title: String,
    sub: &str,
    text: egui::Color32,
    info: egui::Color32,
) -> i32 {
    let mut stepped = 0;
    let size = egui::vec2(ui.available_width(), SETTINGS_ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let font = retro_ui::picker_font(ui.ctx(), SETTINGS_ROW_SIZE);
    let sub_font = retro_ui::picker_font(ui.ctx(), SETTINGS_SUB_SIZE);
    let label = |s: String| egui::RichText::new(s).font(font.clone()).color(text);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(layout), |ui| {
        let button = egui::Vec2::splat(SETTINGS_ROW_SIZE * 1.8);
        let mut step = |ui: &mut egui::Ui, sign: &str, by: i32| {
            if ui.add(boxed(label(sign.into()), button)).clicked() {
                stepped = by;
            }
        };
        step(ui, signs[0], -1);
        step(ui, signs[1], 1);
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(label(title));
            ui.label(egui::RichText::new(sub).font(sub_font).color(info));
        });
    });
    stepped
}

#[cfg_attr(not(feature = "quest"), allow(dead_code))]
fn brightness_row(
    ui: &mut egui::Ui,
    value: &mut i32,
    text: egui::Color32,
    info: egui::Color32,
) {
    let title = format!("Room Brightness {value}%");
    let sub = "Light on the monitor in mixed reality";
    let by = step_row(ui, ["-", "+"], title, sub, text, info);
    *value = (*value + by * BRIGHTNESS_STEP).clamp(0, MAX_BRIGHTNESS);
}

/// How VR is drawn, and what that costs.
#[cfg_attr(not(feature = "quest"), allow(dead_code))]
fn render_rows(
    ui: &mut egui::Ui,
    stats: &str,
    resolution: &mut i32,
    msaa: &mut i32,
    shader: &mut crate::settings::Shader,
    refresh_rate: &mut i32,
) {
    use crate::settings::{MSAA, REFRESH_RATES, RESOLUTIONS, Shader, step};
    let theme = retro_ui::theme::theme(ui.ctx());
    let (text, info) = (theme.picker.text, theme.picker.info);
    let mut row = |title: String, sub: &str| step_row(ui, ["<", ">"], title, sub, text, info);
    let title = format!("Resolution {resolution}%");
    let by = row(title, if stats.is_empty() { "Of what the headset recommends" } else { stats });
    *resolution = step(&RESOLUTIONS, *resolution, by);
    let title = match *msaa {
        1 => "MSAA Off".to_owned(),
        samples => format!("MSAA {samples}x"),
    };
    let by = row(title, "Smooth edges");
    *msaa = step(&MSAA, *msaa, by);
    let by = row(format!("Shader {}", shader.name()), "Cheap has no highlights and no relief");
    *shader = step(&Shader::ALL, *shader, by);
    let title = match *refresh_rate {
        0 => "Refresh Rate Auto".to_owned(),
        rate => format!("Refresh Rate {rate} Hz"),
    };
    let by = row(title, "Auto fits what is running");
    *refresh_rate = step(&REFRESH_RATES, *refresh_rate, by);
}

fn open_list(picker: &mut Picker<EmuFile>, list: navigator::ShowList) {
    picker.open(
        list.id,
        list.source,
        Some(&list.prompt),
        list.selected,
        &list.title,
        list.title_select,
        true,
    );
    picker.set_scroll(list.scroll);
}

impl Ui {
    pub fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.input_options.max_click_duration = 0.4);
        retro_ui::apply_style(&ctx, FONT.to_vec());
        let mut theme = retro_ui::Theme::DEFAULT;
        theme.picker.hide_list_border = true;
        retro_ui::set_theme(&ctx, theme);
        let mut picker = Picker::default();
        let mut other = Picker::with_id("other");
        for picker in [&mut picker, &mut other] {
            picker.right_icons = false;
            picker.compact = true;
            picker.phone = true;
            picker.settings_button = true;
        }
        navigator::picker_sources::SHOW_URL.store(false, std::sync::atomic::Ordering::Relaxed);
        Self {
            ctx,
            picker,
            other,
            other_pos: -1,
            shown_pos: -1,
            lists: Pager::new(),
            pan_lists: false,
            pager: Pager::new(),
            one_page: false,
            emulator_keys: false,
            hud: {
                let mut hud = Hud::scaled(HUD_SCALE);
                hud.error_scale = 2.0;
                hud.error_color = Some(ERROR_COLOR);
                hud
            },
            navigator: Navigator::new(),
            start: Instant::now(),
            soft_keyboard: false,
            render_stats: String::new(),
            touch_input: false,
            keys_open: false,
            bar_top: None,
            key_held: None,
            key_rects: Vec::new(),
            paused: false,
            amiga: false,
            dos: false,
            spectrum: false,
            atari_xl: false,
            shuffle_requested: false,
            info_text: String::new(),
            info_shown: false,
            favorites: None,
            created: None,
            playing: None,
            message: MessageBox::default(),
            menu: PopupMenu::default(),
            menu_target: None,
            menu_actions: vec![],
            pending_open: None,
            fetch_request: None,
            db_updated: None,
            db_updating: false,
            db_update_requested: false,
            setup: None,
            #[cfg(feature = "quest")]
            ssh: None,
            #[cfg(feature = "quest")]
            ssh_request: None,
            #[cfg(feature = "quest")]
            ssh_open: false,
            #[cfg(feature = "quest")]
            create: None,
            #[cfg(feature = "quest")]
            designed: None,
            launch: None,
            import_kind: RomKind::Kickstart,
            load_failed: false,
            error_on_page: false,
            settings: Pager::new(),
            pan_settings: false,
            new_releases_dirty: false,
        }
    }

    fn now(&self) -> f32 {
        self.start.elapsed().as_secs_f32()
    }

    /// Browse `files`, starting inside the database rather than at a root
    /// list with one row in it.
    pub fn set_db(&mut self, dbs: Vec<(String, &'static [EmuFile])>) -> anyhow::Result<()> {
        let name = dbs
            .first()
            .map(|(name, _)| name.clone())
            .unwrap_or_default();
        let several = dbs.len() > 1;
        crate::web::set_dbs(dbs.clone());
        let dbs: IndexMap<String, &'static [EmuFile]> = dbs.into_iter().collect();
        setup_phone(&mut self.navigator)?;
        setup_navigator(&dbs, &mut self.navigator, &retro_core::system_dir())?;
        self.navigator.show_import = cfg!(target_os = "android");
        self.navigator.add_local(&local_dir());
        let favorites = Playlists::load(&playlist_dir());
        self.navigator
            .add_playlist(FAVORITES, favorites.lists[0].files);
        self.favorites = Some(favorites);
        let root = self.navigator.go_root();
        if !several {
            root.enter(&[&name]);
        }
        self.status("");
        self.open();
        Ok(())
    }

    /// Show what is in the Local folder now.
    pub fn reload_local(&mut self) {
        self.navigator.add_local(&local_dir());
        if self.has_list() {
            self.refresh();
        }
    }

    /// Whether the picker is there to be scrolled in.
    pub fn has_list(&self) -> bool {
        self.picker.is_open()
    }

    /// Whether the picker has the input: scrolled in, or about to be.
    pub fn is_open(&self) -> bool {
        self.has_list() && self.pager.page() == Page::Picker
    }

    pub fn open(&mut self) {
        if self.refresh() {
            self.pager.go(Page::Picker, Instant::now());
        }
    }

    fn refresh(&mut self) -> bool {
        let Some(list) = self.navigator.current() else {
            return false;
        };
        self.show(list);
        true
    }

    pub fn has_message(&self) -> bool {
        self.message.is_open()
    }

    pub fn has_menu(&self) -> bool {
        self.menu.is_open()
    }

    pub fn close_menu(&mut self) {
        self.menu.close();
    }

    pub fn has_settings(&self) -> bool {
        self.settings.page() == SETTINGS
    }

    pub fn close_settings(&mut self) {
        self.settings.go(Page::Picker, Instant::now());
    }

    fn draw_settings(&mut self, ctx: &egui::Context, dx: f32) {
        let id = egui::Id::new("settings");
        ctx.set_transform_layer(
            egui::LayerId::new(egui::Order::Foreground, id),
            egui::emath::TSTransform::from_translation(egui::vec2(dx, 0.0)),
        );
        let font = retro_ui::picker_font(ctx, SETTINGS_TEXT_SIZE);
        let theme = retro_ui::theme::theme(ctx);
        let rect = ctx.content_rect();
        let old = crate::settings::get();
        let mut new = old;
        egui::Area::new(id)
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(SETTINGS_FILL)
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.set_width(rect.width() - 32.0);
                        ui.set_min_height(rect.height() - 32.0);
                        let widgets = &mut ui.visuals_mut().widgets;
                        for w in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active]
                        {
                            w.bg_fill = egui::Color32::BLACK;
                            w.bg_stroke = egui::Stroke::new(2.0, egui::Color32::WHITE);
                            w.fg_stroke = egui::Stroke::new(3.0, egui::Color32::WHITE);
                        }
                        let spacing = ui.spacing_mut();
                        spacing.icon_width = SETTINGS_ROW_SIZE;
                        spacing.icon_width_inner = SETTINGS_ROW_SIZE * 0.6;
                        spacing.item_spacing.y = 0.0;
                        // The whole row is the target, drawn widgets included.
                        let row =
                            |ui: &mut egui::Ui, id: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
                                let size = egui::vec2(ui.available_width(), SETTINGS_ROW_HEIGHT);
                                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                                let layout = egui::Layout::left_to_right(egui::Align::Center);
                                ui.scope_builder(
                                    egui::UiBuilder::new().max_rect(rect).layout(layout),
                                    add,
                                );
                                ui.interact(rect, ui.id().with(id), egui::Sense::click())
                                    .clicked()
                            };
                        let back = row(ui, "back", &mut |ui| {
                            ui.label(
                                egui::RichText::new(format!("{BACK_ARROW}  Settings"))
                                    .font(font.clone()),
                            );
                        });
                        if back {
                            self.close_settings();
                        }
                        let mut rows = vec![
                            (
                                &mut new.hide_ai,
                                "Hide AI",
                                "New releases with AI content will not be shown",
                            ),
                            (
                                &mut new.autoplay,
                                "Autoplay",
                                "Go to next demo on song end or silence",
                            ),
                            (&mut new.crt, "CRT Filter", "Use Lottes CRT shader"),
                            (&mut new.fast_load, "Fast Load", "Use Retro Replay for loading"),
                            (&mut new.disk_sound, "Disk Sound", "Emulate disk loading sounds"),
                        ];
                        if cfg!(feature = "quest") {
                            rows.push((
                                &mut new.black_frames,
                                "Black Frame Insertion",
                                "Sharper motion at 100 and 120 Hz, but darker",
                            ));
                            rows.push((
                                &mut new.bright,
                                "Brighter Picture",
                                "Makes up for black frames, needs the CRT Filter",
                            ));
                            rows.push((
                                &mut new.mixed_reality,
                                "Mixed Reality",
                                "Show the monitor in your own room",
                            ));
                            rows.push((
                                &mut new.hand_tracking,
                                "Hand Tracking",
                                "Touch the phone and the keyboard with a finger",
                            ));
                            rows.push((
                                &mut new.spatial_audio,
                                "3D Audio",
                                "The sound comes from the monitor",
                            ));
                            rows.push((
                                &mut new.fine_shadows,
                                "Fine Shadows",
                                "Smoother edges of the shadows on the desk",
                            ));
                        }
                        let list = egui::ScrollArea::vertical()
                            .max_height(rect.height() - 32.0 - SETTINGS_ROW_HEIGHT)
                            .auto_shrink(false);
                        list.show(ui, |ui| {
                            for (value, label, sub) in rows {
                                let mut shown = *value;
                                if row(ui, label, &mut |ui| {
                                    ui.checkbox(&mut shown, "");
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new(label)
                                                .font(retro_ui::picker_font(ui.ctx(), SETTINGS_ROW_SIZE))
                                                .color(theme.picker.text),
                                        );
                                        ui.label(
                                            egui::RichText::new(sub)
                                                .font(retro_ui::picker_font(ui.ctx(), SETTINGS_SUB_SIZE))
                                                .color(theme.picker.info),
                                        );
                                    });
                                }) {
                                    *value = !*value;
                                }
                            }
                            if cfg!(feature = "quest") {
                                brightness_row(
                                    ui,
                                    &mut new.room_brightness,
                                    theme.picker.text,
                                    theme.picker.info,
                                );
                                if button_row(ui, "Change monitor", new.monitor.name(), true) {
                                    self.setup = Some(Setup::Monitor(new.monitor));
                                }
                                if button_row(ui, "Change setup", new.keyboard.name(), true) {
                                    self.setup = Some(Setup::Keyboard(new.keyboard));
                                }
                                let by = step_row(
                                    ui,
                                    ["<", ">"],
                                    new.location.name().into(),
                                    "Where you sit without Mixed Reality",
                                    theme.picker.text,
                                    theme.picker.info,
                                );
                                new.location = new.location.step(by);
                                render_rows(
                                    ui,
                                    &self.render_stats,
                                    &mut new.resolution,
                                    &mut new.msaa,
                                    &mut new.shader,
                                    &mut new.refresh_rate,
                                );
                            }
                            #[cfg(feature = "quest")]
                            if self.ssh_open {
                                if button_row(ui, "Disconnect", "Close the terminal", true) {
                                    self.ssh_request = Some(SshRequest::Disconnect);
                                }
                            } else if button_row(ui, "Connect", "Open an ssh terminal", true) {
                                self.open_ssh();
                            }
                            if let Some(updated) = &self.db_updated {
                                let sub = match updated {
                                    _ if self.db_updating => "Updating...".to_owned(),
                                    Some(day) => format!("Last updated {day}"),
                                    None => "Not downloaded".to_owned(),
                                };
                                if button_row(ui, "Update databases", &sub, !self.db_updating) {
                                    self.db_update_requested = true;
                                }
                            }
                        });
                    });
            });
        if new != old {
            crate::settings::set(new);
        }
        if new.hide_ai != old.hide_ai {
            self.new_releases_dirty = true;
        }
    }

    /// The name of what is shown, the arrows to the others, and OK to have that one.
    fn draw_setup(&mut self, ctx: &egui::Context, shown: Setup) {
        self.key_rects.clear();
        let area = egui::Rect::from_min_size(
            ctx.content_rect().min,
            egui::vec2(ctx.content_rect().width(), SETUP_HEIGHT),
        );
        let text = |text: &str| {
            egui::RichText::new(text)
                .font(retro_ui::picker_font(ctx, SETTINGS_TEXT_SIZE))
                .color(egui::Color32::WHITE)
        };
        let side = egui::Vec2::splat(64.0);
        let row = area.shrink(8.0).with_max_y(area.min.y + 8.0 + side.y);
        let left = egui::Rect::from_min_size(row.min, side);
        let right = egui::Rect::from_min_size(row.right_top() - egui::vec2(side.x, 0.0), side);
        let ok = egui::vec2(140.0, side.y);
        let ok = egui::Rect::from_min_size(egui::pos2(row.center().x - ok.x / 2.0, row.max.y + 8.0), ok);
        egui::Area::new(egui::Id::new("setup"))
            .order(egui::Order::Foreground)
            .fixed_pos(area.min)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.allocate_rect(area, egui::Sense::hover());
                let place = row.shrink2(egui::vec2(side.x + 8.0, 0.0));
                let name = |size| {
                    let font = retro_ui::picker_font(ctx, size);
                    ui.painter().layout_no_wrap(shown.name().into(), font, egui::Color32::WHITE)
                };
                let width = name(SETTINGS_TEXT_SIZE).size().x;
                let name = name(SETTINGS_TEXT_SIZE * (place.width() / width).min(1.0));
                ui.put(place, egui::Label::new(name).selectable(false));
                for (rect, sign, by) in [(left, "<", -1), (right, ">", 1)] {
                    if ui.put(rect, boxed(text(sign), side)).clicked() {
                        self.setup = Some(shown.step(by));
                    }
                }
                if ui.put(ok, boxed(text("OK"), ok.size())).clicked() {
                    let mut settings = crate::settings::get();
                    match shown {
                        Setup::Monitor(monitor) => settings.monitor = monitor,
                        Setup::Keyboard(keyboard) => settings.keyboard = keyboard,
                    }
                    crate::settings::set(settings);
                    self.setup = None;
                }
            });
    }

    /// Open the menu of a long pressed row, if there is anything to do with it.
    fn open_menu(&mut self, ctx: &egui::Context, item: usize, file: EmuFile) {
        let list = match self.navigator.current_path() {
            [list] => list.clone(),
            _ => String::new(),
        };
        let mut actions = vec![MenuAction::Open];
        if self
            .favorites
            .as_ref()
            .is_some_and(|f| !f.is_favorite(&file))
        {
            actions.push(MenuAction::AddFavorite);
        }
        if !file.get_meta("release_url").is_empty() {
            actions.push(MenuAction::Webpage);
        }
        if list == FAVORITES || list == LOCAL {
            actions.push(MenuAction::Delete);
        }
        if self.one_page {
            actions.push(MenuAction::Create);
        }
        if actions.is_empty() {
            return;
        }
        actions.push(MenuAction::Cancel);
        let rows = actions.iter().map(|a| a.label().into()).collect();
        self.menu_target = Some((list, item, file));
        self.menu_actions = actions;
        let pos = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default();
        self.menu.open(pos, rows);
    }

    /// Go to `path`, or start what is there, through [`Navigator::open`].
    fn open_path(&mut self, path: Vec<String>) {
        match self.navigator.open(path.clone()) {
            OpenStep::Shown => self.show_changed(),
            OpenStep::Fetch(url) => {
                self.pending_open = Some(path);
                self.fetch_request = Some(url);
            }
            OpenStep::Launch(file) => {
                self.soft_keyboard = false;
                self.launch = Some(file);
            }
            OpenStep::Nothing => {}
        }
    }

    /// The download Open... asked for is in, or failed.
    pub fn fetched(&mut self, result: anyhow::Result<()>) {
        let Some(path) = self.pending_open.take() else {
            return;
        };
        match result {
            Ok(()) => self.open_path(path),
            Err(e) => self.error(&format!("{e:#}")),
        }
    }

    fn add_favorite(&mut self, file: &EmuFile) {
        let Some(favorites) = self.favorites.as_mut() else {
            return;
        };
        if !favorites.is_favorite(file) {
            favorites.toggle(0, file, "");
            self.navigator
                .add_playlist(FAVORITES, favorites.lists[0].files);
        }
    }

    /// Take `file` out of the favorites, or delete it from the Local folder.
    fn delete(&mut self, list: &str, file: &EmuFile) {
        if list == LOCAL {
            let FileSource::Path(path) = &file.path else {
                return;
            };
            if let Err(e) = std::fs::remove_file(path) {
                self.error(&format!("Could not delete {}: {e}", path.display()));
            }
            self.reload_local();
        } else if let Some(favorites) = self.favorites.as_mut()
            && favorites.is_favorite(file)
        {
            favorites.toggle(0, file, "");
            self.navigator
                .add_playlist(FAVORITES, favorites.lists[0].files);
            self.refresh();
        }
    }

    /// 0 with the picker scrolled in, 1 with it scrolled out.
    pub fn scroll_pos(&self) -> f32 {
        self.pager.pos().clamp(0.0, 1.0)
    }

    /// How far the emulator's page is from filling the screen, in pages:
    /// right of it, or left with the next-demo strip in view.
    pub fn emulator_pos(&self) -> f32 {
        1.0 - self.pager.pos()
    }

    /// How far the next-demo strip is scrolled in, in pages.
    pub fn next_pos(&self) -> f32 {
        (self.pager.pos() - 1.0).max(0.0)
    }

    /// Make the next-demo and quit strips `width` pages wide.
    pub fn set_next_width(&mut self, width: f32) {
        self.pager.next_width = width;
    }

    /// Whether letting go of the pan plays the next demo.
    pub fn next_armed(&self) -> bool {
        self.pager.armed()
    }

    /// Whether letting go of the pan quits.
    pub fn quit_armed(&self) -> bool {
        self.pager.quit_armed()
    }

    pub fn scrolling(&self) -> bool {
        self.pager.moving() || self.lists.moving() || self.settings.moving()
    }

    /// A drag began towards `dx`; `running`: there is an emulator page.
    /// Whether there is anything that way.
    pub fn pan_start(&mut self, dx: f64, running: bool) -> bool {
        if self.setup.is_some() {
            return false;
        }
        let now = Instant::now();
        let on_picker = self.is_open() && self.pager.tick(now) <= 0.0;
        self.pan_settings = on_picker && self.settings.tick(now) > 0.0;
        if self.pan_settings {
            self.settings.grab(now, false);
            return true;
        }
        self.pan_lists = on_picker && (!self.lists.resting() || self.peek(dx));
        if self.pan_lists {
            self.lists.grab(now, false);
            return true;
        }
        if on_picker && dx > 0.0 {
            self.pager.grab_quit(now);
            return true;
        }
        if on_picker && (!running || self.one_page) {
            return false;
        }
        if !self.is_open() {
            self.refresh();
        }
        let launch = self.navigator.current_launch.as_ref();
        let next = launch.is_some_and(|l| l.has(1));
        self.pager.grab(now, next);
        true
    }

    /// Put the list a drag towards `dx` uncovers beside the current one.
    fn peek(&mut self, dx: f64) -> bool {
        let (d, page) = if dx > 0.0 { (-1, RIGHT) } else { (1, LEFT) };
        let Some(list) = self.navigator.peek(d) else {
            return false;
        };
        open_list(&mut self.other, list);
        self.other.passive = true;
        self.other_pos = self.navigator.pos + d;
        self.lists.jump(page);
        true
    }

    /// Make the list beside the current one the current one.
    fn swap_lists(&mut self) {
        std::mem::swap(&mut self.picker, &mut self.other);
        self.picker.passive = false;
        self.other.passive = true;
        std::mem::swap(&mut self.shown_pos, &mut self.other_pos);
    }

    pub fn pan(&mut self, dx: f64, width: f64) {
        let pager = if self.pan_settings {
            &mut self.settings
        } else if self.pan_lists {
            &mut self.lists
        } else {
            &mut self.pager
        };
        pager.drag(dx as f32, width as f32, Instant::now());
    }

    pub fn pan_end(&mut self) {
        if std::mem::take(&mut self.pan_settings) {
            self.settings.release(Instant::now());
            return;
        }
        if std::mem::take(&mut self.pan_lists) {
            let page = self.lists.page();
            self.lists.release(Instant::now());
            if self.lists.page() != page {
                self.swap_lists();
                self.navigator.pos = self.shown_pos;
                if let Some(list) = self.navigator.take_show() {
                    self.show(list);
                }
            }
            return;
        }
        self.pager.release(Instant::now());
        if !self.is_open() {
            self.soft_keyboard = false;
        }
    }

    pub fn goto(&mut self, path: Vec<String>) {
        self.navigator.goto_path(path);
        self.show_changed();
    }

    pub fn close(&mut self) {
        if self.one_page {
            return;
        }
        self.soft_keyboard = false;
        self.pager.go(Page::Emulator, Instant::now());
    }

    pub fn back(&mut self) {
        self.navigator.back();
        self.show_changed();
    }

    pub fn forward(&mut self) {
        self.navigator.forward();
        self.show_changed();
    }

    /// Shuffle the open list and return its first entry, now launched.
    pub fn shuffle(&mut self) -> Option<EmuFile> {
        let (file, _) = self.navigator.shuffle()?;
        Some(file)
    }

    /// The release `d` steps from the playing one in the list it was picked from.
    pub fn step(&mut self, d: isize) -> Option<EmuFile> {
        let (file, _) = self.navigator.current_launch.as_mut()?.step(d, false)?;
        Some(file)
    }

    /// Add the playing release to the favorites, or take it out.
    pub fn toggle_favorite(&mut self) {
        let (Some(favorites), Some(file)) = (self.favorites.as_mut(), self.playing.as_ref()) else {
            return;
        };
        favorites.toggle(0, file, "");
        self.navigator
            .add_playlist(FAVORITES, favorites.lists[0].files);
    }

    fn is_favorite(&self) -> bool {
        let (Some(favorites), Some(file)) = (&self.favorites, &self.playing) else {
            return false;
        };
        favorites.is_favorite(file)
    }

    pub fn status(&mut self, text: &str) {
        self.status_for(text, FOREVER);
    }

    /// What is playing, in place of the status, shown for `INFO_TIME`.
    pub fn info(&mut self, text: &str) {
        self.info_text = text.to_owned();
        self.status("");
        self.info_shown = false;
        self.hud_text(HudLocation::InfoText, text, INFO_TIME);
    }

    /// Shows the info text while the key bar is.
    fn set_info(&mut self, show: bool) {
        self.info_shown = show;
        let text = if show {
            self.info_text.clone()
        } else {
            String::new()
        };
        self.hud_text(HudLocation::InfoText, &text, FOREVER);
    }

    pub fn status_for(&mut self, text: &str, time: Duration) {
        self.hud_text(HudLocation::BottomLeft, text, time);
    }

    pub fn message(&mut self, text: impl Into<String>) {
        self.message.open(text);
    }

    /// A message with a button for importing `kind`.
    pub fn message_import(&mut self, text: impl Into<String>, kind: RomKind) {
        self.import_kind = kind;
        self.message
            .open_with(text, format!("Import {}...", kind.name()));
    }

    /// Whether input goes to egui.
    pub fn takes_input(&self) -> bool {
        (self.is_open() && !self.emulator_keys) || self.has_message()
    }

    /// Show a failed load on the emulator's page, until the next load.
    pub fn load_error(&mut self, text: &str) {
        self.info("");
        if self.one_page {
            self.emulator_keys = false;
            self.error(text);
            return;
        }
        self.load_failed = true;
        self.error_on_page = true;
        self.hud_text(HudLocation::Error, text, FOREVER);
    }

    pub fn clear_load_error(&mut self) {
        if std::mem::take(&mut self.load_failed) {
            self.hud_text(HudLocation::Error, "", Duration::ZERO);
        }
    }

    pub fn error(&mut self, text: &str) {
        self.status("");
        self.error_on_page = false;
        self.hud_text(HudLocation::Error, text, Duration::from_secs(8));
    }

    fn hud_text(&mut self, loc: HudLocation, text: &str, time: Duration) {
        let now = self.now();
        self.hud.set_text(loc, text, now, Duration::ZERO, time);
    }

    fn bar_visible(&self) -> bool {
        self.one_page || (self.keys_open && !self.is_open())
    }

    fn show(&mut self, list: navigator::ShowList) {
        self.soft_keyboard = false;
        self.shown_pos = self.navigator.pos;
        open_list(&mut self.picker, list);
    }

    fn show_changed(&mut self) {
        if let Some(list) = self.navigator.take_show() {
            let now = Instant::now();
            let (from, to) = (self.shown_pos, self.navigator.pos);
            let in_view = self.has_list() && self.pager.pos() < 1.0;
            if from == to || !in_view || from >= self.navigator.stack.len() as isize {
                self.lists.jump(LEFT);
                self.show(list);
            } else {
                self.swap_lists();
                self.show(list);
                let (old, new) = if to > from {
                    (LEFT, RIGHT)
                } else {
                    (RIGHT, LEFT)
                };
                self.lists.jump(old);
                self.lists.go(new, now);
            }
            self.pager.go(Page::Picker, Instant::now());
        }
    }

    /// The key bar button at a physical position.
    pub fn key_at(&self, x: f64, y: f64) -> Option<Button> {
        if !self.bar_visible() || self.setup.is_some() {
            return None;
        }
        let scale = self.ctx.pixels_per_point();
        let pos = egui::pos2(x as f32 / scale, y as f32 / scale);
        let gap = self.ctx.global_style().spacing.item_spacing.x / 2.0;
        self.key_rects
            .iter()
            .find(|(_, r)| r.expand(gap).contains(pos))
            .map(|&(b, _)| b)
    }

    fn draw_keys(&mut self, ctx: &egui::Context) {
        self.key_rects.clear();
        let gap = ctx.global_style().spacing.item_spacing.x;
        let order = if self.one_page {
            egui::Order::Tooltip
        } else {
            egui::Order::Middle
        };
        let area = egui::Area::new(egui::Id::new("key_bar")).order(order);
        let area = match self.bar_top {
            _ if self.one_page => area
                .pivot(egui::Align2::CENTER_BOTTOM)
                .constrain_to(ctx.viewport_rect())
                .fixed_pos(ctx.viewport_rect().center_bottom() - egui::vec2(0.0, gap)),
            Some(top) => area
                .pivot(egui::Align2::CENTER_TOP)
                .fixed_pos(egui::pos2(ctx.content_rect().center().x, top + gap)),
            None => area.anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -gap)),
        };
        area.show(ctx, |ui| {
            let rows = match () {
                _ if self.amiga => AMIGA_ROWS,
                _ if self.dos => DOS_ROWS,
                _ if self.spectrum => SPECTRUM_ROWS,
                _ if self.atari_xl => ATARI_XL_ROWS,
                _ => ROWS,
            };
            let rows = if self.one_page { &rows[1..] } else { &rows[..] };
            for row in rows {
                let width = ctx.content_rect().width() / row.len() as f32 - gap;
                let size = egui::vec2(width, KEY_SIZE * 2.0);
                ui.horizontal(|ui| {
                    for &button in *row {
                        let mut text = egui::RichText::new(button.label(self.paused, self.amiga))
                            .font(retro_ui::picker_font(ctx, KEY_SIZE));
                        if button == Button::Back {
                            text = text.color(BACK_COLOR);
                        } else if button == Button::Csdb {
                            text = text.color(WEB_COLOR);
                        }
                        let widget = egui::Button::new(text)
                            .selected(
                                self.key_held == Some(button)
                                    || (button == Button::InputLock && self.touch_input),
                            )
                            .min_size(size);
                        self.key_rects.push((button, ui.add(widget).rect));
                    }
                });
            }
        });
    }

    /// The favorite toggle, left of the `info` text.
    fn draw_heart(&mut self, ctx: &egui::Context, info: egui::Rect) {
        let theme = retro_ui::theme(ctx);
        let (glyph, color) = if self.is_favorite() {
            (HEART, theme.hud.favorite)
        } else {
            (HEART_OUTLINE, theme.hud.text)
        };
        let size = retro_ui::HEADING_SIZE * HUD_SCALE * HEART_SCALE;
        let pos = info.left_center() - egui::vec2(size * 0.3, 0.0);
        let font = retro_ui::picker_font(ctx, size);
        // Painted from an Area: a bare layer painter's layer is not drawn.
        let rect = egui::Area::new(egui::Id::new("favorite"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::Pos2::ZERO)
            .show(ctx, |ui| {
                ui.painter()
                    .text(pos, egui::Align2::RIGHT_CENTER, glyph, font, color)
            })
            .inner;
        self.key_rects
            .push((Button::Favorite, rect.expand(size * 0.5)));
    }

    /// The next-demo strip coming in from the right, or the quit strip from
    /// the left.
    fn draw_strip(&self, ctx: &egui::Context) {
        let screen = ctx.viewport_rect();
        let (pos, half) = (self.pager.pos(), self.pager.next_width / 2.0);
        let (x, icon, armed, color) = if pos < 0.0 {
            (-pos - half, POWER, self.quit_armed(), QUIT_COLOR)
        } else {
            (
                1.0 - self.next_pos() + half,
                ARROW,
                self.next_armed(),
                BACK_COLOR,
            )
        };
        let pos = egui::pos2(screen.min.x + x * screen.width(), screen.center().y);
        let color = if armed {
            color
        } else {
            retro_ui::theme(ctx).hud.text.gamma_multiply(0.4)
        };
        let font = retro_ui::picker_font(ctx, STRIP_ICON_SIZE);
        egui::Area::new(egui::Id::new("strip"))
            .fixed_pos(egui::Pos2::ZERO)
            .constrain(false)
            .interactable(false)
            .show(ctx, |ui| {
                let align = egui::Align2::CENTER_CENTER;
                let painter = ui.painter().with_clip_rect(screen);
                painter.text(pos, align, icon, font, color)
            });
    }

    /// Height of the key bar, in points, while it is open.
    pub fn key_bar_height(&self) -> f32 {
        if !self.bar_visible() {
            return 0.0;
        }
        let gap = self.ctx.global_style().spacing.item_spacing.x;
        let rect = self
            .key_rects
            .iter()
            .filter(|(b, _)| *b != Button::Favorite)
            .fold(egui::Rect::NOTHING, |a, (_, r)| a.union(*r));
        if rect.is_positive() {
            rect.height() + gap
        } else {
            0.0
        }
    }

    /// Draw one frame, and return the release the user picked.
    pub fn draw(&mut self, ctx: &egui::Context) -> Option<EmuFile> {
        let picked = self.draw_frame(ctx);
        picked.or_else(|| self.launch.take())
    }

    fn draw_frame(&mut self, ctx: &egui::Context) -> Option<EmuFile> {
        let pos = self.pager.tick(Instant::now());
        let lists_pos = self.lists.tick(Instant::now());
        let settings_pos = self.settings.tick(Instant::now());
        if settings_pos <= 0.0 && !self.pan_settings && self.new_releases_dirty {
            self.new_releases_dirty = false;
            self.navigator.reload(&["CSDb", "New Releases"]);
            if self.has_list() {
                self.refresh();
            }
        }
        if let Some(shown) = self.setup {
            self.draw_setup(ctx, shown);
            return None;
        }
        #[cfg(feature = "quest")]
        if self.has_ssh() {
            self.draw_ssh(ctx);
            return None;
        }
        #[cfg(feature = "quest")]
        if self.has_create() {
            self.draw_create(ctx);
            return None;
        }
        let margin = INFO_MARGIN / ctx.pixels_per_point();
        let place = ctx.viewport_rect();
        let place = place
            .with_max_x(place.max.x - margin)
            .with_min_y(ctx.content_rect().min.y + margin);
        self.hud.info_place = Some((place, egui::Align2::RIGHT_TOP));
        let show = self.bar_visible();
        let show_info = show && !self.touch_input && !self.one_page;
        if show_info != self.info_shown {
            self.set_info(show_info);
        }
        if self.message.show(ctx) {
            #[cfg(target_os = "android")]
            crate::roms::pick(crate::roms::Pick::Roms(self.import_kind));
        }
        if let Some(row) = self.menu.show(ctx)
            && let Some((list, item, file)) = self.menu_target.take()
        {
            match self.menu_actions.get(row) {
                Some(MenuAction::Open) => {
                    let mut path = self.navigator.current_path().to_vec();
                    path.push(item.to_string());
                    self.open_path(path);
                }
                Some(MenuAction::AddFavorite) => self.add_favorite(&file),
                Some(MenuAction::Webpage) => crate::web::open_release(
                    file.get_meta("release_url"),
                    file.get_meta("id"),
                    file.get_meta("release_css"),
                ),
                Some(MenuAction::Delete) => self.delete(&list, &file),
                Some(MenuAction::Create) => self.created = Some(file),
                _ => {}
            }
        }
        let error_dx = match self.error_on_page {
            true => (self.emulator_pos() * ctx.viewport_rect().width()).round(),
            false => 0.0,
        };
        ctx.set_transform_layer(
            Hud::error_layer(),
            egui::emath::TSTransform::from_translation(egui::vec2(error_dx, 0.0)),
        );
        let info_rect = self.hud.show(ctx, self.now(), bytes_in_progress(), None);
        if show {
            self.draw_keys(ctx);
            if !self.one_page
                && let Some(info) = info_rect
                && self.playing.is_some()
            {
                self.draw_heart(ctx, info);
            }
        }
        if !(0.0..=1.0).contains(&pos) {
            self.draw_strip(ctx);
        }
        if !self.has_list() || pos >= 1.0 {
            return None;
        }
        // Whole pixels keep the text sharp.
        let ppp = ctx.pixels_per_point();
        let width = ctx.viewport_rect().width();
        let pixels = |pages: f32| (pages * width * ppp).round() / ppp;
        for picker in [&self.picker, &self.other] {
            ctx.set_transform_layer(
                picker.layer_id(),
                egui::emath::TSTransform::from_translation(egui::vec2(
                    pixels(-pos - settings_pos),
                    0.0,
                )),
            );
        }
        let (left, right) = match self.lists.page() {
            LEFT => (&mut self.picker, &mut self.other),
            RIGHT => (&mut self.other, &mut self.picker),
        };
        left.list_dx = pixels(-lists_pos);
        right.list_dx = pixels(1.0 - lists_pos);
        if self.lists.resting() {
            self.other.show_list = false;
        }
        if let Some(list) = self.navigator.current()
            && let Some(query) = self.picker.query(list.id)
        {
            let (query, selected) = (query.to_owned(), self.picker.selected_item(list.id));
            self.navigator.remember_state(&query, selected);
            self.navigator.remember_scroll(self.picker.scroll());
        }
        let open = self.is_open();
        if let Some(click) = self.picker.take_title_click()
            && open
        {
            match click {
                TitleClick::Depth(depth) => self.navigator.to_depth(depth),
                TitleClick::Back => self.navigator.back(),
                TitleClick::Forward => self.navigator.forward(),
                TitleClick::Settings => {
                    self.settings.go(SETTINGS, Instant::now());
                    return None;
                }
            };
            self.show_changed();
        }
        if settings_pos > 0.0 {
            self.draw_settings(ctx, pixels(1.0 - settings_pos - pos));
            if settings_pos >= 1.0 {
                return None;
            }
        }
        let picked = self.picker.show(ctx, |_, _, _| vec![]);
        if !self.lists.resting() {
            self.other.show(ctx, |_, _, _| vec![]);
        }
        if let Some(order) = self.picker.take_order_click()
            && open
        {
            if order == SortOrder::Shuffle {
                self.shuffle_requested = true;
            } else {
                self.navigator.sort(order);
                self.refresh();
            }
        }
        let menu_request = self.picker.take_menu_request();
        if open
            && let Some(row) = menu_request
            && let Some(file) = row.data
        {
            self.open_menu(ctx, row.item, file);
        }
        if !open {
            self.picker.take_query_click();
            return None;
        }
        if self.picker.take_query_click() {
            self.soft_keyboard = true;
        } else if ctx.input(|i| i.pointer.any_click()) {
            self.soft_keyboard = false;
        }
        let picked = picked?;
        match picked.data {
            Some(file) => {
                self.navigator.launch(picked.item);
                self.soft_keyboard = false;
                Some(file)
            }
            None if self.navigator.at_root() && picked.text == IMPORT => {
                #[cfg(target_os = "android")]
                crate::roms::pick(crate::roms::Pick::Local);
                None
            }
            None => {
                let mut path = self.navigator.current_path().to_vec();
                path.push(picked.text);
                self.open_path(path);
                None
            }
        }
    }
}

/// Where the favorites are kept: the app's data dir on a phone, demarc's
/// playlists elsewhere.
static LOCAL_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

#[cfg(any(target_os = "android", all(test, feature = "quest")))]
pub fn set_local_dir(dir: std::path::PathBuf) {
    let _ = LOCAL_DIR.set(dir);
}

pub fn local_dir() -> std::path::PathBuf {
    LOCAL_DIR
        .get()
        .cloned()
        .unwrap_or_else(database::playlists::local_dir)
}

/// Where the terminal's key and known hosts are.
#[cfg(feature = "quest")]
pub fn ssh_dir() -> std::path::PathBuf {
    playlist_dir().with_file_name("ssh")
}

fn playlist_dir() -> std::path::PathBuf {
    if cfg!(any(target_os = "android", target_os = "ios")) {
        retro_core::system_dir().join("playlists")
    } else {
        database::playlists::default_dir()
    }
}

#[cfg(test)]
#[path = "tests/ui_tests.rs"]
mod tests;
