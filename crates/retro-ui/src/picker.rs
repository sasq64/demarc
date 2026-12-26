//! The searchable list: a search box above a scrollable, filtered view of a
//! [`FuzzySource`], with an info field below it.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use egui::{
    TextEdit, Ui,
    scroll_area::ScrollAreaOutput,
    text::{CCursor, CCursorRange},
};

use crate::fuzzy_list::{DEFAULT_MAX_RESULTS, FuzzySource, ListIcon, SortOrder};
use crate::{MARGIN, picker_font, take_key, theme};

pub type ListSource<T> = Arc<dyn FuzzySource<T>>;

const AREA_ID: &str = "fuzzy_list";

const ROW_SIZE: f32 = 28.0;
/// Side of the square a [`RowImage`] is painted into.
const ROW_IMAGE_SIZE: f32 = 32.0;

/// An image drawn after a row's text: the texture, and how far right of the
/// end of the text it starts.
pub type RowImage = (egui::TextureId, f32);

/// A row as built for drawing, kept so the source and `render` are asked once
/// per item rather than every frame.
struct Row {
    job: egui::text::LayoutJob,
    sub: Option<egui::text::LayoutJob>,
    icons: (Option<ListIcon>, Option<ListIcon>),
    images: Vec<RowImage>,
}

/// Vertical gap between the list box and the info box below it.
const PANEL_GAP: f32 = 6.0;

const QUERY_SIZE: f32 = 32.0;
/// Around the entries of the sort-order drop-down.
const ORDER_GAP: f32 = 8.0;
const ORDER_PADDING: egui::Vec2 = egui::vec2(12.0, 8.0);
/// Fixed height of every row, so the box does not resize as the list is
/// filtered or emptied.
const ROW_HEIGHT: f32 = ROW_SIZE * 1.3;
/// The second, smaller line of a row in phone mode.
const SUB_SIZE: f32 = 20.0;
/// Between the author and the year or place after it.
const EXTRA_GAP: f32 = 10.0;
const EXTRA_COLOR: egui::Color32 = egui::Color32::from_rgb(0xff, 0xe0, 0x40);
const PHONE_ROW_HEIGHT: f32 = (ROW_SIZE + SUB_SIZE) * 1.3;
/// Fraction of the screen height the list box is allowed to take up.
const LIST_HEIGHT_FRACTION: f32 = 0.6;
/// Height of everything in the picker but the list: title, query and info.
const CHROME_HEIGHT: f32 = 360.0;
/// Side of the square icon column at the left of every row, and the gap between
/// it and the row's text. Fixed, so rows line up whether they have an icon or not.
const ICON_SIZE: f32 = ROW_SIZE;
const ICON_GAP: f32 = 8.0;

const TITLE_SIZE: f32 = 30.0;
/// Extra room under the title, so a panel glow doesn't run into it.
const TITLE_GAP: f32 = 12.0;
const SETTINGS_ICON: &str = "\u{f0493}";
const SETTINGS_ICON_SIZE: f32 = 44.0;
/// Extra touch area around the cogwheel.
const SETTINGS_HIT_MARGIN: f32 = 40.0;

const BUTTON_SIZE: f32 = 26.0;
const BUTTON_HEIGHT: f32 = BUTTON_SIZE * 2.0;

const INFO_SIZE: f32 = 22.0;
/// How many lines of info the field below the list reserves room for by
/// default. Fixed, so the centred layout doesn't jump as the selection moves
/// between items whose info differs in length.
const INFO_LINES: f32 = 5.0;
/// How long the selected row's highlight takes to fade away once the selection has
/// left a row, so a row the user passed over dims out instead of blinking off.
const FADE_SECS: f32 = 0.5;

/// Images available to [`ListIcon::Image`], by the id it names them with.
static LIST_ICONS: LazyLock<Mutex<HashMap<u32, Arc<egui::ColorImage>>>> =
    LazyLock::new(Default::default);

/// Registers `image` as the icon for `id`. Rows whose source returns
/// [`ListIcon::Image`] with that id draw it in their icon column.
pub fn add_list_icon(id: u32, image: egui::ColorImage) {
    if let Ok(mut icons) = LIST_ICONS.lock() {
        icons.insert(id, Arc::new(image));
    }
}

/// The texture for list icon `id` in `ctx`, uploaded on first use and cached
/// there -- one window's textures are no good to another's context.
fn list_icon_texture(ctx: &egui::Context, id: u32) -> Option<egui::TextureId> {
    let key = egui::Id::new(("list_icon", id));
    let picker = &theme(ctx).picker;
    let tint = picker.icon_color;
    if let Some((t, handle)) = ctx.data(|d| d.get_temp::<(egui::Color32, egui::TextureHandle)>(key))
        && t == tint
    {
        return Some(handle.id());
    }
    let mut image = (*LIST_ICONS.lock().ok()?.get(&id).cloned()?).clone();
    if tint.a() > 0 {
        for px in &mut image.pixels {
            *px = picker.tint_icon(*px);
        }
    }
    let handle = ctx.load_texture(
        format!("list_icon_{id}"),
        image,
        egui::TextureOptions::LINEAR,
    );
    let texture_id = handle.id();
    ctx.data_mut(|d| d.insert_temp(key, (tint, handle)));
    Some(texture_id)
}

