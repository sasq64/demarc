use std::time::{Duration, Instant};

use anyhow::Result;
use navigator::{ListSource, Navigator};

use super::{Entry, Message, wait};
use crate::job::Job;
use crate::page::{Action, Context, Key, Page};
use crate::screen::{Color, Screen, cut};

const PROMPT: &str = "SEARCH: ";
/// Rows above the list, and below it.
const ABOVE: usize = 2;
const BELOW: usize = 2;
/// A list that is there sooner does not say that it is on its way.
const PATIENCE: Duration = Duration::from_millis(200);

/// The list that the navigator is at: a menu or entries.
pub(crate) struct List {
    source: ListSource,
    query: String,
    /// What the query finds.
    ids: Vec<usize>,
    selected: usize,
    /// The first one that is on the screen.
    top: usize,
    title: String,
    /// The next list is on its way: since when, and the navigator, with why it could not get there.
    entering: Option<(Instant, Job<(Navigator, Result<()>)>)>,
}

impl List {
    pub fn new(context: &Context) -> Self {
        let navigator = context.navigator.as_ref().expect("loaded");
        let show = navigator.current().expect("a list");
        let mut list = Self {
            source: show.source,
            query: show.prompt,
            ids: Vec::new(),
            selected: 0,
            top: 0,
            title: navigator.current_path().join(" / "),
            entering: None,
        };
        list.search(context);
        list.selected = list.ids.iter().position(|id| Some(*id) == show.selected).unwrap_or(0);
        list.top = show.scroll as usize;
        list
    }

    fn is_menu(context: &Context) -> bool {
        context.navigator.as_ref().is_some_and(|navigator| navigator.current_path().len() <= 1)
    }

    fn search(&mut self, context: &Context) {
        self.ids = self.source.search(&self.query, usize::MAX);
        if Self::is_menu(context) {
            self.ids.retain(|id| !context.site.hidden.contains(&self.source.get_text(*id).as_str()));
        }
        (self.selected, self.top) = (0, 0);
    }

    fn remember(&self, context: &mut Context) {
        if let Some(navigator) = &mut context.navigator {
            navigator.remember_state(&self.query, self.ids.get(self.selected).copied());
            navigator.remember_scroll(self.top as f32);
        }
    }

    /// Go to the list `name`, once `fetch` has got what is in it.
    fn enter(&mut self, name: String, fetch: Option<fn() -> Result<()>>, context: &mut Context) {
        self.remember(context);
        let Some(mut navigator) = context.navigator.take() else { return };
        let job = Job::new(move || {
            let depth = navigator.current_path().len();
            let fetched = fetch.map_or(Ok(()), |fetch| fetch()).and_then(|()| {
                navigator.enter(&[&name]);
                // A large one takes a while to make.
                let is_there = navigator.current_path().len() > depth && navigator.current().is_some();
                anyhow::ensure!(is_there, "This list could not be read");
                Ok(())
            });
            Ok((navigator, fetched))
        });
        self.entering = Some((Instant::now(), job));
    }

    fn open(&mut self, context: &mut Context) -> Action {
        let Some(&id) = self.ids.get(self.selected) else { return Action::Stay };
        if let Some(file) = self.source.get_data(id) {
            return Action::Push(Box::new(Entry::new(file, &self.source.get_info(id))));
        }
        let name = self.source.get_text(id);
        let mut online = context.site.online.iter().filter(|_| Self::is_menu(context));
        let fetch = online.find(|(own, _)| *own == name).map(|(_, fetch)| *fetch);
        self.enter(name, fetch, context);
        Action::Stay
    }

    fn back(&mut self, context: &mut Context) -> Action {
        if !self.query.is_empty() {
            self.query.clear();
            self.search(context);
            return Action::Stay;
        }
        self.remember(context);
        if Self::is_menu(context) {
            return Action::Pop;
        }
        if let Some(navigator) = &mut context.navigator {
            navigator.back();
        }
        Action::Replace(Box::new(Self::new(context)))
    }

    /// The first row on the screen, so that the selected one is on it.
    fn first(&self, rows: usize) -> usize {
        let last = self.ids.len().saturating_sub(rows);
        self.top.clamp((self.selected + 1).saturating_sub(rows), self.selected).min(last)
    }
}

impl Page for List {
    fn draw(&self, screen: &mut Screen, _context: &Context) {
        screen.clear();
        let (columns, rows) = (screen.columns(), screen.rows() - ABOVE - BELOW);
        screen.print(1, 0, Color::Yellow, &cut(&self.title, columns - 2));
        screen.line(1, Color::Blue);
        let first = self.first(rows);
        for (row, (i, &id)) in self.ids.iter().enumerate().skip(first).take(rows).enumerate() {
            let extra = self.source.get_extra(id);
            let width = extra.chars().count();
            let used = if width == 0 { 2 } else { width + 3 };
            let row = ABOVE + row;
            screen.print(1, row, Color::LightBlue, &cut(&self.source.get_text(id), columns - used));
            screen.print(columns - 1 - width, row, Color::Cyan, &extra);
            if i == self.selected {
                let text: String = screen.row(row).iter().map(|cell| cell.c).collect();
                screen.print(0, row, Color::White, &text);
                screen.reverse(0, row, columns);
            }
        }
        let row = screen.rows() - 1;
        screen.line(row - 1, Color::Blue);
        // The end of what is typed stays in sight.
        let room = columns - PROMPT.len() - 3;
        let hidden = self.query.chars().count().saturating_sub(room);
        let query: String = self.query.chars().skip(hidden).collect();
        screen.print(1, row, Color::LightBlue, PROMPT);
        screen.print(1 + PROMPT.len(), row, Color::White, &query);
        screen.cursor = Some((1 + PROMPT.len() + query.chars().count(), row));
        if self.entering.as_ref().is_some_and(|(since, _)| since.elapsed() > PATIENCE) {
            wait(screen, "PLEASE WAIT");
        }
    }

    fn key(&mut self, key: Key, context: &mut Context) -> Action {
        if self.entering.is_some() {
            return Action::Stay;
        }
        let rows = context.rows - ABOVE - BELOW;
        let last = self.ids.len().saturating_sub(1);
        match key {
            Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Down => self.selected = (self.selected + 1).min(last),
            Key::PageUp | Key::Left => {
                self.selected = self.selected.saturating_sub(rows);
                self.top = self.top.saturating_sub(rows);
            }
            Key::PageDown | Key::Right => {
                self.selected = (self.selected + rows).min(last);
                self.top += rows;
            }
            Key::Home => self.selected = 0,
            Key::End => self.selected = last,
            Key::Enter => return self.open(context),
            Key::Escape => return self.back(context),
            Key::Char(c) => {
                self.query.push(c);
                self.search(context);
            }
            Key::Backspace => {
                if self.query.pop().is_some() {
                    self.search(context);
                }
            }
        }
        self.top = self.first(rows);
        Action::Stay
    }

    fn tick(&mut self, context: &mut Context) -> Action {
        let Some(done) = self.entering.as_ref().and_then(|(_, job)| job.poll()) else {
            return Action::Stay;
        };
        self.entering = None;
        let entered = done.and_then(|(navigator, entered)| {
            context.navigator = Some(navigator);
            entered
        });
        match entered {
            Ok(()) => Action::Replace(Box::new(Self::new(context))),
            Err(e) => Action::Push(Box::new(Message::new("ERROR", &format!("{e:#}")))),
        }
    }

    fn is_busy(&self) -> bool {
        self.entering.is_some()
    }
}
