//! A terminal in VR, on the monitor in place of a demo, or in a window of its own.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use alacritty_terminal::event::{Event as TermEvent, EventListener};
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, TermMode};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Processor, Rgb};
use alacritty_terminal::{Term, term};
use tokio::sync::mpsc::UnboundedSender;

use super::*;
use crate::ssh::{Connection, Event};
use super::pages::SshRequest;
use super::scene::Colors;

const FONT: &[u8] = include_bytes!("../../../fonts/JetBrainsMonoNerdFontMono-Regular.ttf");

/// How the text lies in the picture.
pub(super) struct Layout {
    columns: usize,
    lines: usize,
    /// Of a character, in pixels.
    cell: (usize, usize),
    /// Around the text, in pixels.
    border: (usize, usize),
    /// In a window, not on the monitor.
    floats: bool,
}

/// Few characters, to be readable across the desk. The frame hides the picture's edges.
const MONITOR: Layout = Layout { columns: 50, lines: 25, cell: (12, 18), border: (24, 18), floats: false };
pub(super) const WINDOW: Layout = Layout { columns: 100, lines: 30, cell: (16, 34), border: (16, 16), floats: true };

impl Layout {
    pub(super) const fn pixels(&self) -> (usize, usize) {
        let (columns, lines) = (self.columns * self.cell.0, self.lines * self.cell.1);
        (columns + 2 * self.border.0, lines + 2 * self.border.1)
    }

    /// The first pixel of a character.
    fn corner(&self, column: usize, line: usize) -> usize {
        let row = self.border.1 + line * self.cell.1;
        row * self.pixels().0 + self.border.0 + column * self.cell.0
    }
}

const ASPECT: f32 = 4.0 / 3.0;
const FRAME_RATE: f64 = 60.0;

const FOREGROUND: Rgb = rgb(0xd8d8d8);
const BACKGROUND: Rgb = rgb(0x000000);
const COLORS: [Rgb; 16] = [
    rgb(0x000000), rgb(0xd04040), rgb(0x50b050), rgb(0xc8a040),
    rgb(0x5080e0), rgb(0xb060c0), rgb(0x40b0b8), rgb(0xc0c0c0),
    rgb(0x707070), rgb(0xff7070), rgb(0x80e080), rgb(0xffe070),
    rgb(0x80b0ff), rgb(0xe090f0), rgb(0x80e8f0), rgb(0xffffff),
];

const fn rgb(hex: u32) -> Rgb {
    Rgb { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8 }
}

/// xterm's color `index`, or one of [`NamedColor`]'s.
fn color(index: usize) -> Rgb {
    const DIM: usize = NamedColor::DimBlack as usize;
    match index {
        0..16 => COLORS[index],
        16..232 => {
            let part = |n: usize| match n % 6 {
                0 => 0,
                n => (55 + n * 40) as u8,
            };
            let n = index - 16;
            Rgb { r: part(n / 36), g: part(n / 6), b: part(n) }
        }
        232..256 => {
            let level = (8 + (index - 232) * 10) as u8;
            Rgb { r: level, g: level, b: level }
        }
        n if n == NamedColor::Background as usize => BACKGROUND,
        n if (DIM..DIM + 8).contains(&n) => dim(COLORS[n - DIM]),
        n if n == NamedColor::DimForeground as usize => dim(FOREGROUND),
        _ => FOREGROUND,
    }
}

fn dim(color: Rgb) -> Rgb {
    let part = |c: u8| (c as u16 * 2 / 3) as u8;
    Rgb { r: part(color.r), g: part(color.g), b: part(color.b) }
}

/// Sends what the terminal answers to the programs in it.
struct Replies(UnboundedSender<Vec<u8>>);

impl EventListener for Replies {
    fn send_event(&self, event: TermEvent) {
        let reply = match event {
            TermEvent::PtyWrite(text) => text,
            TermEvent::ColorRequest(index, format) => format(color(index)),
            _ => return,
        };
        let _ = self.0.send(reply.into_bytes());
    }
}

/// The characters drawn so far, as how much of each pixel they cover.
struct Glyphs {
    font: FontRef<'static>,
    cell: (usize, usize),
    scale: PxScale,
    drawn: HashMap<char, Vec<u8>>,
}

