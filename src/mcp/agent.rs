//! The demarc side of the MCP bridge: carries out one request at a time.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::render::view::screenshot::ScreenshotCaptured;

use super::protocol::{Op, Request, Response, to_line};
use crate::commands::Cmd;
use crate::config::Args;
use crate::remote_control::{Action, Remote, key_names};

/// Where responses go. Cloned into screenshot observers, which answer late.
#[derive(Clone)]
struct Replies(Arc<Mutex<Box<dyn Write + Send>>>);

impl Replies {
    fn new(out: impl Write + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Box::new(out))))
    }

    /// A failed write is ignored: the reader notices the lost bridge.
    fn send(&self, id: u64, result: Result<(), String>) {
        let mut out = self.0.lock().unwrap_or_else(|e| e.into_inner());
        _ = out.write_all(to_line(&Response { id, result }).as_bytes());
    }
}

/// A request that is answered some frames after it arrived.
struct Pending {
    id: u64,
    frames: u32,
    release: Option<KeyCode>,
}

struct Agent {
    requests: Receiver<Request>,
    queue: VecDeque<Request>,
    replies: Replies,
    pending: Option<Pending>,
    keys: HashMap<String, KeyCode>,
}

impl Agent {
    fn new(requests: Receiver<Request>, replies: Replies) -> Self {
        Self {
            requests,
            queue: VecDeque::new(),
            replies,
            pending: None,
            keys: key_names(),
        }
    }

    /// Run one frame. `apply` gets the id of the request behind each action, and
    /// has to answer `Action::Screenshot` itself.
    fn update(&mut self, mut apply: impl FnMut(u64, Action) -> Result<(), String>) {
        loop {
            match self.requests.try_recv() {
                Ok(request) => self.queue.push_back(request),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    _ = apply(0, Action::Quit);
                    return;
                }
            }
        }

        if let Some(mut pending) = self.pending.take() {
            pending.frames -= 1;
            if pending.frames > 0 {
                self.pending = Some(pending);
                return;
            }
            let result = match pending.release {
                Some(key) => apply(pending.id, Action::KeyUp(key)),
                None => Ok(()),
            };
            self.replies.send(pending.id, result);
            return;
        }

        let Some(Request { id, op }) = self.queue.pop_front() else {
            return;
        };
        match self.start(id, op, &mut apply) {
            Ok(true) => self.replies.send(id, Ok(())),
            Ok(false) => {}
            Err(e) => self.replies.send(id, Err(e)),
        }
    }

    /// True if the request is finished already, false if it is answered later.
    fn start(
        &mut self,
        id: u64,
        op: Op,
        apply: &mut impl FnMut(u64, Action) -> Result<(), String>,
    ) -> Result<bool, String> {
        match op {
            Op::KeyDown { key } => apply(id, Action::KeyDown(self.key(&key)?))?,
            Op::KeyUp { key } => apply(id, Action::KeyUp(self.key(&key)?))?,
            Op::PressKey { key, frames } => {
                let key = self.key(&key)?;
                apply(id, Action::KeyDown(key))?;
                self.pending = Some(Pending {
                    id,
                    frames: frames.max(1),
                    release: Some(key),
                });
                return Ok(false);
            }
            Op::SendCmd { cmd } => {
                let cmd = Cmd::from_name(&cmd).ok_or_else(|| {
                    format!("unknown command {cmd:?}, expected one of {:?}", Cmd::ALL)
                })?;
                apply(id, Action::Cmd(cmd))?;
            }
            Op::WaitFrames { n: 0 } => {}
            Op::WaitFrames { n } => {
                self.pending = Some(Pending {
                    id,
                    frames: n,
                    release: None,
                });
                return Ok(false);
            }
            Op::Screenshot { path } => {
                apply(id, Action::Screenshot(path))?;
                return Ok(false);
            }
            Op::LoadDemo { id: demo } => apply(id, Action::LoadDemo(demo))?,
            Op::HeapStats { path } => super::memory::write_heap_stats(&path)?,
            Op::HeapProfile { path } => super::memory::dump_heap_profile(&path)?,
            Op::Quit => apply(id, Action::Quit)?,
        }
        Ok(true)
    }

    fn key(&self, name: &str) -> Result<KeyCode, String> {
        self.keys.get(name).copied().ok_or_else(|| {
            let mut names: Vec<_> = self.keys.keys().map(String::as_str).collect();
            names.sort_unstable();
            format!("unknown key {name:?}, expected one of: {}", names.join(" "))
        })
    }
}

fn save_png(captured: &ScreenshotCaptured, path: &Path) -> Result<(), String> {
    captured
        .image
        .clone()
        .try_into_dynamic()
        .map_err(|e| e.to_string())?
        // Alpha carries brightness, not transparency.
        .to_rgb8()
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| format!("saving {}: {e}", path.display()))
}

fn read_requests(stream: TcpStream, requests: Sender<Request>) {
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        match serde_json::from_str(&line) {
            Ok(request) => {
                if requests.send(request).is_err() {
                    return;
                }
            }
            Err(e) => {
                error!("MCP: bad request {line:?}: {e}");
                return;
            }
        }
    }
}

/// `Receiver` is not `Sync`, so this is a non-send resource.
struct McpAgent(Agent);

fn connect(world: &mut World) {
    let Some(addr) = world.resource::<Args>().mcp_connect else {
        return;
    };
    let streams = TcpStream::connect(addr).and_then(|stream| {
        _ = stream.set_nodelay(true);
        Ok((stream.try_clone()?, stream))
    });
    match streams {
        Ok((input, output)) => {
            let (sender, requests) = channel();
            std::thread::spawn(move || read_requests(input, sender));
            world.insert_non_send(McpAgent(Agent::new(requests, Replies::new(output))));
        }
        Err(e) => {
            error!("MCP: connecting to {addr}: {e}");
            world.write_message(AppExit::error());
        }
    }
}

fn run_agent(agent: Option<NonSendMut<McpAgent>>, mut remote: Remote) {
    let Some(mut agent) = agent else { return };
    let replies = agent.0.replies.clone();
    agent.0.update(|id, action| match action {
        Action::Screenshot(path) => {
            let replies = replies.clone();
            let shot = remote.capture();
            remote
                .commands
                .spawn(shot)
                .observe(move |captured: On<ScreenshotCaptured>| {
                    replies.send(id, save_png(&captured, &path));
                });
            Ok(())
        }
        action => remote.apply(action).map(|_| ()),
    });
}

pub struct McpAgentPlugin;

impl Plugin for McpAgentPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, connect);
        app.add_systems(PreUpdate, run_agent.before(InputSystems));
    }
}

#[cfg(test)]
#[path = "tests/agent_tests.rs"]
mod tests;
