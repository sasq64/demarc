//! The egui side: the picker over the navigator tree, and the corner texts.

use std::time::{Duration, Instant};

use crate::FONT;
use crate::pager::{Page, Pager};
use crate::paths::{local_dir, playlist_dir};
use crate::platform::{KeyBar, Platform};
use crate::roms::RomKind;
use crate::settings::{Settings, Setup};
use database::emu_file::{EmuFile, FileSource, bytes_in_progress};
use database::playlists::Playlists;
use indexmap::IndexMap;
use navigator::{FAVORITES, IMPORT, LOCAL, Navigator, OpenStep, setup_navigator, setup_phone};
use retro_core::libretro;
use retro_ui::fuzzy_list::SortOrder;
use retro_ui::message_box::MessageBox;
use retro_ui::popup_menu::PopupMenu;
use retro_ui::{Hud, HudLocation, Picker, TitleClick};

mod key_bar;
mod menu;
mod settings;

pub use key_bar::*;
use menu::*;
pub use settings::*;

/// What the app is to do.
pub enum UiRequest {
    Play(EmuFile),
    /// Play the first of the list, shuffled by [`Ui::shuffle`].
    Shuffle,
    UpdateDbs,
    /// Download what Open... needs, for [`Ui::fetched`].
    Fetch(&'static str),
    /// Make floppies of it in the VR room.
    Create(EmuFile),
}

/// Pages and settings that the app adds.
pub trait Pages {
    /// Draw the one that is open, in place of all else. Whether there is one.
    fn draw(&mut self, _ui: &mut Ui, _ctx: &egui::Context) -> bool {
        false
    }

    fn toggles<'a>(&self, _settings: &'a mut Settings) -> Vec<Toggle<'a>> {
        Vec::new()
    }

    /// Other rows of the settings, in `list`.
    fn rows(&mut self, _ui: &mut Ui, _list: &mut egui::Ui, _settings: &mut Settings) {}
}

impl Pages for () {}

const HEART: &str = "\u{f02d1}";
const HEART_OUTLINE: &str = "\u{f02d5}";
/// The heart's size over the info text's.
const HEART_SCALE: f32 = 2.0;
const ARROW: &str = "\u{f061}";
const POWER: &str = "󰈆";
const STRIP_ICON_SIZE: f32 = 40.0;
const QUIT_COLOR: egui::Color32 = egui::Color32::RED;
const HUD_SCALE: f32 = 0.35;
pub const ERROR_COLOR: egui::Color32 = egui::Color32::from_rgb(0xff, 0x80, 0x80);
/// Physical pixels from the top and right edges to the info text.
const INFO_MARGIN: f32 = 50.0;
const INFO_TIME: Duration = Duration::from_secs(5);
const FOREVER: Duration = Duration::from_secs(3600 * 24 * 365);
pub const BACK_ARROW: &str = "\u{f060}";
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
    /// Fingers on the emulator are cursor keys, or the mouse on an Amiga or ST.
    pub touch_input: bool,
    pub keys_open: bool,
    /// Where the key bar starts, in points, when it goes under the frame.
    pub bar_top: Option<f32>,
    /// The key bar button a finger is on.
    pub key_held: Option<Button>,
    key_rects: Vec<(Button, egui::Rect)>,
    pub paused: bool,
    /// Of what is running.
    pub platform: Platform,
    /// What `draw` returns next.
    requests: Vec<UiRequest>,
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
    /// Where Open... goes once what it needs is downloaded.
    pending_open: Option<Vec<String>>,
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
    /// What the setup picker shows, while that is open. In VR it has the room.
    pub setup: Option<Setup>,
}

/// The pages of [`Ui::lists`].
const LEFT: Page = Page::Picker;
const RIGHT: Page = Page::Emulator;
/// The page of [`Ui::settings`] with the settings in view.
const SETTINGS: Page = Page::Emulator;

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

/// An egui with the app's fonts and theme.
pub fn styled_context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.input_options.max_click_duration = 0.4);
    retro_ui::apply_style(&ctx, FONT.to_vec());
    let mut theme = retro_ui::Theme::DEFAULT;
    theme.picker.hide_list_border = true;
    retro_ui::set_theme(&ctx, theme);
    ctx
}

impl Ui {
    pub fn new() -> Self {
        let ctx = styled_context();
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
            touch_input: false,
            keys_open: false,
            bar_top: None,
            key_held: None,
            key_rects: Vec::new(),
            paused: false,
            platform: Platform::C64,
            requests: Vec::new(),
            info_text: String::new(),
            info_shown: false,
            favorites: None,
            playing: None,
            message: MessageBox::default(),
            menu: PopupMenu::default(),
            menu_target: None,
            menu_actions: vec![],
            pending_open: None,
            db_updated: None,
            db_updating: false,
            setup: None,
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

    /// The database `name`, once they are loaded.
    pub fn db(&self, name: &str) -> Option<anyhow::Result<&'static [EmuFile]>> {
        self.favorites.as_ref()?;
        let files = self.navigator.files.get(name).copied();
        Some(files.ok_or_else(|| anyhow::anyhow!("no {name} database")))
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

    /// The system closed its keyboard. A field that kept the focus would open it again.
    pub fn soft_keyboard_closed(&mut self) {
        self.soft_keyboard = false;
        self.ctx.memory_mut(|m| m.stop_text_input());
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

    /// Have `draw` return `request`.
    pub fn request(&mut self, request: UiRequest) {
        self.requests.push(request);
    }

    /// Draw one frame, and return what the user asked for.
    pub fn draw(&mut self, ctx: &egui::Context, pages: &mut dyn Pages) -> Vec<UiRequest> {
        if let Some(file) = self.draw_frame(ctx, pages) {
            self.request(UiRequest::Play(file));
        }
        std::mem::take(&mut self.requests)
    }

    fn draw_frame(&mut self, ctx: &egui::Context, pages: &mut dyn Pages) -> Option<EmuFile> {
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
        if pages.draw(self, ctx) {
            self.key_rects.clear();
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
                Some(MenuAction::Create) => self.request(UiRequest::Create(file)),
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
                    self.open_settings();
                    return None;
                }
            };
            self.show_changed();
        }
        if settings_pos > 0.0 {
            self.draw_settings(ctx, pixels(1.0 - settings_pos - pos), pages);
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
                self.request(UiRequest::Shuffle);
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
                crate::roms::pick(if self.one_page { crate::roms::Pick::Disks } else { crate::roms::Pick::Local });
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

#[cfg(test)]
#[path = "tests/ui_tests.rs"]
mod tests;