impl Glyphs {
    fn new(cell: (usize, usize)) -> Self {
        let font = FontRef::try_from_slice(FONT).expect("the terminal's font");
        let advance = font.h_advance_unscaled(font.glyph_id('M')) / font.height_unscaled();
        let scale = PxScale {
            x: cell.0 as f32 / advance,
            y: cell.1 as f32,
        };
        Self {
            font,
            cell,
            scale,
            drawn: HashMap::new(),
        }
    }

    fn get(&mut self, c: char) -> &[u8] {
        let (width, height) = self.cell;
        self.drawn.entry(c).or_insert_with(|| {
            let mut cover = vec![0; width * height];
            let base = self.font.as_scaled(self.scale).ascent();
            let glyph = self.font.glyph_id(c);
            let glyph = glyph.with_scale_and_position(self.scale, ab_glyph::point(0.0, base));
            if let Some(outline) = self.font.outline_glyph(glyph) {
                let min = outline.px_bounds().min;
                outline.draw(|x, y, amount| {
                    let (x, y) = (x as i32 + min.x as i32, y as i32 + min.y as i32);
                    if (0..width as i32).contains(&x) && (0..height as i32).contains(&y) {
                        cover[y as usize * width + x as usize] = (amount.min(1.0) * 255.0) as u8;
                    }
                });
            }
            cover
        })
    }
}

/// How a character looks.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    c: char,
    ink: Rgb,
    paper: Rgb,
    underlined: bool,
    struck: bool,
}

pub(super) struct Terminal {
    pub(super) layout: &'static Layout,
    connection: Connection,
    input: UnboundedSender<Vec<u8>>,
    term: Term<Replies>,
    parser: Processor,
    glyphs: Glyphs,
    pixels: Vec<u32>,
    /// What `pixels` has.
    drawn: Vec<Option<Look>>,
    dirty: bool,
    /// Held on the keyboard in the room.
    held: egui::Modifiers,
}

impl Terminal {
    fn new(connection: Connection, layout: &'static Layout) -> Self {
        let (width, height) = layout.pixels();
        let input = connection.input();
        let term = Term::new(
            Config::default(),
            &TermSize::new(layout.columns, layout.lines),
            Replies(input.clone()),
        );
        Self {
            layout,
            connection,
            input,
            term,
            parser: Processor::new(),
            glyphs: Glyphs::new(layout.cell),
            pixels: vec![mix(BACKGROUND, BACKGROUND, 0); width * height],
            drawn: vec![None; layout.columns * layout.lines],
            dirty: true,
            held: egui::Modifiers::NONE,
        }
    }

    fn output(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
        self.dirty = true;
    }

    pub(super) fn floats(&self) -> bool {
        self.layout.floats
    }

    pub(super) fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// Scroll `lines` up into what was there before.
    pub(super) fn scroll(&mut self, lines: i32) {
        if lines != 0 {
            self.term.scroll_display(Scroll::Delta(lines));
            self.dirty = true;
        }
    }

    /// The rows of pixels that changed.
    pub(super) fn draw(&mut self) -> Option<std::ops::Range<usize>> {
        // A program that began a synchronized update and did not end it.
        let late = self.parser.sync_timeout().sync_timeout();
        if late.is_some_and(|at| at <= Instant::now()) {
            self.parser.stop_sync(&mut self.term);
            self.dirty = true;
        }
        if !std::mem::take(&mut self.dirty) {
            return None;
        }
        let layout = self.layout;
        let (width, _) = layout.pixels();
        let mut lines: Option<(usize, usize)> = None;
        let content = self.term.renderable_content();
        let scrolled = content.display_offset;
        let cursor = (content.cursor.shape != CursorShape::Hidden)
            .then(|| term::point_to_viewport(scrolled, content.cursor.point))
            .flatten();
        let find = |color: Color, bold: bool| match color {
            Color::Spec(rgb) => rgb,
            Color::Named(name) if bold => named(content.colors, name.to_bright() as usize),
            Color::Named(name) => named(content.colors, name as usize),
            Color::Indexed(index) => named(content.colors, index as usize),
        };
        for cell in content.display_iter {
            let Some(at) = term::point_to_viewport(scrolled, cell.point) else {
                continue;
            };
            let mut ink = find(cell.fg, cell.flags.contains(Flags::BOLD));
            let mut paper = find(cell.bg, false);
            if cell.flags.contains(Flags::DIM) {
                ink = dim(ink);
            }
            if cell.flags.contains(Flags::INVERSE) != (cursor == Some(at)) {
                std::mem::swap(&mut ink, &mut paper);
            }
            let hidden = cell.flags.intersects(Flags::HIDDEN | Flags::WIDE_CHAR_SPACER);
            let look = Look {
                c: if hidden { ' ' } else { cell.c },
                ink,
                paper,
                underlined: cell.flags.intersects(Flags::ALL_UNDERLINES),
                struck: cell.flags.contains(Flags::STRIKEOUT),
            };
            let drawn = &mut self.drawn[at.line * layout.columns + at.column.0];
            if drawn.replace(look) == Some(look) {
                continue;
            }
            let (first, last) = lines.unwrap_or((at.line, at.line));
            lines = Some((first.min(at.line), last.max(at.line)));
            let start = layout.corner(at.column.0, at.line);
            for (y, cover) in self.glyphs.get(look.c).chunks(layout.cell.0).enumerate() {
                let line = (look.underlined && y == layout.cell.1 - 2)
                    || (look.struck && y == layout.cell.1 / 2);
                let row = &mut self.pixels[start + y * width..][..layout.cell.0];
                for (pixel, cover) in row.iter_mut().zip(cover) {
                    *pixel = mix(paper, ink, if line { 255 } else { *cover });
                }
            }
        }
        let row = |line| layout.border.1 + line * layout.cell.1;
        lines.map(|(first, last)| row(first)..row(last + 1))
    }

