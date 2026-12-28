//! A terminal on the VR monitor, in place of a demo.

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
use crate::ui::SshRequest;

const FONT: &[u8] = include_bytes!("../../fonts/JetBrainsMonoNerdFontMono-Regular.ttf");
/// Few, to be readable on a monitor across the desk.
const COLUMNS: usize = 50;
const LINES: usize = 25;
/// Of a character, in pixels.
const CELL: (usize, usize) = (12, 18);
/// Around the text, as the monitor's frame hides the picture's edges.
const BORDER: (usize, usize) = (24, 18);
const WIDTH: usize = COLUMNS * CELL.0 + 2 * BORDER.0;
const HEIGHT: usize = LINES * CELL.1 + 2 * BORDER.1;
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
    scale: PxScale,
    drawn: HashMap<char, Vec<u8>>,
}

impl Glyphs {
    fn new() -> Self {
        let font = FontRef::try_from_slice(FONT).expect("the terminal's font");
        let advance = font.h_advance_unscaled(font.glyph_id('M')) / font.height_unscaled();
        let scale = PxScale {
            x: CELL.0 as f32 / advance,
            y: CELL.1 as f32,
        };
        Self {
            font,
            scale,
            drawn: HashMap::new(),
        }
    }

    fn get(&mut self, c: char) -> &[u8] {
        self.drawn.entry(c).or_insert_with(|| {
            let mut cover = vec![0; CELL.0 * CELL.1];
            let base = self.font.as_scaled(self.scale).ascent();
            let glyph = self.font.glyph_id(c);
            let glyph = glyph.with_scale_and_position(self.scale, ab_glyph::point(0.0, base));
            if let Some(outline) = self.font.outline_glyph(glyph) {
                let min = outline.px_bounds().min;
                outline.draw(|x, y, amount| {
                    let (x, y) = (x as i32 + min.x as i32, y as i32 + min.y as i32);
                    if (0..CELL.0 as i32).contains(&x) && (0..CELL.1 as i32).contains(&y) {
                        cover[y as usize * CELL.0 + x as usize] = (amount.min(1.0) * 255.0) as u8;
                    }
                });
            }
            cover
        })
    }
}

pub(super) struct Terminal {
    connection: Connection,
    input: UnboundedSender<Vec<u8>>,
    term: Term<Replies>,
    parser: Processor,
    glyphs: Glyphs,
    pixels: Vec<u32>,
    dirty: bool,
    /// Held on the keyboard in the room.
    held: egui::Modifiers,
}

impl Terminal {
    fn new(connection: Connection) -> Self {
        let input = connection.input();
        let term = Term::new(
            Config::default(),
            &TermSize::new(COLUMNS, LINES),
            Replies(input.clone()),
        );
        Self {
            connection,
            input,
            term,
            parser: Processor::new(),
            glyphs: Glyphs::new(),
            pixels: vec![mix(BACKGROUND, BACKGROUND, 0); WIDTH * HEIGHT],
            dirty: true,
            held: egui::Modifiers::NONE,
        }
    }

    fn output(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
        self.dirty = true;
    }

    /// Whether the pixels changed.
    fn draw(&mut self) -> bool {
        // A program that began a synchronized update and did not end it.
        let late = self.parser.sync_timeout().sync_timeout();
        if late.is_some_and(|at| at <= Instant::now()) {
            self.parser.stop_sync(&mut self.term);
            self.dirty = true;
        }
        if !std::mem::take(&mut self.dirty) {
            return false;
        }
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
            let cover = self.glyphs.get(if hidden { ' ' } else { cell.c });
            let start = corner(at.column.0, at.line);
            for (y, cover) in cover.chunks(CELL.0).enumerate() {
                let line = (cell.flags.intersects(Flags::ALL_UNDERLINES) && y == CELL.1 - 2)
                    || (cell.flags.contains(Flags::STRIKEOUT) && y == CELL.1 / 2);
                let row = &mut self.pixels[start + y * WIDTH..][..CELL.0];
                for (pixel, cover) in row.iter_mut().zip(cover) {
                    *pixel = mix(paper, ink, if line { 255 } else { *cover });
                }
            }
        }
        true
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

/// The first pixel of a cell.
fn corner(column: usize, line: usize) -> usize {
    (BORDER.1 + line * CELL.1) * WIDTH + BORDER.0 + column * CELL.0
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

impl App {
    /// What the phone asked for.
    pub(super) fn ssh_request(&mut self, request: SshRequest) {
        match request {
            SshRequest::Connect { target, password } => {
                let size = (COLUMNS as u32, LINES as u32);
                let dir = crate::ui::ssh_dir();
                self.connecting = Some(Connection::open(target, password, size, dir));
            }
            SshRequest::Trust => {
                if let Some(connection) = self.connecting.as_mut() {
                    connection.trust();
                }
            }
            SshRequest::Cancel => self.connecting = None,
            SshRequest::Disconnect => self.stop(),
        }
    }

    pub(super) fn step_terminal(&mut self) {
        while let Some(event) = self.connecting.as_mut().and_then(Connection::poll) {
            match event {
                Event::Unknown(fingerprint) => self.ui.ssh_unknown(fingerprint),
                Event::Open => {
                    if let Some(connection) = self.connecting.take() {
                        self.start_terminal(connection);
                    }
                }
                Event::Output(_) => {}
                Event::Closed(error) => {
                    self.connecting = None;
                    self.ui.ssh_failed(error.unwrap_or_default());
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
                    self.stop();
                    if let Some(error) = error {
                        self.ui.error(&error);
                    }
                    return;
                }
                Event::Unknown(_) | Event::Open => {}
            }
        }
        if let Some(gfx) = self.gfx.as_mut()
            && (terminal.draw() || !gfx.has_frame)
        {
            gfx.aspect = ASPECT;
            gfx.upload(WIDTH as u32, HEIGHT as u32, &terminal.pixels);
        }
    }

    fn start_terminal(&mut self, connection: Connection) {
        self.unload();
        self.ui.playing = None;
        self.ui.info("");
        self.ui.ssh_opened();
        self.ui.emulator_keys = true;
        self.frame_time = Duration::from_secs_f64(1.0 / FRAME_RATE);
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.zoomed = false;
            gfx.picture = true;
        }
        self.terminal = Some(Terminal::new(connection));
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
        if back || media::from_key(logical).is_some() || self.ui.takes_input() {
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

    /// Whether a key of the keyboard in the room was for the terminal.
    pub(super) fn terminal_room_key(&mut self, key: libretro::retro_key, down: bool) -> bool {
        let terminal = self.terminal.as_mut();
        terminal.map(|terminal| terminal.room_key(key, down)).is_some()
    }
}

#[cfg(test)]
#[path = "../tests/terminal_tests.rs"]
mod tests;