/// Paints `icon` centred in `rect`.
fn draw_list_icon(ui: &Ui, painter: &egui::Painter, rect: egui::Rect, icon: ListIcon) {
    match icon {
        ListIcon::Glyph(ch, rgb) => {
            let [_, r, g, b] = rgb.to_be_bytes();
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                ch,
                egui::FontId::proportional(ICON_SIZE),
                theme(ui.ctx())
                    .picker
                    .tint_icon(egui::Color32::from_rgb(r, g, b)),
            );
        }
        ListIcon::Image(id) => {
            if let Some(texture) = list_icon_texture(ui.ctx(), id) {
                egui::Image::new((texture, rect.size())).paint_at(ui, rect);
            }
        }
    }
}

/// Paints one row of the list: `icons` at its left and far right, `job` as its
/// text and `images` after the text.
fn draw_row(
    ui: &Ui,
    rect: egui::Rect,
    job: egui::text::LayoutJob,
    sub: Option<egui::text::LayoutJob>,
    icons: (Option<ListIcon>, Option<ListIcon>),
    images: &[RowImage],
) {
    let clip = egui::Rect::from_x_y_ranges(rect.x_range(), ui.clip_rect().y_range());
    let galley = ui.painter().layout_job(job);
    let sub = sub.map(|job| ui.painter().layout_job(job));
    let sub_height = sub.as_ref().map_or(0.0, |g| g.size().y);
    let text_left = rect.left_center() + egui::vec2(ICON_SIZE + ICON_GAP, -sub_height / 2.0);
    let text_rect = egui::Align2::LEFT_CENTER.anchor_size(text_left, galley.size());
    let painter = ui.painter().with_clip_rect(clip);
    if let Some(sub) = sub {
        painter.galley(text_rect.left_bottom(), sub, theme(ui.ctx()).picker.info);
    }
    for (icon, x) in [
        (icons.0, rect.left() + ICON_SIZE / 2.0),
        (icons.1, rect.right() - ICON_SIZE),
    ] {
        if let Some(icon) = icon {
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(x, rect.center().y),
                egui::Vec2::splat(ICON_SIZE),
            );
            draw_list_icon(ui, &painter, icon_rect, icon);
        }
    }
    painter.galley(text_rect.min, galley, theme(ui.ctx()).picker.text);
    for &(texture, offset) in images {
        let image_rect = egui::Rect::from_min_size(
            egui::pos2(text_rect.right() + offset, text_rect.top()),
            egui::Vec2::splat(ROW_IMAGE_SIZE),
        );
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(texture, image_rect, uv, egui::Color32::WHITE);
    }
}

/// The row the user picked (Enter, or Shift+Enter -- see [`Picked::alt`]).
#[derive(Debug, Clone)]
pub struct Picked<T> {
    /// The list's `id`, so callers can tell their pickers apart.
    pub id: usize,
    /// Stable id of the chosen item, as reported by [`FuzzySource::search`].
    pub item: usize,
    pub text: String,
    /// Set when the row was picked with Shift held, asking the caller for its
    /// alternative action on the item rather than the default.
    pub alt: bool,
    pub data: Option<T>,
}

#[derive(Clone, Copy, PartialEq)]
enum Click {
    Single,
    Double,
    /// A long press, or a right click.
    Menu,
}

/// A click on part of the title line, taken with [`Picker::take_title_click`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleClick {
    /// Path depth clicked; 0 is the home icon.
    Depth(usize),
    Back,
    Forward,
    Settings,
}