    /// Type a key.
    fn key(&mut self, code: Option<KeyCode>, text: Option<char>, modifiers: egui::Modifiers) {
        if modifiers.shift
            && let Some(by) = match code {
                Some(KeyCode::PageUp) => Some(Scroll::PageUp),
                Some(KeyCode::PageDown) => Some(Scroll::PageDown),
                _ => None,
            }
        {
            self.term.scroll_display(by);
            self.dirty = true;
            return;
        }
        let cursor = self.term.mode().contains(TermMode::APP_CURSOR);
        if let Some(bytes) = bytes(code, text, modifiers, cursor) {
            self.term.scroll_display(Scroll::Bottom);
            self.dirty = true;
            let _ = self.input.send(bytes);
        }
    }

    /// Press a key of the keyboard in the room, or let it go. It has a US layout.
    fn room_key(&mut self, key: libretro::retro_key, down: bool) {
        use libretro::*;
        match key {
            RETROK_LSHIFT | RETROK_RSHIFT => self.held.shift = down,
            RETROK_LCTRL | RETROK_RCTRL => self.held.ctrl = down,
            RETROK_LALT | RETROK_RALT => self.held.alt = down,
            _ if down => {
                let code = match key {
                    RETROK_RETURN | RETROK_KP_ENTER => Some(KeyCode::Enter),
                    RETROK_BACKSPACE => Some(KeyCode::Backspace),
                    RETROK_TAB => Some(KeyCode::Tab),
                    RETROK_ESCAPE => Some(KeyCode::Escape),
                    RETROK_DELETE => Some(KeyCode::Delete),
                    RETROK_UP => Some(KeyCode::ArrowUp),
                    RETROK_DOWN => Some(KeyCode::ArrowDown),
                    RETROK_LEFT => Some(KeyCode::ArrowLeft),
                    RETROK_RIGHT => Some(KeyCode::ArrowRight),
                    RETROK_F1 => Some(KeyCode::F1),
                    RETROK_F2 => Some(KeyCode::F2),
                    RETROK_F3 => Some(KeyCode::F3),
                    RETROK_F4 => Some(KeyCode::F4),
                    RETROK_F5 => Some(KeyCode::F5),
                    RETROK_F6 => Some(KeyCode::F6),
                    RETROK_F7 => Some(KeyCode::F7),
                    RETROK_F8 => Some(KeyCode::F8),
                    RETROK_F9 => Some(KeyCode::F9),
                    RETROK_F10 => Some(KeyCode::F10),
                    _ => None,
                };
                let text = char::from_u32(key as u32).filter(|c| (' '..='~').contains(c));
                let text = text.map(|c| if self.held.shift { shifted(c) } else { c });
                if code.is_some() || text.is_some() {
                    self.key(code, text, self.held);
                }
            }
            _ => {}
        }
    }
}

fn named(colors: &term::color::Colors, index: usize) -> Rgb {
    colors[index].unwrap_or_else(|| color(index))
}

