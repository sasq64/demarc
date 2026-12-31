//! The pages on the screen, the last on top, and what they share.

use anyhow::Result;
use database::emu_file::EmuFile;
use navigator::Navigator;

use crate::host::Host;
use crate::job::Job;
use crate::pages::Logon;
use crate::screen::Screen;
use crate::site::Site;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Escape,
    Backspace,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
}

/// What a page wants to happen.
pub(crate) enum Action {
    Stay,
    Push(Box<dyn Page>),
    /// Go away and have another in its place.
    Replace(Box<dyn Page>),
    Pop,
}

pub(crate) trait Page {
    /// Draw over the pages below.
    fn draw(&self, screen: &mut Screen, context: &Context);

    fn key(&mut self, key: Key, context: &mut Context) -> Action;

    /// Called often.
    fn tick(&mut self, _context: &mut Context) -> Action {
        Action::Stay
    }

    /// Whether it waits for something.
    fn is_busy(&self) -> bool {
        false
    }
}

pub(crate) struct Context {
    pub site: &'static Site,
    pub host: Box<dyn Host>,
    pub loading: Option<Job<Navigator>>,
    /// The lists, once they are loaded.
    pub navigator: Option<Navigator>,
    /// Of the screen.
    pub rows: usize,
}

pub struct Bbs {
    context: Context,
    pages: Vec<Box<dyn Page>>,
    screen: Screen,
}

impl Bbs {
    /// `load` gets what is in the database, on a thread.
    pub fn new(
        site: &'static Site,
        (columns, rows): (usize, usize),
        host: Box<dyn Host>,
        load: impl FnOnce() -> Result<&'static [EmuFile]> + Send + 'static,
    ) -> Self {
        let loading = Some(Job::new(move || site.navigator(load()?)));
        let mut bbs = Self {
            context: Context { site, host, loading, navigator: None, rows },
            pages: vec![Box::new(Logon::default())],
            screen: Screen::new(columns, rows),
        };
        bbs.draw();
        bbs
    }

    pub fn key(&mut self, key: Key) {
        if let Some(page) = self.pages.last_mut() {
            let action = page.key(key, &mut self.context);
            self.act(action);
        }
        self.draw();
    }

    pub fn tick(&mut self) {
        if let Some(page) = self.pages.last_mut() {
            let action = page.tick(&mut self.context);
            if !matches!(action, Action::Stay) || page_is_busy(&self.pages) {
                self.act(action);
                self.draw();
            }
        }
    }

    /// Whether it waits for something and takes no keys.
    pub fn is_busy(&self) -> bool {
        page_is_busy(&self.pages)
    }

    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Stay => {}
            Action::Push(page) => self.pages.push(page),
            Action::Replace(page) => {
                self.pages.pop();
                self.pages.push(page);
            }
            Action::Pop => {
                self.pages.pop();
            }
        }
    }

    fn draw(&mut self) {
        self.screen.clear();
        for page in &self.pages {
            page.draw(&mut self.screen, &self.context);
        }
    }
}

fn page_is_busy(pages: &[Box<dyn Page>]) -> bool {
    pages.last().is_some_and(|page| page.is_busy())
}

#[cfg(test)]
#[path = "tests/page_tests.rs"]
mod tests;