pub struct Picker<T> {
    pub show_list: bool,
    keep_open: bool,
    /// Caller-chosen id of the open list, echoed back in [`Picked`].
    list_id: usize,
    /// The search box text. Owned by the [`egui::TextEdit`] in [`Picker::show`],
    /// which edits it in place; [`Picker::sync_results`] filters on it.
    list_query: String,
    /// The query `list_items` was filtered with, so the source is only asked
    /// again when the text actually changed (the box is polled every frame).
    list_last_query: Option<String>,
    /// The ids of the results currently shown, in display order. An id is what
    /// a selection reports, so it survives re-filtering.
    list_items: Vec<usize>,
    /// Index into `list_items` of the highlighted row.
    list_selected: usize,
    /// Source id to highlight once the reopened list has been re-queried.
    list_pending_select: Option<usize>,
    /// The list's scroll offset in points, mirrored out of the [`egui::ScrollArea`]
    /// so [`Picker::show`] can steer it when the selection moves out of view
    /// while leaving the wheel free otherwise.
    list_scroll: f32,
    /// The selection last scrolled into view, so the wheel is only overruled
    /// when the selection moves.
    list_followed: Option<usize>,
    /// Set when the list is (re-)opened: forces one re-query of the source and
    /// one scroll back to the restored selection.
    list_reopened: bool,
    /// Text of the line above the search box.
    list_title: (i32, Vec<String>),
    /// Number of path parts in `list_title`, after the home icon.
    list_title_depth: usize,
    title_click: Option<TitleClick>,
    list_info: String,
    /// Item `list_info` describes, so the source is only asked when the
    /// highlighted item changes. `None` when nothing is highlighted.
    list_info_item: Option<usize>,
    list_info_dir: bool,
    list_source: Option<ListSource<T>>,
    /// Built rows by item id, for the current `list_source`.
    rows: HashMap<usize, Row>,
    area_id: egui::Id,
    edit_id: egui::Id,
    /// Only drawn: takes no keys, focus or clicks.
    pub passive: bool,
    /// How far sideways the list is moved, in points, under the title and
    /// search box. A passive picker draws neither of those.
    pub list_dx: f32,
    /// Labels of the buttons drawn in a column left of the info box.
    pub buttons: Vec<String>,
    /// Replaces `buttons` while the highlighted row has no data (a directory).
    pub dir_buttons: Vec<String>,
    /// Colors of `buttons` by index, the theme's text color past its end.
    pub button_colors: Vec<egui::Color32>,
    pub dir_button_colors: Vec<egui::Color32>,
    pub info_lines: f32,
    pub right_icons: bool,
    /// Fills the screen's width, with no border on the search and info boxes.
    pub compact: bool,
    /// Two-line rows, title over author, and a single tap picks.
    pub phone: bool,
    /// A cogwheel at the right end of the title line.
    pub settings_button: bool,
    button_click: Option<usize>,
    /// The button a pointer was pressed on last frame.
    button_down: Option<usize>,
    pick_requested: bool,
    /// Long pressed or right clicked.
    menu_request: Option<Picked<T>>,
    query_clicked: bool,
    order_clicked: Option<SortOrder>,
    order_down: bool,
}

impl<T> Default for Picker<T> {
    fn default() -> Self {
        Self {
            show_list: false,
            keep_open: false,
            list_id: 0,
            list_query: String::new(),
            list_last_query: None,
            list_items: Vec::new(),
            list_selected: 0,
            list_pending_select: None,
            list_scroll: 0.0,
            list_followed: None,
            list_reopened: false,
            list_title: (-1, Vec::new()),
            list_title_depth: 0,
            title_click: None,
            list_info: String::new(),
            list_info_item: None,
            list_info_dir: false,
            list_source: None,
            rows: HashMap::new(),
            area_id: egui::Id::new(AREA_ID),
            edit_id: egui::Id::new("edit_id"),
            passive: false,
            list_dx: 0.0,
            buttons: Vec::new(),
            dir_buttons: Vec::new(),
            button_colors: Vec::new(),
            dir_button_colors: Vec::new(),
            info_lines: INFO_LINES,
            right_icons: true,
            compact: false,
            phone: false,
            settings_button: false,
            button_click: None,
            button_down: None,
            pick_requested: false,
            menu_request: None,
            query_clicked: false,
            order_clicked: None,
            order_down: false,
        }
    }
}

