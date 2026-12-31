//! The menu of an entry, and what it does.

use super::*;

pub(super) const OPEN: &str = "\u{f0770} Open...";
const ADD_FAVORITE: &str = "\u{f02d1} Add Favorite";
const WEBPAGE: &str = "\u{f059f} Goto Webpage";
pub(super) const DELETE: &str = "\u{f1f8} Delete";
const CREATE: &str = "\u{f0c7} Create";
pub(super) const CANCEL: &str = "\u{f073a} Cancel";

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum MenuAction {
    Open,
    AddFavorite,
    Webpage,
    Delete,
    Create,
    Cancel,
}

impl MenuAction {
    pub(super) fn label(self) -> &'static str {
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

impl Ui {
    pub fn has_menu(&self) -> bool {
        self.menu.is_open()
    }

    pub fn close_menu(&mut self) {
        self.menu.close();
    }

    /// Open the menu of a long pressed row, if there is anything to do with it.
    pub(super) fn open_menu(&mut self, ctx: &egui::Context, item: usize, file: EmuFile) {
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
    pub(super) fn open_path(&mut self, path: Vec<String>) {
        match self.navigator.open(path.clone()) {
            OpenStep::Shown => self.show_changed(),
            OpenStep::Fetch(url) => {
                self.pending_open = Some(path);
                self.request(UiRequest::Fetch(url));
            }
            OpenStep::Launch(file) => {
                self.soft_keyboard = false;
                self.request(UiRequest::Play(file));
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

    pub(super) fn add_favorite(&mut self, file: &EmuFile) {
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
    pub(super) fn delete(&mut self, list: &str, file: &EmuFile) {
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
}
