//! Pages that are a box over the page below.

use database::emu_file::EmuFile;

use crate::page::{Action, Context, Key, Page};
use crate::screen::{Color, Screen, cut, wrap};

const PAPER: Color = Color::Blue;
const WIDTH: usize = 36;

/// Draw a box with `title`, `text`, and in its last row the `choices`: their name, and whether they can be chosen.
fn popup(screen: &mut Screen, title: &str, text: &[(Color, String)], choices: &[(&str, bool)], selected: usize) {
    let width = WIDTH.min(screen.columns());
    let text = &text[..text.len().min(screen.rows().saturating_sub(5))];
    let height = text.len() + 4;
    let (left, top) = ((screen.columns() - width) / 2, screen.rows().saturating_sub(height) / 2);
    screen.frame(left, top, width, height, Color::LightBlue, PAPER);
    screen.print(left + 2, top, Color::White, &format!(" {title} "));
    for (row, (ink, line)) in text.iter().enumerate() {
        screen.print(left + 2, top + 1 + row, *ink, &cut(line, width - 4));
    }
    let mut column = left + 2;
    for (i, (name, can)) in choices.iter().enumerate() {
        let name = format!(" {name} ");
        let row = top + height - 2;
        screen.print(column, row, if *can { Color::White } else { Color::Grey }, &name);
        if i == selected {
            screen.reverse(column, row, name.len());
        }
        column += name.len() + 2;
    }
    screen.cursor = None;
}

/// A small box that says what is going on.
pub(crate) fn wait(screen: &mut Screen, text: &str) {
    let width = text.chars().count() + 4;
    let (left, top) = (screen.columns().saturating_sub(width) / 2, screen.rows() / 2 - 1);
    screen.frame(left, top, width, 3, Color::LightBlue, PAPER);
    screen.print(left + 2, top + 1, Color::White, text);
    screen.cursor = None;
}

fn lines(ink: Color, text: &str) -> impl Iterator<Item = (Color, String)> {
    wrap(text, WIDTH - 4).into_iter().map(move |line| (ink, line))
}

/// Something to read.
pub(crate) struct Message {
    title: &'static str,
    text: Vec<(Color, String)>,
}

impl Message {
    pub fn new(title: &'static str, text: &str) -> Self {
        Self { title, text: lines(Color::LightGrey, text).collect() }
    }
}

impl Page for Message {
    fn draw(&self, screen: &mut Screen, _context: &Context) {
        popup(screen, self.title, &self.text, &[("OK", true)], 0);
    }

    fn key(&mut self, key: Key, _context: &mut Context) -> Action {
        match key {
            Key::Enter | Key::Escape => Action::Pop,
            _ => Action::Stay,
        }
    }
}

const DOWNLOAD: usize = 0;
const START: usize = 1;

/// A release, and what to do with it.
pub(crate) struct Entry {
    file: EmuFile,
    text: Vec<(Color, String)>,
    selected: usize,
    downloads: bool,
}

impl Entry {
    pub fn new(file: EmuFile, info: &str) -> Self {
        let game = &file.game_info;
        let text = lines(Color::White, game.title)
            .chain(lines(Color::Cyan, game.group))
            .chain(lines(Color::LightGrey, info))
            .collect();
        Self { file, text, selected: DOWNLOAD, downloads: false }
    }
}

impl Page for Entry {
    fn draw(&self, screen: &mut Screen, context: &Context) {
        let choices = [("DOWNLOAD", true), ("START", context.host.can_start())];
        popup(screen, context.site.name, &self.text, &choices, self.selected);
        if self.downloads {
            wait(screen, "DOWNLOADING...");
        }
    }

    fn key(&mut self, key: Key, context: &mut Context) -> Action {
        if self.downloads {
            return Action::Stay;
        }
        match key {
            Key::Escape => return Action::Pop,
            Key::Left | Key::Up => self.selected = DOWNLOAD,
            Key::Right | Key::Down if context.host.can_start() => self.selected = START,
            Key::Enter if self.selected == START => {
                context.host.start(&self.file);
                return Action::Pop;
            }
            Key::Enter => {
                context.host.download(&self.file);
                self.downloads = true;
            }
            _ => {}
        }
        Action::Stay
    }

    fn tick(&mut self, context: &mut Context) -> Action {
        if !self.downloads {
            return Action::Stay;
        }
        match context.host.poll() {
            Some(Ok(text)) => Action::Replace(Box::new(Message::new("DOWNLOAD", &text))),
            Some(Err(e)) => Action::Replace(Box::new(Message::new("ERROR", &format!("{e:#}")))),
            None => Action::Stay,
        }
    }

    fn is_busy(&self) -> bool {
        self.downloads
    }
}