/// A pixel that `ink` covers `cover` of.
fn mix(paper: Rgb, ink: Rgb, cover: u8) -> u32 {
    let part = |a: u8, b: u8| {
        let cover = cover as u32;
        (a as u32 * (255 - cover) + b as u32 * cover) / 255
    };
    u32::from_ne_bytes([
        part(paper.r, ink.r) as u8,
        part(paper.g, ink.g) as u8,
        part(paper.b, ink.b) as u8,
        0xff,
    ])
}

fn shifted(c: char) -> char {
    const FROM: &str = "`1234567890-=[]\\;',./";
    const TO: &str = "~!@#$%^&*()_+{}|:\"<>?";
    match FROM.find(c) {
        Some(at) => TO.as_bytes()[at] as char,
        None => c.to_ascii_uppercase(),
    }
}

/// The letter of a key, for a Ctrl or Alt that kept it from giving a text.
fn letter(code: KeyCode) -> Option<char> {
    let name = format!("{code:?}");
    let mut name = name.strip_prefix("Key")?.chars();
    Some(name.next()?.to_ascii_lowercase())
}

/// What xterm sends for a key.
fn bytes(
    code: Option<KeyCode>,
    text: Option<char>,
    modifiers: egui::Modifiers,
    app_cursor: bool,
) -> Option<Vec<u8>> {
    let egui::Modifiers { shift, ctrl, alt, .. } = modifiers;
    let held = 1 + shift as u8 + 2 * alt as u8 + 4 * ctrl as u8;
    let ended_by = |end: char, plain: &str| match held {
        1 => format!("\x1b{plain}{end}"),
        _ => format!("\x1b[1;{held}{end}"),
    };
    let numbered = |n: u8| match held {
        1 => format!("\x1b[{n}~"),
        _ => format!("\x1b[{n};{held}~"),
    };
    let cursor = |end| ended_by(end, if app_cursor { "O" } else { "[" });
    let escape = if alt { "\x1b" } else { "" };
    let special = code.and_then(|code| {
        Some(match code {
            KeyCode::Enter | KeyCode::NumpadEnter => format!("{escape}\r"),
            KeyCode::Backspace => format!("{escape}\x7f"),
            KeyCode::Tab if shift => "\x1b[Z".into(),
            KeyCode::Tab => "\t".into(),
            KeyCode::Escape => format!("{escape}\x1b"),
            KeyCode::ArrowUp => cursor('A'),
            KeyCode::ArrowDown => cursor('B'),
            KeyCode::ArrowRight => cursor('C'),
            KeyCode::ArrowLeft => cursor('D'),
            KeyCode::Home => cursor('H'),
            KeyCode::End => cursor('F'),
            KeyCode::Insert => numbered(2),
            KeyCode::Delete => numbered(3),
            KeyCode::PageUp => numbered(5),
            KeyCode::PageDown => numbered(6),
            KeyCode::F1 => ended_by('P', "O"),
            KeyCode::F2 => ended_by('Q', "O"),
            KeyCode::F3 => ended_by('R', "O"),
            KeyCode::F4 => ended_by('S', "O"),
            KeyCode::F5 => numbered(15),
            KeyCode::F6 => numbered(17),
            KeyCode::F7 => numbered(18),
            KeyCode::F8 => numbered(19),
            KeyCode::F9 => numbered(20),
            KeyCode::F10 => numbered(21),
            KeyCode::F11 => numbered(23),
            KeyCode::F12 => numbered(24),
            _ => return None,
        })
    });
    if let Some(special) = special {
        return Some(special.into_bytes());
    }
    let c = text.or_else(|| code.filter(|_| ctrl || alt).and_then(letter))?;
    let mut out = Vec::new();
    // AltGr can be an Alt too, but gives a sign.
    if alt && c.is_ascii_alphanumeric() {
        out.push(0x1b);
    }
    match c {
        ' ' | '@' if ctrl => out.push(0),
        'a'..='z' | 'A'..='Z' | '['..='_' if ctrl => out.push(c as u8 & 0x1f),
        _ => out.extend(c.encode_utf8(&mut [0; 4]).bytes()),
    }
    Some(out)
}

