use super::{List, Message, wait};
use crate::art;
use crate::page::{Action, Context, Key, Page};
use crate::screen::{Color, Screen};

const PROMPT: &str = "LOGON: ";

#[derive(Default)]
pub(crate) struct Logon {
    name: String,
    /// Enter was pressed.
    waits: bool,
}

impl Page for Logon {
    fn draw(&self, screen: &mut Screen, context: &Context) {
        let (width, height) = art::size(context.site.logo);
        art::draw(screen, screen.columns().saturating_sub(width) / 2, 2, context.site.logo);
        let row = height + 5;
        screen.print(1, row, Color::LightBlue, PROMPT);
        screen.print(1 + PROMPT.len(), row, Color::White, &self.name);
        screen.cursor = Some((1 + PROMPT.len() + self.name.chars().count(), row));
        if self.waits {
            wait(screen, "PLEASE WAIT");
        }
    }

    fn key(&mut self, key: Key, _context: &mut Context) -> Action {
        match key {
            _ if self.waits => {}
            Key::Enter => self.waits = true,
            Key::Char(c) if self.name.chars().count() < 24 => self.name.push(c),
            Key::Backspace => {
                self.name.pop();
            }
            _ => {}
        }
        Action::Stay
    }

    fn tick(&mut self, context: &mut Context) -> Action {
        let loaded = context.loading.as_ref().and_then(|job| job.poll());
        match loaded {
            Some(Ok(navigator)) => {
                context.loading = None;
                context.navigator = Some(navigator);
            }
            Some(Err(e)) => {
                tracing::warn!("{e:#}");
                context.loading = None;
            }
            None => {}
        }
        if !self.waits || context.loading.is_some() {
            return Action::Stay;
        }
        self.waits = false;
        self.name.clear();
        match context.navigator {
            Some(_) => Action::Push(Box::new(List::new(context))),
            None => Action::Push(Box::new(Message::new("ERROR", "The database could not be read"))),
        }
    }

    fn is_busy(&self) -> bool {
        self.waits
    }
}
