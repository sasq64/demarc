//! The BBS in a window: `demarc-bbs [csdb.txt]`. With `--keys`, `--text` or `--shot` it has none.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow, bail};
use bbs::disk::Downloader;
use bbs::{Bbs, CSDB, Key, font};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

const USAGE: &str = "demarc-bbs [csdb.txt] [--local <dir>] [--keys <keys>] [--text] [--shot <png>]";
const SIZE: (usize, usize) = (40, 25);
const TICK: Duration = Duration::from_millis(20);
const BLINK: Duration = Duration::from_millis(330);

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    let mut db = PathBuf::from("demodb/csdb.txt");
    let (mut local, mut keys, mut text, mut shot) = (None, None, false, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().context(USAGE);
        match arg.as_str() {
            "--local" => local = Some(PathBuf::from(value()?)),
            "--keys" => keys = Some(value()?),
            "--text" => text = true,
            "--shot" => shot = Some(value()?),
            _ if arg.starts_with('-') => bail!(USAGE),
            _ => db = arg.into(),
        }
    }
    let local = local.unwrap_or_else(database::playlists::local_dir);
    let mut bbs = Bbs::new(&CSDB, SIZE, Box::new(Downloader::new(local)), move || bbs::load_db(&db));
    if keys.is_none() && !text && shot.is_none() {
        return window(bbs);
    }
    for key in parse(&keys.unwrap_or_default())? {
        let start = Instant::now();
        bbs.key(key);
        tracing::info!("{key:?}: {:?}", start.elapsed());
        while bbs.is_busy() {
            std::thread::sleep(Duration::from_millis(5));
            bbs.tick();
        }
    }
    if text {
        print!("{}", bbs.screen().text());
    }
    if let Some(path) = shot {
        let (width, height) = font::size(bbs.screen());
        let pixels = font::draw(bbs.screen(), true);
        let rgb = pixels.iter().flat_map(|pixel| pixel.to_be_bytes()[1..].to_vec()).collect();
        image::RgbImage::from_raw(width as u32, height as u32, rgb).context("a picture")?.save(path)?;
    }
    Ok(())
}

/// The keys in a text like `<down><enter>turrican`.
fn parse(text: &str) -> Result<Vec<Key>> {
    let mut keys = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let name = rest.strip_prefix('<').and_then(|rest| rest.split_once('>'));
        let Some((name, after)) = name else {
            keys.push(Key::Char(c));
            rest = &rest[c.len_utf8()..];
            continue;
        };
        keys.push(match name {
            "enter" => Key::Enter,
            "esc" => Key::Escape,
            "backspace" => Key::Backspace,
            "up" => Key::Up,
            "down" => Key::Down,
            "left" => Key::Left,
            "right" => Key::Right,
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "home" => Key::Home,
            "end" => Key::End,
            _ => bail!("No key is called <{name}>"),
        });
        rest = after;
    }
    Ok(keys)
}

type Surface = softbuffer::Surface<Rc<Window>, Rc<Window>>;

struct App {
    bbs: Bbs,
    window: Option<(Rc<Window>, Surface)>,
    start: Instant,
    /// What the window has.
    shown: Vec<u32>,
}

fn window(bbs: Bbs) -> Result<()> {
    let mut app = App { bbs, window: None, start: Instant::now(), shown: Vec::new() };
    Ok(EventLoop::new()?.run_app(&mut app)?)
}

impl App {
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let (width, height) = font::size(self.bbs.screen());
        let size = LogicalSize::new(width as f64 * 2.0, height as f64 * 2.0);
        let attributes = Window::default_attributes().with_title("demarc-bbs").with_inner_size(size);
        let window = Rc::new(event_loop.create_window(attributes)?);
        let context = softbuffer::Context::new(window.clone()).map_err(|e| anyhow!("{e}"))?;
        let surface = Surface::new(&context, window.clone()).map_err(|e| anyhow!("{e}"))?;
        self.window = Some((window, surface));
        Ok(())
    }

    fn picture(&self) -> Vec<u32> {
        let is_lit = self.start.elapsed().as_millis() / BLINK.as_millis() % 2 == 0;
        font::draw(self.bbs.screen(), is_lit)
    }

    /// Draw in the middle of the window, a whole number of times as large.
    fn draw(&mut self) -> Result<()> {
        self.shown = self.picture();
        let (width, height) = font::size(self.bbs.screen());
        let Some((window, surface)) = &mut self.window else { return Ok(()) };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return Ok(()) };
        surface.resize(w, h).map_err(|e| anyhow!("{e}"))?;
        let mut buffer = surface.buffer_mut().map_err(|e| anyhow!("{e}"))?;
        let (across, down) = (size.width as usize, size.height as usize);
        let scale = (across / width).min(down / height).max(1);
        let (left, top) = (across.saturating_sub(width * scale) / 2, down.saturating_sub(height * scale) / 2);
        buffer.fill(self.bbs.screen().border.rgb());
        for (y, line) in buffer.chunks_mut(across).skip(top).take(height * scale).enumerate() {
            let row = &self.shown[y / scale * width..][..width];
            for (x, pixel) in line.iter_mut().skip(left).take(width * scale).enumerate() {
                *pixel = row[x / scale];
            }
        }
        buffer.present().map_err(|e| anyhow!("{e}"))
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none()
            && let Err(e) = self.open(event_loop)
        {
            tracing::error!("No window: {e:#}");
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw() {
                    tracing::error!("{e:#}");
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.start = Instant::now();
                match key(&event.logical_key) {
                    Some(key) => self.bbs.key(key),
                    None => {
                        let text = event.text.as_deref().unwrap_or("");
                        text.chars().filter(|c| !c.is_control()).for_each(|c| self.bbs.key(Key::Char(c)));
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.bbs.tick();
        if let Some((window, _)) = &self.window
            && self.picture() != self.shown
        {
            window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + TICK));
    }
}

fn key(key: &winit::keyboard::Key) -> Option<Key> {
    use winit::keyboard::{Key::Named, NamedKey};
    let Named(key) = key else { return None };
    Some(match key {
        NamedKey::Enter => Key::Enter,
        NamedKey::Escape => Key::Escape,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        _ => return None,
    })
}