impl VrApp {
    /// What the phone asked for.
    pub(super) fn ssh_request(&mut self, request: SshRequest) {
        match request {
            SshRequest::Connect { target, password, floats } => {
                let layout = if floats { &WINDOW } else { &MONITOR };
                let size = (layout.columns as u32, layout.lines as u32);
                let dir = crate::ssh::dir();
                self.connecting = Some((Connection::open(target, password, size, dir), layout));
            }
            SshRequest::Trust => {
                if let Some((connection, _)) = self.connecting.as_mut() {
                    connection.trust();
                }
            }
            SshRequest::Cancel => self.connecting = None,
            SshRequest::Disconnect => self.close_terminal(),
        }
    }

    pub(super) fn step_terminal(&mut self) {
        while let Some(event) = self.connecting.as_mut().and_then(|(c, _)| c.poll()) {
            match event {
                Event::Unknown(fingerprint) => self.pages.ssh_unknown(fingerprint),
                Event::Open => {
                    if let Some((connection, layout)) = self.connecting.take() {
                        self.start_terminal(connection, layout);
                    }
                }
                Event::Output(_) => {}
                Event::Closed(error) => {
                    self.connecting = None;
                    self.pages.ssh_failed(error.unwrap_or_default());
                }
            }
        }
        let Some(terminal) = self.terminal.as_mut() else {
            return;
        };
        while let Some(event) = terminal.connection.poll() {
            match event {
                Event::Output(bytes) => terminal.output(&bytes),
                Event::Closed(error) => {
                    self.close_terminal();
                    if let Some(error) = error {
                        self.player.ui.error(&error);
                    }
                    return;
                }
                Event::Unknown(_) | Event::Open => {}
            }
        }
        let has_frame = self.player.gfx.as_ref().is_some_and(|gfx| gfx.has_frame);
        if !terminal.floats() && (terminal.draw().is_some() || !has_frame) {
            let (width, height) = terminal.layout.pixels();
            self.player.show((width as u32, height as u32), ASPECT, &terminal.pixels);
            self.colors = Some(Colors::new(width, height, &terminal.pixels));
        }
    }

    fn close_terminal(&mut self) {
        if self.terminal.as_ref().is_some_and(Terminal::floats) {
            self.terminal = None;
            self.pages.ssh_open = false;
            self.player.ui.emulator_keys = self.player.core.is_some();
        } else {
            self.player.stop();
            self.sync();
        }
    }

    fn start_terminal(&mut self, connection: Connection, layout: &'static Layout) {
        let terminal = Terminal::new(connection, layout);
        if terminal.floats() {
            // Their releases go to the terminal.
            for code in self.player.input.pressed.keys().copied().collect::<Vec<_>>() {
                self.player.key(code, None, false);
            }
            let input = &mut self.player.input;
            (input.shift, input.ctrl, input.alt) = (false, false, false);
            self.pages.ssh_opened(&mut self.player.ui);
            self.player.ui.emulator_keys = true;
            self.terminal = Some(terminal);
            return;
        }
        self.player.unload();
        self.sync();
        self.player.ui.playing = None;
        self.player.ui.info("");
        self.pages.ssh_opened(&mut self.player.ui);
        self.player.ui.emulator_keys = true;
        self.player.frame_time = Duration::from_secs_f64(1.0 / FRAME_RATE);
        self.terminal = Some(terminal);
    }

    /// Whether a key was for the terminal.
    pub(super) fn terminal_key(
        &mut self,
        code: Option<KeyCode>,
        logical: &Key,
        text: Option<char>,
        modifiers: egui::Modifiers,
        down: bool,
    ) -> bool {
        let back = *logical == Key::Named(NamedKey::BrowserBack);
        if back || media::from_key(logical).is_some() || self.player.ui.takes_input() {
            return false;
        }
        let Some(terminal) = self.terminal.as_mut() else {
            return false;
        };
        if down {
            let typed = match logical {
                Key::Character(c) => c.chars().next().filter(|c| !c.is_control()),
                _ => None,
            };
            terminal.key(code, text.or(typed), modifiers);
        }
        true
    }

    /// Whether a key of the keyboard in the room was for the terminal. With that in a window it
    /// is still the emulator's own.
    pub(super) fn terminal_room_key(&mut self, key: libretro::retro_key, down: bool) -> bool {
        let emulates = self.player.core.is_some();
        let terminal = self.terminal.as_mut().filter(|terminal| !terminal.floats() || !emulates);
        terminal.map(|terminal| terminal.room_key(key, down)).is_some()
    }
}

#[cfg(test)]
#[path = "../../tests/terminal_tests.rs"]
mod tests;
