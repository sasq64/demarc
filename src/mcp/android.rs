//! Tools that drive and measure the Android dev build over adb. Everything is
//! done from outside the app, so any installed debuggable build will do.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use base64::Engine;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use tokio::process::Command;
use tokio::time::timeout;

use super::bridge::{Bridge, ToolResult, text_result};

/// The only package these tools touch: the Play install beside it is the user's.
const PACKAGE: &str = "se.minnberg.demarc.dev";
const ACTIVITY: &str = "com.demarc.c64.MiniActivity";
const ADB_TIMEOUT: Duration = Duration::from_secs(60);

async fn adb(args: &[&str]) -> Result<Vec<u8>, String> {
    let exe = std::env::var_os("ANDROID_HOME")
        .map(|home| PathBuf::from(home).join("platform-tools/adb"))
        .filter(|path| path.exists())
        .unwrap_or_else(|| "adb".into());
    let run = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = timeout(ADB_TIMEOUT, run)
        .await
        .map_err(|_| format!("adb {args:?} timed out"))?
        .map_err(|e| format!("running adb: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!(
            "adb {args:?} failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}

async fn shell(command: &str) -> Result<String, String> {
    let out = adb(&["shell", command]).await?;
    Ok(String::from_utf8_lossy(&out).into_owned())
}

async fn pid() -> Result<u32, String> {
    // `pidof` exits with 1 when there is none.
    shell(&format!("pidof {PACKAGE} || true"))
        .await?
        .split_whitespace()
        .next()
        .and_then(|pid| pid.parse().ok())
        .ok_or_else(|| format!("{PACKAGE} is not running; call `android_launch` first."))
}

/// What a `smaps` mapping is for, from its name.
fn category(name: &str) -> &str {
    let file = name.rsplit('/').next().unwrap_or(name);
    match name {
        _ if name.starts_with("[anon:scudo:primary") => "heap: scudo primary (small blocks)",
        _ if name.starts_with("[anon:scudo:secondary") => "heap: scudo secondary (large blocks)",
        _ if name.starts_with("[anon:scudo") => "heap: scudo other",
        _ if name.starts_with("[anon:stack_and_tls") || name == "[stack]" => "thread stacks",
        _ if name.contains("dalvik") || name.ends_with(".art") => "dalvik",
        _ if name.starts_with("/dev/mali") || name.starts_with("/dev/pvr") => "gpu mappings",
        _ if name.starts_with("/dev/kgsl") || name.starts_with("/dmabuf") => "gpu mappings",
        _ if name.contains("base.apk") => "base.apk (code and assets)",
        _ if file.ends_with(".so") => "shared libraries",
        "[heap]" => "heap: glibc main arena",
        _ if name.starts_with("/dev/nvidia") || name.starts_with("/dev/dri") => "gpu mappings",
        "" => "anonymous, unnamed",
        _ if name.starts_with("[anon:") => "anonymous, named",
        _ => "other files",
    }
}

#[derive(Serialize, Default, Debug, PartialEq)]
struct Mapping {
    name: String,
    pss_kb: u64,
    size_kb: u64,
}

#[derive(Serialize, Default, Debug)]
pub(super) struct Smaps {
    by_category_pss_kb: Vec<(String, u64)>,
    /// Mappings of one name counted together.
    by_name: Vec<Mapping>,
    largest_single: Vec<Mapping>,
}

pub(super) fn parse_smaps(text: &str) -> Smaps {
    let mut maps: Vec<Mapping> = vec![];
    for line in text.lines() {
        let first = line.split_whitespace().next().unwrap_or_default();
        if let Some(key) = first.strip_suffix(':') {
            let Some(map) = maps.last_mut() else { continue };
            let value = line.split_whitespace().nth(1);
            let value = value.and_then(|v| v.parse().ok()).unwrap_or(0);
            match key {
                "Pss" => map.pss_kb = value,
                "Size" => map.size_kb = value,
                _ => {}
            }
        } else if first.contains('-') {
            let name = line.split_whitespace().skip(5).collect::<Vec<_>>();
            maps.push(Mapping {
                name: name.join(" "),
                ..Default::default()
            });
        }
    }

    let mut categories: HashMap<String, u64> = HashMap::new();
    let mut names: HashMap<&str, Mapping> = HashMap::new();
    for map in &maps {
        *categories.entry(category(&map.name).into()).or_default() += map.pss_kb;
        let total = names.entry(&map.name).or_insert_with(|| Mapping {
            name: map.name.clone(),
            ..Default::default()
        });
        total.pss_kb += map.pss_kb;
        total.size_kb += map.size_kb;
    }
    let top = |mut maps: Vec<Mapping>| {
        maps.sort_by_key(|m| std::cmp::Reverse(m.pss_kb));
        maps.truncate(15);
        maps
    };
    let mut by_category: Vec<_> = categories.into_iter().filter(|c| c.1 > 0).collect();
    by_category.sort_by_key(|c| std::cmp::Reverse(c.1));
    Smaps {
        by_name: top(names.into_values().collect()),
        largest_single: top(maps),
        by_category_pss_kb: by_category,
    }
}

/// The columns of `dumpsys meminfo`'s App Summary and heap rows, in kB.
#[derive(Serialize, Default, Debug, PartialEq)]
struct MemInfo {
    total_pss: u64,
    total_rss: u64,
    total_swap_pss: u64,
    java_heap: u64,
    native_heap: u64,
    code: u64,
    stack: u64,
    graphics: u64,
    private_other: u64,
    system: u64,
    /// In use according to the allocator, unlike `native_heap` (pages resident).
    native_allocated: u64,
    native_free: u64,
}

fn parse_meminfo(text: &str) -> MemInfo {
    let mut info = MemInfo::default();
    for line in text.lines() {
        let line = line.trim();
        let after = |label: &str| -> Option<u64> {
            let rest = &line[line.find(label)? + label.len()..];
            rest.split_whitespace().next()?.parse().ok()
        };
        for (label, field) in [
            ("TOTAL PSS:", &mut info.total_pss),
            ("TOTAL RSS:", &mut info.total_rss),
            ("TOTAL SWAP PSS:", &mut info.total_swap_pss),
            ("Java Heap:", &mut info.java_heap),
            ("Native Heap:", &mut info.native_heap),
            ("Code:", &mut info.code),
            ("Stack:", &mut info.stack),
            ("Graphics:", &mut info.graphics),
            ("Private Other:", &mut info.private_other),
            ("System:", &mut info.system),
        ] {
            if let Some(value) = after(label) {
                *field = value;
            }
        }
        // Native Heap: pss, private dirty, private clean, swap, rss, size, alloc, free.
        if let Some(row) = line.strip_prefix("Native Heap ") {
            let columns: Vec<u64> = row.split_whitespace().flat_map(str::parse).collect();
            if let [.., _size, alloc, free] = columns[..] {
                info.native_allocated = alloc;
                info.native_free = free;
            }
        }
    }
    info
}

#[derive(Serialize)]
struct Report {
    pid: u32,
    meminfo_kb: MemInfo,
    /// The highest RSS since the process started, and the current one.
    vm_hwm_kb: u64,
    vm_rss_kb: u64,
    vm_swap_kb: u64,
    threads: u64,
    open_files: u64,
    device_available_kb: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    smaps: Option<Smaps>,
}

pub(super) fn field(text: &str, key: &str) -> u64 {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

async fn measure(detail: bool) -> Result<Report, String> {
    let pid = pid().await?;
    let meminfo = shell(&format!("dumpsys meminfo {pid}")).await?;
    let status = shell(&format!(
        "cat /proc/{pid}/status; run-as {PACKAGE} ls /proc/{pid}/fd | wc -l; cat /proc/meminfo"
    ))
    .await?;
    let smaps = match detail {
        true => Some(parse_smaps(
            &shell(&format!("run-as {PACKAGE} cat /proc/{pid}/smaps")).await?,
        )),
        false => None,
    };
    Ok(Report {
        pid,
        meminfo_kb: parse_meminfo(&meminfo),
        vm_hwm_kb: field(&status, "VmHWM"),
        vm_rss_kb: field(&status, "VmRSS"),
        vm_swap_kb: field(&status, "VmSwap"),
        threads: field(&status, "Threads"),
        open_files: status
            .lines()
            .find_map(|l| l.trim().parse().ok())
            .unwrap_or(0),
        device_available_kb: field(&status, "MemAvailable"),
        smaps,
    })
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemoryParams {
    /// Also break the memory down by mapping (from smaps). Slower.
    #[serde(default)]
    detail: bool,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeapProfileParams {
    /// How long to profile for, from just before the app starts.
    #[schemars(range(min = 5, max = 300))]
    seconds: u32,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AndroidKeyParams {
    /// Android key name without the KEYCODE_ prefix, e.g. ENTER, ESCAPE, DPAD_DOWN, A, F1.
    key: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TapParams {
    /// Pixels from the left of the screenshot.
    x: u32,
    /// Pixels from the top of the screenshot.
    y: u32,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextParams {
    /// Letters, digits and spaces to type.
    text: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LogParams {
    /// How many of the latest lines to return.
    #[serde(default = "default_lines")]
    #[schemars(range(min = 1, max = 1000))]
    lines: u32,
}

fn default_lines() -> u32 {
    100
}

#[tool_router(router = android_router, vis = "pub(super)")]
impl Bridge {
    #[tool(
        description = "Cold start the Android dev build (se.minnberg.demarc.dev) on the connected device, stopping it first if it runs. Returns its pid and start time. Plays sound on the device.",
        annotations(
            title = "Launch on Android",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    async fn android_launch(&self) -> ToolResult {
        text_result(
            shell(&format!(
                "am force-stop {PACKAGE}; am start -W -n {PACKAGE}/{ACTIVITY}; echo pid $(pidof {PACKAGE})"
            ))
            .await,
        )
    }

    #[tool(
        description = "Stop the Android dev build. Does not touch its data.",
        annotations(
            title = "Stop on Android",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn android_stop(&self) -> ToolResult {
        let result = shell(&format!("am force-stop {PACKAGE}")).await;
        text_result(result.map(|_| "Stopped".into()))
    }

    #[tool(
        description = "Measure the memory of the Android dev build: PSS by kind (dumpsys meminfo), RSS and its peak, native heap in use, threads and open files, all in kB, as JSON. `detail` adds a breakdown by mapping.",
        annotations(
            title = "Android memory",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn android_memory(
        &self,
        Parameters(MemoryParams { detail }): Parameters<MemoryParams>,
    ) -> ToolResult {
        let report = measure(detail).await;
        text_result(report.and_then(|r| serde_json::to_string(&r).map_err(|e| e.to_string())))
    }

    #[tool(
        description = "Cold start the Android dev build under heapprofd and save a Perfetto trace with the call stacks of the native allocations still live after `seconds`. Other android_* calls can be made meanwhile, to bring the app into the state to profile. Returns the trace's path.",
        annotations(
            title = "Android heap profile",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    async fn android_heap_profile(
        &self,
        Parameters(HeapProfileParams { seconds }): Parameters<HeapProfileParams>,
    ) -> ToolResult {
        if !(5..=300).contains(&seconds) {
            return text_result(Err("seconds must be 5 to 300".into()));
        }
        let trace = self.temp_file("heap", "pftrace");
        text_result(heap_profile(seconds, &trace).await)
    }

    #[tool(
        description = "Take a screenshot of the Android device and return it as a PNG image.",
        annotations(
            title = "Android screenshot",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn android_screenshot(&self) -> ToolResult {
        // The screen may be showing something of the user's.
        let shot = match foreground().await {
            Ok(()) => adb(&["exec-out", "screencap", "-p"]).await,
            Err(e) => Err(e),
        };
        match shot {
            Ok(png) => {
                let data = base64::engine::general_purpose::STANDARD.encode(png);
                Ok(CallToolResult::success(vec![ContentBlock::image(
                    data,
                    "image/png",
                )]))
            }
            Err(e) => text_result(Err(e)),
        }
    }

    #[tool(
        description = "Press a key in the Android dev build. Fails if another app is in front.",
        annotations(
            title = "Android key",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn android_key(
        &self,
        Parameters(AndroidKeyParams { key }): Parameters<AndroidKeyParams>,
    ) -> ToolResult {
        if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return text_result(Err(format!("{key:?} is not a key name")));
        }
        text_result(input(&format!("keyevent KEYCODE_{key}")).await)
    }

    #[tool(
        description = "Tap the screen at a screenshot position in the Android dev build. Fails if another app is in front.",
        annotations(
            title = "Android tap",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn android_tap(
        &self,
        Parameters(TapParams { x, y }): Parameters<TapParams>,
    ) -> ToolResult {
        text_result(input(&format!("tap {x} {y}")).await)
    }

    #[tool(
        description = "Type text in the Android dev build. Fails if another app is in front.",
        annotations(
            title = "Android text",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn android_text(
        &self,
        Parameters(TextParams { text }): Parameters<TextParams>,
    ) -> ToolResult {
        if !text.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') {
            return text_result(Err("only letters, digits and spaces can be typed".into()));
        }
        text_result(input(&format!("text {}", text.replace(' ', "%s"))).await)
    }

    #[tool(
        description = "Read the latest log lines of the Android dev build from logcat.",
        annotations(title = "Android log", read_only_hint = true, open_world_hint = false)
    )]
    async fn android_log(
        &self,
        Parameters(LogParams { lines }): Parameters<LogParams>,
    ) -> ToolResult {
        let log = match pid().await {
            Ok(pid) => shell(&format!("logcat -d -v time --pid={pid} -t {lines}")).await,
            Err(e) => Err(e),
        };
        text_result(log)
    }
}

async fn heap_profile(seconds: u32, trace: &Path) -> Result<String, String> {
    const REMOTE: &str = "/data/misc/perfetto-traces/demarc-heap.pftrace";
    let millis = seconds * 1000;
    let config = format!(
        "buffers {{ size_kb: 131072 }} duration_ms: {millis} data_sources {{ config {{ \
         name: \"android.heapprofd\" heapprofd_config {{ sampling_interval_bytes: 4096 \
         process_cmdline: \"{PACKAGE}\" shmem_size_bytes: 33554432 block_client: true }} }} }}"
    );
    shell(&format!(
        "am force-stop {PACKAGE}; rm -f {REMOTE}; \
         echo '{config}' | perfetto --txt -c - -o {REMOTE} --background-wait"
    ))
    .await?;
    shell(&format!("am start -W -n {PACKAGE}/{ACTIVITY}")).await?;
    // The dump comes after the duration, and takes a while to write.
    tokio::time::sleep(Duration::from_secs(u64::from(seconds) + 10)).await;
    adb(&["pull", REMOTE, &trace.to_string_lossy()]).await?;
    _ = shell(&format!("rm -f {REMOTE}")).await;
    Ok(format!("Saved {}", trace.display()))
}

async fn foreground() -> Result<(), String> {
    let focus = shell("dumpsys window | grep mCurrentFocus").await?;
    if focus.contains(&format!("{PACKAGE}/")) {
        Ok(())
    } else {
        Err(format!("{PACKAGE} is not in front: {}", focus.trim()))
    }
}

async fn input(command: &str) -> Result<String, String> {
    foreground().await?;
    let out = shell(&format!("input {command}")).await?;
    Ok(format!("{command} {out}").trim().into())
}

#[cfg(test)]
#[path = "tests/android_tests.rs"]
mod tests;
