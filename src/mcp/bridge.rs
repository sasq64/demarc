//! The MCP server behind `--mcp`. Starts no Bevy app of its own; see [`super`].

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use base64::Engine;
use regex::Regex;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{ErrorData, ServerHandler, ServiceExt, schemars, tool, tool_handler, tool_router};
use serde::Deserialize;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::TcpListener;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tokio::time::timeout;

use super::memory;
use super::protocol::{Op, Request, Response, to_line};
use crate::commands::Cmd;

const MAX_FRAMES: u32 = 3600;
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(60);
const QUIT_TIMEOUT: Duration = Duration::from_secs(5);

const NOT_RUNNING: &str = "demarc is not running; call `launch` first.";

pub(super) type ToolResult = Result<CallToolResult, ErrorData>;

/// A failure is a tool error rather than a protocol one, so the model sees it.
pub(super) fn text_result(result: Result<String, String>) -> ToolResult {
    Ok(match result {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
        Err(text) => CallToolResult::error(vec![ContentBlock::text(text)]),
    })
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LaunchParams {
    /// demarc command line: files to play plus any options, e.g.
    /// ["testdata/c64/quantum.prg", "--shader", "none"]. Paths are relative to the
    /// directory the MCP server was started in.
    #[serde(default)]
    args: Vec<String>,
    /// Render offscreen with no window or audio. Only set this to false if asked to: it
    /// opens a window and plays sound. Dialogs and menus do not exist when headless.
    #[serde(default = "default_headless")]
    headless: bool,
    /// RUST_LOG filter for the log file, e.g. "demarc=debug,retro=debug,warn"; `retro`
    /// is the emulator cores' own log.
    rust_log: Option<String>,
    /// Run under jemalloc's heap profiler, for the `heap_profile` tool. It replaces
    /// malloc, so compare `memory` figures only between runs without it.
    #[serde(default)]
    heap_profile: bool,
}

fn default_headless() -> bool {
    true
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyParams {
    /// Physical key as a Bevy KeyCode name, e.g. KeyA, Digit1, F1, ArrowUp, Space, Enter,
    /// Escape, ShiftLeft.
    key: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PressKeyParams {
    /// Physical key as a Bevy KeyCode name, e.g. KeyA, Digit1, F1, ArrowUp, Space, Enter,
    /// Escape, ShiftLeft.
    key: String,
    /// How many frames to hold it.
    #[serde(default = "default_hold")]
    #[schemars(range(min = 1, max = 3600))]
    frames: u32,
}

fn default_hold() -> u32 {
    2
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CmdParams {
    /// The hotkey command to run.
    #[schemars(schema_with = "cmd_schema")]
    cmd: String,
}

fn cmd_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    let names: Vec<String> = Cmd::ALL.iter().map(|c| format!("{c:?}")).collect();
    schemars::json_schema!({ "type": "string", "enum": names })
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitParams {
    /// Frames to wait; there are about 60 per second.
    #[schemars(range(min = 1, max = 3600))]
    n: u32,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScreenshotParams {
    /// Also keep the PNG at this path, replacing any file there.
    path: Option<PathBuf>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LoadDemoParams {
    /// The entry's `id` in the demo database demarc was launched with, e.g. "1234".
    id: String,
}

fn check_frames(n: u32) -> Result<(), String> {
    if (1..=MAX_FRAMES).contains(&n) {
        Ok(())
    } else {
        Err(format!("frames must be 1 to {MAX_FRAMES}, got {n}"))
    }
}

struct Link {
    responses: Lines<BufReader<OwnedReadHalf>>,
    requests: OwnedWriteHalf,
    next_id: u64,
}

impl Link {
    async fn send(&mut self, op: Op) -> std::io::Result<u64> {
        self.next_id += 1;
        let request = Request {
            id: self.next_id,
            op,
        };
        self.requests
            .write_all(to_line(&request).as_bytes())
            .await?;
        Ok(request.id)
    }

    /// `Err` means the connection is gone. A response with another id belongs to
    /// a call that timed out or was cancelled.
    async fn request(&mut self, op: Op) -> std::io::Result<Result<(), String>> {
        let id = self.send(op).await?;
        while let Some(line) = self.responses.next_line().await? {
            let response: Response = serde_json::from_str(&line)?;
            if response.id == id {
                return Ok(response.result);
            }
        }
        Err(std::io::ErrorKind::UnexpectedEof.into())
    }
}

struct Running {
    child: Child,
    log: PathBuf,
    heap_profile: bool,
}

struct State {
    exe: PathBuf,
    temp: TempDir,
    count: AtomicU32,
    launching: Mutex<()>,
    /// Never held while waiting for `link`, so `stop` works on a hung demarc.
    running: Mutex<Option<Running>>,
    link: Mutex<Option<Link>>,
}

fn log_tail(log: &Path) -> String {
    let data = std::fs::read(log).unwrap_or_default();
    let data = &data[data.len().saturating_sub(4000)..];
    let text = String::from_utf8_lossy(data);
    let ansi = Regex::new("\x1b\\[[0-9;]*m").expect("the pattern is valid");
    let text = ansi.replace_all(&text, "");
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(30)..].join("\n")
}

fn describe_log(log: &Path) -> String {
    format!("Log: {}\nLast lines:\n{}", log.display(), log_tail(log))
}

#[derive(Clone)]
pub struct Bridge(Arc<State>);

impl Bridge {
    fn new(exe: PathBuf) -> std::io::Result<Self> {
        Ok(Self(Arc::new(State {
            exe,
            temp: tempfile::Builder::new().prefix("demarc-mcp-").tempdir()?,
            count: AtomicU32::new(0),
            launching: Mutex::new(()),
            running: Mutex::new(None),
            link: Mutex::new(None),
        })))
    }

    pub(super) fn temp_file(&self, name: &str, ext: &str) -> PathBuf {
        let n = self.0.count.fetch_add(1, Ordering::Relaxed);
        self.0.temp.path().join(format!("{name}-{n}.{ext}"))
    }

    /// Run `op` in demarc, allowing for it to take `frames` frames.
    pub(super) async fn request(&self, op: Op, frames: u32) -> Result<(), String> {
        // Twenty frames a second is the slowest that still counts as alive.
        let limit = Duration::from_secs(30 + u64::from(frames) / 20);
        let mut slot = self.0.link.lock().await;
        let link = slot.as_mut().ok_or(NOT_RUNNING)?;
        match timeout(limit, link.request(op)).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => {
                *slot = None;
                drop(slot);
                Err(self.describe_death().await)
            }
            Err(_) => Err(format!(
                "demarc did not respond within {} seconds. It may be hung; `stop` kills it.",
                limit.as_secs()
            )),
        }
    }

    async fn describe_death(&self) -> String {
        let Some(mut running) = self.0.running.lock().await.take() else {
            return "demarc was stopped.".into();
        };
        let what = match timeout(QUIT_TIMEOUT, running.child.wait()).await {
            Ok(Ok(status)) => format!("demarc is gone: {status}"),
            _ => {
                _ = running.child.kill().await;
                "demarc closed its connection and was killed.".into()
            }
        };
        format!(
            "{what}\nCall `launch` to start it again.\n{}",
            describe_log(&running.log)
        )
    }

    pub(super) async fn pid(&self) -> Result<u32, String> {
        let running = self.0.running.lock().await;
        let pid = running.as_ref().and_then(|r| r.child.id());
        pid.ok_or_else(|| NOT_RUNNING.into())
    }

    pub(super) async fn profiling(&self) -> bool {
        let running = self.0.running.lock().await;
        running.as_ref().is_some_and(|r| r.heap_profile)
    }

    async fn stop_running(&self) -> Result<String, String> {
        let Some(mut running) = self.0.running.lock().await.take() else {
            return Err(NOT_RUNNING.into());
        };
        // With a call in progress there is no way to ask, so just kill it.
        let link = self.0.link.try_lock().ok().and_then(|mut l| l.take());
        let log = running.log.display();
        if let Some(mut link) = link {
            _ = timeout(Duration::from_secs(1), link.send(Op::Quit)).await;
            if let Ok(Ok(status)) = timeout(QUIT_TIMEOUT, running.child.wait()).await {
                return Ok(format!("demarc exited: {status}\nLog: {log}"));
            }
        }
        running.child.kill().await.map_err(|e| e.to_string())?;
        Ok(format!(
            "demarc was busy or hung and was killed.\nLog: {log}"
        ))
    }

    async fn start(&self, params: LaunchParams) -> Result<String, String> {
        let _launching = self.0.launching.lock().await;
        _ = self.stop_running().await;

        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| format!("listening for demarc: {e}"))?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;

        let log = self.temp_file("demarc", "log");
        let file = std::fs::File::create(&log).map_err(|e| e.to_string())?;
        let mut command = Command::new(&self.0.exe);
        command
            .arg(format!("--mcp-connect={addr}"))
            .stdin(Stdio::null())
            .stdout(file.try_clone().map_err(|e| e.to_string())?)
            .stderr(file)
            .kill_on_drop(true);
        let has = |flag: &str| params.args.iter().any(|a| a == flag);
        if params.headless && !has("--headless") {
            command.arg("--headless");
        }
        // A silenced demarc would lose its panic messages.
        if !has("--no-silence") {
            command.arg("--no-silence");
        }
        if let Some(filter) = &params.rust_log {
            command.env("RUST_LOG", filter);
        }
        if params.heap_profile {
            if !Path::new(memory::JEMALLOC).exists() {
                return Err(format!("heap_profile needs {}", memory::JEMALLOC));
            }
            command.env("LD_PRELOAD", memory::JEMALLOC);
            command.env("MALLOC_CONF", memory::MALLOC_CONF);
        }
        command.args(&params.args);
        let mut child = command
            .spawn()
            .map_err(|e| format!("starting {}: {e}", self.0.exe.display()))?;
        let pid = child.id().unwrap_or_default();

        let stream = tokio::select! {
            accepted = timeout(LAUNCH_TIMEOUT, listener.accept()) => match accepted {
                Ok(Ok((stream, _))) => stream,
                Ok(Err(e)) => return Err(format!("connecting to demarc: {e}")),
                Err(_) => {
                    _ = child.kill().await;
                    return Err(format!(
                        "demarc did not start within {} seconds and was killed.\n{}",
                        LAUNCH_TIMEOUT.as_secs(),
                        describe_log(&log)
                    ));
                }
            },
            status = child.wait() => {
                let status = status.map_err(|e| e.to_string())?;
                return Err(format!(
                    "demarc exited during startup: {status}\n{}",
                    describe_log(&log)
                ));
            }
        };
        _ = stream.set_nodelay(true);
        let (input, requests) = stream.into_split();
        *self.0.running.lock().await = Some(Running {
            child,
            log: log.clone(),
            heap_profile: params.heap_profile,
        });
        *self.0.link.lock().await = Some(Link {
            responses: BufReader::new(input).lines(),
            requests,
            next_id: 0,
        });
        self.request(Op::WaitFrames { n: 1 }, 1).await?;
        Ok(format!(
            "demarc is running, pid {pid}\nLog: {}",
            log.display()
        ))
    }

    /// The PNG, and where it was saved.
    async fn shoot(&self, path: Option<PathBuf>) -> Result<(Vec<u8>, PathBuf), String> {
        let keep = path.is_some();
        let path = path.unwrap_or_else(|| self.temp_file("screenshot", "png"));
        let path = std::path::absolute(&path).map_err(|e| e.to_string())?;
        self.request(Op::Screenshot { path: path.clone() }, 0)
            .await?;
        let png = std::fs::read(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
        if !keep {
            _ = std::fs::remove_file(&path);
        }
        Ok((png, path))
    }
}

#[tool_router]
impl Bridge {
    #[tool(
        description = "Start demarc, replacing one that is already running. Always runs the binary as it is on disk now, so call this again after rebuilding. Returns once it renders frames, which is before the demo has loaded: follow with wait_frames and screenshot.",
        annotations(
            title = "Launch demarc",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    async fn launch(&self, Parameters(params): Parameters<LaunchParams>) -> ToolResult {
        text_result(self.start(params).await)
    }

    #[tool(
        description = "Quit demarc, killing it if it does not respond, and report its exit status and log file.",
        annotations(
            title = "Stop demarc",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn stop(&self) -> ToolResult {
        text_result(self.stop_running().await)
    }

    #[tool(
        description = "Press a key and keep it down until key_up. Use press_key for an ordinary key press.",
        annotations(
            title = "Key down",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn key_down(&self, Parameters(KeyParams { key }): Parameters<KeyParams>) -> ToolResult {
        let text = format!("{key} is down");
        text_result(self.request(Op::KeyDown { key }, 0).await.map(|_| text))
    }

    #[tool(
        description = "Release a key held with key_down.",
        annotations(
            title = "Key up",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn key_up(&self, Parameters(KeyParams { key }): Parameters<KeyParams>) -> ToolResult {
        let text = format!("{key} is up");
        text_result(self.request(Op::KeyUp { key }, 0).await.map(|_| text))
    }

    #[tool(
        description = "Press a key, hold it for a number of frames and release it. Returns after the release.",
        annotations(
            title = "Press key",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn press_key(
        &self,
        Parameters(PressKeyParams { key, frames }): Parameters<PressKeyParams>,
    ) -> ToolResult {
        if let Err(e) = check_frames(frames) {
            return text_result(Err(e));
        }
        let text = format!("Pressed {key} for {frames} frames");
        let op = Op::PressKey { key, frames };
        text_result(self.request(op, frames).await.map(|_| text))
    }

    #[tool(
        description = "Run one of demarc's hotkey commands, such as NextFile, Reset or PauseResume. Takes effect over the next few frames.",
        annotations(
            title = "Send command",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn send_cmd(&self, Parameters(CmdParams { cmd }): Parameters<CmdParams>) -> ToolResult {
        let text = format!("Sent {cmd}");
        text_result(self.request(Op::SendCmd { cmd }, 0).await.map(|_| text))
    }

    #[tool(
        description = "Let demarc run for a number of frames, at about 60 per second. Returns when they have passed. Frames keep passing between calls too.",
        annotations(title = "Wait frames", read_only_hint = true, open_world_hint = false)
    )]
    async fn wait_frames(
        &self,
        Parameters(WaitParams { n }): Parameters<WaitParams>,
    ) -> ToolResult {
        if let Err(e) = check_frames(n) {
            return text_result(Err(e));
        }
        let text = format!("{n} frames passed");
        text_result(self.request(Op::WaitFrames { n }, n).await.map(|_| text))
    }

    #[tool(
        description = "Take a screenshot of everything demarc shows and return it as a PNG image, optionally also saving it to a file.",
        annotations(
            title = "Screenshot",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn screenshot(
        &self,
        Parameters(ScreenshotParams { path }): Parameters<ScreenshotParams>,
    ) -> ToolResult {
        let keep = path.is_some();
        match self.shoot(path).await {
            Ok((png, path)) => {
                let data = base64::engine::general_purpose::STANDARD.encode(png);
                let mut content = vec![ContentBlock::image(data, "image/png")];
                if keep {
                    content.push(ContentBlock::text(format!("Saved {}", path.display())));
                }
                Ok(CallToolResult::success(content))
            }
            Err(e) => text_result(Err(e)),
        }
    }

    #[tool(
        description = "Load a demo by its id in the database demarc was launched with. Returns before it has loaded: follow with wait_frames.",
        annotations(
            title = "Load demo",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    async fn load_demo(
        &self,
        Parameters(LoadDemoParams { id }): Parameters<LoadDemoParams>,
    ) -> ToolResult {
        let text = format!("Loading demo {id}");
        text_result(self.request(Op::LoadDemo { id }, 0).await.map(|_| text))
    }
}

#[tool_handler(
    router = (Self::tool_router() + Self::android_router() + Self::memory_router()),
    name = "demarc",
    instructions = "Runs and drives a development build of demarc, the demoscene emulator frontend, for debugging. Typical loop: `launch` with the files to play, `wait_frames` (300 is about 5 seconds) for it to boot, `screenshot` to look, then `press_key` or `send_cmd` and look again. After changing code, rebuild with `cargo build --profile release-fast --features mcp` and `launch` again. `launch` and `stop` name a log file with demarc's output: read it when something looks wrong. `stop` when done. The `android_*` tools are separate: they drive and measure the Android dev build already installed on a device connected with adb."
)]
impl ServerHandler for Bridge {}

async fn run(exe: PathBuf) -> anyhow::Result<()> {
    let bridge = Bridge::new(exe)?;
    let service = bridge.clone().serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    _ = bridge.stop_running().await;
    Ok(())
}

/// Serve MCP on stdio until the client goes away; returns the exit code.
pub fn serve() -> i32 {
    let result = std::env::current_exe()
        .map_err(anyhow::Error::from)
        .and_then(|exe| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let result = runtime.block_on(run(exe));
            runtime.shutdown_background();
            result
        });
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("demarc --mcp: {e:#}");
            1
        }
    }
}

#[cfg(test)]
#[path = "tests/bridge_tests.rs"]
mod tests;