impl<T: 'static> Picker<T> {
    /// A picker that can be drawn at the same time as the default one.
    pub fn with_id(id: &str) -> Self {
        Self {
            area_id: egui::Id::new((AREA_ID, id)),
            edit_id: egui::Id::new(("edit_id", id)),
            ..Self::default()
        }
    }

    /// The layer the picker is drawn in.
    pub fn layer_id(&self) -> egui::LayerId {
        egui::LayerId::new(egui::Order::Foreground, self.area_id)
    }

    pub fn is_open(&self) -> bool {
        self.show_list
    }

    /// The search box text, when the list currently open is `id`'s.
    pub fn query(&self, id: usize) -> Option<&str> {
        (self.show_list && self.list_id == id).then_some(self.list_query.as_str())
    }

    /// Source id of the highlighted row in list `id`, while it is open.
    pub fn selected_item(&self, id: usize) -> Option<usize> {
        if !self.show_list || self.list_id != id {
            return None;
        }
        self.list_items.get(self.list_selected).copied()
    }

    pub fn scroll(&self) -> f32 {
        self.list_scroll
    }

    pub fn set_scroll(&mut self, scroll: f32) {
        self.list_scroll = scroll;
    }

    pub fn take_title_click(&mut self) -> Option<TitleClick> {
        self.title_click.take()
    }

    /// Index into `buttons` of the one clicked.
    pub fn take_button_click(&mut self) -> Option<usize> {
        self.button_click.take()
    }

    /// Whether the search box was clicked since the last call.
    pub fn take_query_click(&mut self) -> bool {
        std::mem::take(&mut self.query_clicked)
    }

    /// The order chosen in the drop-down since the last call.
    pub fn take_order_click(&mut self) -> Option<SortOrder> {
        self.order_clicked.take()
    }

    /// The row long pressed or right clicked since the last call.
    pub fn take_menu_request(&mut self) -> Option<Picked<T>> {
        self.menu_request.take()
    }

    /// Picks the highlighted row on the next [`Picker::show`], as Enter does.
    pub fn pick_selected(&mut self) {
        self.pick_requested = true;
    }

    fn row_height(&self) -> f32 {
        if self.phone {
            PHONE_ROW_HEIGHT
        } else {
            ROW_HEIGHT
        }
    }

    /// Height of the info box, grown to fit the button column beside it.
    /// With buttons, the info box's frame is as tall as their column.
    fn info_height(&self, ctx: &egui::Context) -> f32 {
        if self.buttons.is_empty() {
            return self.info_lines * INFO_SIZE * 1.3;
        }
        let n = self.buttons.len() as f32;
        let column = n * BUTTON_HEIGHT + (n - 1.0) * PANEL_GAP;
        let margin = self.field(ctx).frame().total_margin().sum().y;
        (column - margin).max(0.0)
    }

    fn field(&self, ctx: &egui::Context) -> crate::theme::Panel {
        let mut field = theme(ctx).panel.clone();
        if self.compact {
            field.border = egui::Stroke::NONE;
            field.glow = None;
        }
        field
    }

    /// What the buttons and a non-default info box add to [`CHROME_HEIGHT`].
    fn extra_chrome(&self, ctx: &egui::Context) -> f32 {
        if self.phone {
            let margin = self.field(ctx).frame().total_margin().sum().y;
            return -(INFO_LINES * INFO_SIZE * 1.3 + margin + PANEL_GAP);
        }
        self.info_height(ctx) - INFO_LINES * INFO_SIZE * 1.3
    }

    /// Opens the list over `source`. Re-opening the same `id` restores the
    /// search text and the selected row; `prompt` replaces the search text and
    /// `selected` is the source id of the row to highlight, if it is among the
    /// results. `title` is shown above the search box, and hidden while empty.
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        &mut self,
        id: usize,
        source: ListSource<T>,
        prompt: Option<&str>,
        selected: Option<usize>,
        title: &[String],
        title_select: i32,
        keep_open: bool,
    ) {
        self.keep_open = keep_open;
        // A different picker starts fresh; the same one comes back with the
        // search text and the row the user left it on.
        if self.list_id != id {
            self.list_id = id;
            self.list_query.clear();
            self.list_selected = 0;
            self.list_scroll = 0.0;
        }
        if let Some(prompt) = prompt {
            self.list_query = prompt.into();
        }
        self.list_pending_select = selected;
        let mut parts: Vec<String> = title.iter().map(|s| format!(" {s} ")).collect();

        let len = parts.len() as i32;
        parts.insert(0, "  ".into());
        if title_select >= 0 && !self.phone {
            if title_select > 0 {
                parts.push(" 󰜲".into());
            } else {
                parts.push("  ".into());
            }
            if title_select >= 0 && title_select < len && !title.is_empty() {
                parts.push("󰜵".into());
            }
        }

        self.list_title = (title_select - 1, parts);
        self.list_title_depth = len as usize;

        self.list_source = Some(source);
        self.rows.clear();
        // The source may be a different instance than last time (rebuilt, or
        // just re-measured for the info field), so re-query and re-describe.
        self.list_reopened = true;
        self.list_info_item = None;
        self.show_list = true;
    }

    /// Re-filters the list against the search box. The source is asked only when
    /// the query changed since the last frame -- or when the list was just opened,
    /// since the source itself may be a new one by then.
    fn sync_results(&mut self, source: &ListSource<T>) {
        let changed = self.list_last_query.as_deref() != Some(self.list_query.as_str());
        if !changed && !self.list_reopened {
            return;
        }
        self.list_items = source.search(&self.list_query, DEFAULT_MAX_RESULTS);
        self.list_last_query = Some(self.list_query.clone());
        if changed {
            // A new filter starts at the top; a re-open keeps where the user was.
            self.list_selected = 0;
            if !self.list_reopened {
                self.list_scroll = 0.0;
            }
        }
        if let Some(item) = self.list_pending_select.take()
            && let Some(pos) = self.list_items.iter().position(|&i| i == item)
        {
            self.list_selected = pos;
        }
    }

    /// Draws the picker, centred on screen, while it is open. The search box
    /// takes keyboard focus for as long as it is up, with
    /// Up/Down/PageUp/PageDown moving the highlighted row, Enter (or
    /// Shift+Enter, which sets [`Picked::alt`]) returning a [`Picked`] for it
    /// and Escape closing the picker without one.
    ///
    /// `render` is called for each visible row with the row's text as a
    /// [`LayoutJob`](egui::text::LayoutJob) it may add to, the source and the
    /// item's id, and returns the images to draw after the text.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        render: impl Fn(&mut egui::text::LayoutJob, &dyn FuzzySource<T>, usize) -> Vec<RowImage>,
    ) -> Option<Picked<T>> {
        if !self.show_list {
            return None;
        }
        let Some(source) = self.list_source.clone() else {
            self.show_list = false;
            return None;
        };
        self.sync_results(&source);

        // Cursor should always be at the end, since Left/Right arrows are used for navigation
        if let Some(mut state) = TextEdit::load_state(ctx, self.edit_id) {
            let end = CCursor::new(self.list_query.chars().count());
            state.cursor.set_char_range(Some(CCursorRange::one(end)));
            state.store(ctx, self.edit_id);
        }
        let screen = ctx.content_rect();
        // Side margins twice the gap last frame's picker left above and below
        // it, and never narrower than the screen is tall. The panels below take
        // their own width from this one, via `available_width`.
        let fits = screen.width() - 2.0 * MARGIN.x;
        let width = ctx
            .memory(|m| m.area_rect(self.area_id))
            .map_or(0.0, |area| {
                screen.width() - 2.0 * (screen.height() - area.height())
            })
            .max(screen.height())
            .min(fits);
        let width = if self.compact { screen.width() } else { width };

        // Selection keys are taken before the search box is drawn, so the
        // `TextEdit` never sees them. Home/End are deliberately left alone -- they
        // stay cursor movement inside the query. Counting (rather than testing)
        // the presses keeps a held-down arrow moving at the key repeat rate even
        // when several repeats land in one frame.
        let len = self.list_items.len();
        let (row_steps, page_steps, pick, close, shift) = ctx.input_mut(|i| {
            if self.passive {
                return (0, 0, false, false, false);
            }
            take_key(i, egui::Key::ArrowLeft);
            take_key(i, egui::Key::ArrowRight);
            let rows = take_key(i, egui::Key::ArrowDown) - take_key(i, egui::Key::ArrowUp);
            let pages = take_key(i, egui::Key::PageDown) - take_key(i, egui::Key::PageUp);
            // Enter belongs to the list, not the search box, and Escape closes the
            // whole picker; both are consumed so the `TextEdit` never acts on them,
            // and both are taken whatever is held alongside them.
            let pick = take_key(i, egui::Key::Enter) > 0;
            let close = take_key(i, egui::Key::Escape) > 0;
            (rows, pages, pick, close, i.modifiers.shift)
        });
        let pick = pick || std::mem::take(&mut self.pick_requested);
        let alt = pick && shift;
        if close {
            if egui::Popup::is_any_open(ctx) {
                egui::Popup::close_all(ctx);
            } else {
                self.show_list = false;
                return None;
            }
        }
        let extra = self.extra_chrome(ctx);
        let delta = row_steps
            + page_steps * visible_rows(ctx, extra, self.row_height(), self.compact) as i64;
        let selected = if len == 0 {
            0
        } else {
            // Clamped rather than wrapped, and re-clamped against the current
            // length in case the list shrank since the last frame.
            (self.list_selected.min(len - 1) as i64 + delta).clamp(0, len as i64 - 1) as usize
        };
        self.list_selected = selected;

        let mut picked = None;
        if pick && let Some(&item) = self.list_items.get(selected) {
            picked = Some(Picked {
                id: self.list_id,
                item: source.get_item(item),
                text: source.get_text(item),
                alt,
                data: source.get_data(item),
            });
            // Still drawn this frame when kept open, or egui fades it back in.
            if !self.keep_open {
                self.show_list = false;
                return picked;
            }
        }

        // Describe the highlighted item, asking the source only when it changes
        // (arrow keys, or a new filter) rather than every frame.
        let info_item = self.list_items.get(selected).copied();
        if info_item != self.list_info_item {
            self.list_info = info_item.map(|id| source.get_info(id)).unwrap_or_default();
            self.list_info_dir = info_item.is_some_and(|id| source.get_data(id).is_none());
            self.list_info_item = info_item;
        }

        // An area's first pass is invisible; phone lists scroll in at once.
        if self.phone && ctx.memory(|m| m.area_rect(self.area_id)).is_none() {
            ctx.request_discard("new picker area");
        }
        let theme = theme(ctx);
        let field = self.field(ctx);
        let clicked = egui::Area::new(self.area_id)
            .interactable(!self.passive)
            .order(egui::Order::Foreground)
            .fade_in(!self.phone)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = PANEL_GAP;
                if self.passive {
                    ui.set_opacity(0.0);
                }

                let (index, title) = &self.list_title;
                if !title.is_empty() {
                    // Clipped to the picker's width, showing the right end
                    // unless that would hide the current part's parent.
                    let font = picker_font(ctx, TITLE_SIZE);
                    let gap = ui.spacing().item_spacing.x;
                    let mut lefts = Vec::with_capacity(title.len());
                    let mut right = 10.0;
                    for part in title {
                        lefts.push(right);
                        let galley = ui.painter().layout_no_wrap(
                            part.clone(),
                            font.clone(),
                            egui::Color32::WHITE,
                        );
                        right += galley.size().x + gap;
                    }
                    let current = if *index >= 0 {
                        *index as usize + 1
                    } else {
                        self.list_title_depth
                    };
                    let parent = lefts[current.saturating_sub(1).min(lefts.len() - 1)];
                    let cog = self.settings_button.then(|| {
                        ui.painter()
                            .layout_no_wrap(
                                SETTINGS_ICON.into(),
                                picker_font(ctx, SETTINGS_ICON_SIZE),
                                egui::Color32::WHITE,
                            )
                            .size()
                            .x
                            + 2.0 * gap
                    });
                    let title_width = ui.available_width() - cog.unwrap_or(0.0);
                    let offset = (right - gap - title_width).min(parent).max(0.0);
                    ui.horizontal(|ui| {
                        ui.scope(|ui| {
                            ui.set_max_width(title_width);
                            egui::ScrollArea::horizontal()
                                .auto_shrink([cog.is_none(), true])
                                .id_salt("title")
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                )
                                .scroll_source(egui::scroll_area::ScrollSource::NONE)
                                .horizontal_scroll_offset(offset)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.add_space(10.0);
                                        for (i, part) in title.iter().enumerate() {
                                            let bg = if (i as i32) == (*index + 1) {
                                                theme.picker.title_selected_fill
                                            } else {
                                                egui::Color32::TRANSPARENT
                                            };
                                            let response = ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(part)
                                                        .font(picker_font(ctx, TITLE_SIZE))
                                                        .background_color(bg)
                                                        .color(theme.picker.title),
                                                )
                                                .selectable(false)
                                                .sense(egui::Sense::click()),
                                            );
                                            if response.clicked() {
                                                let depth = self.list_title_depth;
                                                self.title_click = Some(match i {
                                                    i if i <= depth => TitleClick::Depth(i),
                                                    i if i == depth + 1 => TitleClick::Back,
                                                    _ => TitleClick::Forward,
                                                });
                                            }
                                        }
                                    });
                                });
                        });
                        if cog.is_some() {
                            let response = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(SETTINGS_ICON)
                                        .font(picker_font(ctx, SETTINGS_ICON_SIZE))
                                        .color(theme.picker.title),
                                )
                                .selectable(false),
                            );
                            let hit = response.rect.expand(SETTINGS_HIT_MARGIN);
                            let id = ui.id().with("settings");
                            if ui.interact(hit, id, egui::Sense::click()).clicked() {
                                self.title_click = Some(TitleClick::Settings);
                            }
                        }
                    });
                    ui.add_space(TITLE_GAP);
                }
                let mut query_field = field.clone();
                if self.compact {
                    query_field.fill = egui::Color32::from_rgba_unmultiplied(28, 23, 34, 242);
                }
                query_field.show(ui, |ui| {
                    let inner_width = ui.available_width();
                    ui.set_width(inner_width);
                    // The picker is modal, so the search box keeps focus the whole
                    // time it is up: egui only routes key events to a focused
                    // widget, and a click on the emulator behind would otherwise
                    // take focus away and leave typing going nowhere.
                    ui.horizontal(|ui| {
                        let font = picker_font(ctx, QUERY_SIZE);
                        let order = source.can_sort().then(|| {
                            let text = format!("{}  ", source.order().icon());
                            ui.painter()
                                .layout_no_wrap(text, font.clone(), theme.picker.text)
                        });
                        let order_width = order.as_ref().map_or(0.0, |g| {
                            g.size().x
                                + 2.0 * ui.spacing().button_padding.x
                                + ui.spacing().item_spacing.x
                        });
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut self.list_query)
                                .id(self.edit_id)
                                .interactive(!self.passive)
                                // Our own `panel_frame` already draws the box.
                                .frame(egui::Frame::NONE)
                                .margin(egui::Margin::ZERO)
                                .desired_width(inner_width - order_width)
                                .font(font)
                                .text_color(theme.picker.text),
                        );
                        self.query_clicked |= response.clicked();
                        if !self.passive && !response.has_focus() {
                            response.request_focus();
                        }
                        if let Some(order) = order {
                            let was_down = std::mem::take(&mut self.order_down);
                            let response = ui.add(egui::Button::new(order).selected(was_down));
                            egui::Popup::menu(&response).show(|ui| {
                                ui.spacing_mut().item_spacing.y = ORDER_GAP;
                                ui.spacing_mut().button_padding = ORDER_PADDING;
                                for order in SortOrder::CHOICES {
                                    let text = egui::RichText::new(order.icon())
                                        .font(picker_font(ctx, QUERY_SIZE))
                                        .color(theme.picker.text);
                                    if ui.selectable_label(order == source.order(), text).clicked()
                                    {
                                        self.order_clicked = Some(order);
                                    }
                                }
                            });
                            if response.is_pointer_button_down_on() {
                                self.order_down = true;
                                ui.ctx().request_repaint();
                            }
                        }
                    });
                });

                if self.passive {
                    ui.set_opacity(1.0);
                }
                let layer = ui.layer_id();
                let first_shape = ctx.graphics_mut(|g| g.entry(layer).next_idx());
                // Phone mode shows no selection, so a reopen keeps its scroll.
                let follow = if self.list_reopened {
                    !self.phone
                } else {
                    self.list_followed != Some(selected)
                };
                self.list_followed = Some(selected);
                let phone = self.phone;
                let scrolled = scroll_area(
                    ui,
                    selected,
                    self.list_scroll,
                    follow,
                    &self.list_items,
                    extra,
                    self.row_height(),
                    self.compact,
                    !phone,
                    query_field.fill,
                    |ui, rect, &id| {
                        let row = self.rows.entry(id).or_insert_with(|| {
                            let ((text, author), extra) = if phone {
                                (source.get_lines(id), source.get_extra(id))
                            } else {
                                ((source.get_text(id), String::new()), String::new())
                            };
                            let mut job = egui::text::LayoutJob::default();
                            job.append(
                                &text,
                                0.0,
                                egui::TextFormat::simple(
                                    picker_font(ctx, ROW_SIZE),
                                    theme.picker.text,
                                ),
                            );
                            let mut sub = egui::text::LayoutJob::default();
                            for (text, color) in [(author, theme.picker.info), (extra, EXTRA_COLOR)]
                            {
                                if !text.is_empty() {
                                    let gap = if sub.is_empty() { 0.0 } else { EXTRA_GAP };
                                    let font = picker_font(ctx, SUB_SIZE);
                                    sub.append(&text, gap, egui::TextFormat::simple(font, color));
                                }
                            }
                            let sub = (!sub.is_empty()).then_some(sub);
                            let images = render(&mut job, source.as_ref(), id);
                            let mut icons = source.get_icon(id);
                            if !self.right_icons {
                                icons.1 = None;
                            }
                            Row {
                                job,
                                sub,
                                icons,
                                images,
                            }
                        });
                        draw_row(
                            ui,
                            rect,
                            row.job.clone(),
                            row.sub.clone(),
                            row.icons,
                            &row.images,
                        );
                    },
                );
                self.list_scroll = scrolled.state.offset.y;
                let mut clicked = scrolled.inner;
                if self.list_dx != 0.0 {
                    // The rows are not where they are drawn.
                    clicked = None;
                    let dx = egui::vec2(self.list_dx, 0.0);
                    ctx.graphics_mut(|g| {
                        let list = g.entry(layer);
                        let end = list.next_idx();
                        let move_by = egui::emath::TSTransform::from_translation(dx);
                        list.transform_range(first_shape, end, move_by);
                    });
                }

                let info_height = self.info_height(ctx);
                let (buttons, colors) = if self.list_info_dir && !self.dir_buttons.is_empty() {
                    (&self.dir_buttons, &self.dir_button_colors[..])
                } else {
                    (&self.buttons, &self.button_colors[..])
                };
                if self.phone {
                    return clicked;
                }
                ui.horizontal_top(|ui| {
                    if !buttons.is_empty() {
                        ui.vertical(|ui| {
                            let was_down = self.button_down.take();
                            for (i, label) in buttons.iter().enumerate() {
                                let text = egui::RichText::new(label)
                                    .font(picker_font(ctx, BUTTON_SIZE))
                                    .color(colors.get(i).copied().unwrap_or(theme.picker.text));
                                let size = egui::vec2(BUTTON_HEIGHT * 1.5, BUTTON_HEIGHT);
                                let button = egui::Button::new(text).selected(was_down == Some(i));
                                let response = ui.add_sized(size, button);
                                if response.clicked() {
                                    self.button_click = Some(i);
                                }
                                if response.is_pointer_button_down_on() {
                                    self.button_down = Some(i);
                                    ui.ctx().request_repaint();
                                }
                            }
                        });
                    }
                    field.show(ui, |ui| {
                        let size = egui::vec2(ui.available_width(), info_height);
                        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        let galley = ui.painter().layout(
                            self.list_info.clone(),
                            picker_font(ctx, INFO_SIZE),
                            theme.picker.info,
                            rect.width(),
                        );
                        ui.painter()
                            .with_clip_rect(rect.intersect(ui.clip_rect()))
                            .galley(rect.min, galley, theme.picker.info);
                    });
                });
                clicked
            })
            .inner;

        self.list_reopened = false;
        if self.passive {
            self.title_click = None;
            self.button_click = None;
            self.order_clicked = None;
            self.query_clicked = false;
            return None;
        }
        if let Some((row, Click::Menu)) = clicked {
            self.menu_request = self.list_items.get(row).map(|&item| Picked {
                id: self.list_id,
                item: source.get_item(item),
                text: source.get_text(item),
                alt: false,
                data: source.get_data(item),
            });
        } else if let Some((row, click)) = clicked {
            self.list_selected = row;
            if (click == Click::Double || self.phone)
                && let Some(&item) = self.list_items.get(row)
            {
                self.show_list = self.keep_open;
                return Some(Picked {
                    id: self.list_id,
                    item: source.get_item(item),
                    text: source.get_text(item),
                    alt: shift,
                    data: source.get_data(item),
                });
            }
        }
        picked
    }
}

/// How many rows the list shows at once: whole rows filling
/// [`LIST_HEIGHT_FRACTION`] of the screen (all of it in portrait or when
/// `fill`), less when zoomed in so far that the rest would not fit. Also the PageUp/PageDown step, so
/// the key moves the selection exactly one screenful.
fn visible_rows(ctx: &egui::Context, extra: f32, row_height: f32, fill: bool) -> f32 {
    let screen = ctx.content_rect();
    let height = screen.height();
    let fraction = if fill || height > screen.width() {
        1.0
    } else {
        LIST_HEIGHT_FRACTION
    };
    ((height * fraction).min(height - CHROME_HEIGHT - extra) / row_height)
        .floor()
        .max(1.0)
}

/// Draws the scrollable, fixed-row-height list of `items`, highlighting row
/// `selected` and, when `follow`, scrolling the least that brings it into view.
/// Each visible row is handed to `render` along with the rect it was allocated,
/// so the items can be anything at all -- only their painting is the caller's
/// business.
///
/// Sizes itself: as wide as `ui` leaves room for, and [`visible_rows`] rows tall.
/// Returns the row clicked, if any, and how.
#[allow(clippy::too_many_arguments)]
fn scroll_area<T>(
    ui: &mut Ui,
    selected: usize,
    list_scroll: f32,
    follow: bool,
    items: &[T],
    extra: f32,
    row_height: f32,
    fill: bool,
    highlight: bool,
    fill_color: egui::Color32,
    mut render: impl FnMut(&mut Ui, egui::Rect, &T),
) -> ScrollAreaOutput<Option<(usize, Click)>> {
    let view_height = visible_rows(ui.ctx(), extra, row_height, fill) * row_height;
    let id = ui.id();
    let theme = theme(ui.ctx());
    let mut panel = theme.panel.clone();
    if theme.picker.hide_list_border {
        panel.border = egui::Stroke::NONE;
        panel.glow = None;
    }
    panel.fill = fill_color;
    panel
        .show(ui, |ui| {
            // An anchored `Area` hands its content last frame's size as the
            // space available, so a scroll area that only caps its height
            // stays stuck at whatever the area started out as. Pinning the
            // minimum too makes the box exactly `view_height` from the first
            // frame on, however little the rest of the picker asks for.
            let mut scroll = egui::ScrollArea::vertical()
                .max_height(view_height)
                .min_scrolled_height(view_height)
                .auto_shrink([false, false]);

            let top = selected as f32 * row_height;
            // Clamped to the end of the content as well, the same way egui
            // clamps whatever offset it is handed.
            let max_offset = (items.len() as f32 * row_height - view_height).max(0.0);
            let offset = if follow {
                list_scroll.min(top).max(top + row_height - view_height)
            } else {
                list_scroll
            };
            let offset = offset.clamp(0.0, max_offset);
            scroll = scroll.vertical_scroll_offset(offset);
            ui.set_width(ui.available_width());
            // Manual text rendering below, spacing > 0 will make it incorrect
            ui.spacing_mut().item_spacing.y = 0.0;

            scroll.show_rows(ui, row_height, items.len(), |ui, rows| {
                let mut clicked = None;
                for row in rows {
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), row_height),
                        egui::Sense::click(),
                    );
                    if response.secondary_clicked() {
                        clicked = Some((row, Click::Menu));
                    } else if response.double_clicked() {
                        clicked = Some((row, Click::Double));
                    } else if response.clicked() {
                        clicked = Some((row, Click::Single));
                    }
                    // Fades live in egui's animation map, keyed by absolute row
                    // rather than by position in the viewport, so they follow
                    // their row when the list scrolls -- and keep decaying on
                    // wall-clock time while the row is scrolled out of sight.
                    let row_id = id.with(row);
                    let level =
                        if (highlight && row == selected) || response.is_pointer_button_down_on() {
                            // Zero time snaps the stored value, so the highlight
                            // appears at once and the fade later starts from full.
                            ui.ctx().animate_value_with_time(row_id, 1.0, 0.0);
                            1.0
                        } else {
                            ui.ctx().animate_value_with_time(row_id, 0.0, FADE_SECS)
                        };
                    if level > 0.0 {
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::ZERO,
                            theme.picker.row_selected_fill.linear_multiply(level),
                        );
                    }

                    render(ui, rect, &items[row]);
                }
                clicked
            })
        })
        .inner
}

#[cfg(test)]
#[path = "tests/picker_tests.rs"]
mod tests;
