//! Tools that measure the desktop build's memory (Linux only).

use std::path::{Path, PathBuf};

use rmcp::handler::server::wrapper::Parameters;
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::android::{Smaps, field, parse_smaps};
use super::bridge::{Bridge, ToolResult, text_result};
use super::protocol::Op;

pub(super) const JEMALLOC: &str = "/usr/lib/libjemalloc.so.2";
/// Sample every 4 KB, as `android_heap_profile` does.
pub(super) const MALLOC_CONF: &str = "prof:true,lg_prof_sample:12,prof_final:false";

#[derive(Serialize, Deserialize)]
struct HeapStats {
    /// In use, large blocks included.
    allocated_kb: u64,
    /// Of those, blocks with a mapping of their own.
    mmapped_kb: u64,
    /// Held by malloc but not in use.
    free_kb: u64,
}

/// Runs inside demarc, as only it can ask its own malloc.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(super) fn write_heap_stats(path: &Path) -> Result<(), String> {
    // SAFETY: takes no arguments and only reads malloc's own counters.
    let info = unsafe { libc::mallinfo2() };
    let stats = HeapStats {
        allocated_kb: (info.uordblks + info.hblkhd) as u64 / 1024,
        mmapped_kb: info.hblkhd as u64 / 1024,
        free_kb: info.fordblks as u64 / 1024,
    };
    let text = serde_json::to_vec(&stats).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("writing {}: {e}", path.display()))
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub(super) fn write_heap_stats(_: &Path) -> Result<(), String> {
    Err("heap statistics need glibc".into())
}

/// Runs inside demarc: has a preloaded jemalloc dump its profile.
#[cfg(target_os = "linux")]
pub(super) fn dump_heap_profile(path: &Path) -> Result<(), String> {
    use std::ffi::{CString, c_char, c_int, c_void};
    type Mallctl =
        unsafe extern "C" fn(*const c_char, *mut c_void, *mut usize, *mut c_void, usize) -> c_int;
    // SAFETY: the name is a C string.
    let sym = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"mallctl".as_ptr()) };
    if sym.is_null() {
        return Err("launch with `heap_profile` first".into());
    }
    // SAFETY: that is jemalloc's signature for it.
    let mallctl: Mallctl = unsafe { std::mem::transmute(sym) };
    let path = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let mut name = path.as_ptr();
    // SAFETY: `prof.dump` takes a pointer to a C string pointer.
    let err = unsafe {
        mallctl(
            c"prof.dump".as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            (&raw mut name).cast(),
            size_of::<*const c_char>(),
        )
    };
    match err {
        0 => Ok(()),
        _ => Err(format!("jemalloc's prof.dump failed with {err}")),
    }
}

#[cfg(not(target_os = "linux"))]
pub(super) fn dump_heap_profile(_: &Path) -> Result<(), String> {
    Err("heap profiling needs Linux".into())
}

#[derive(Serialize)]
struct Report {
    pid: u32,
    pss_kb: u64,
    /// Memory only this process uses, which is what quitting it would free.
    private_dirty_kb: u64,
    swap_kb: u64,
    rss_kb: u64,
    /// The highest RSS since the process started.
    rss_peak_kb: u64,
    threads: u64,
    /// Not there under `heap_profile`, which replaces malloc.
    #[serde(skip_serializing_if = "Option::is_none")]
    heap: Option<HeapStats>,
    #[serde(skip_serializing_if = "Option::is_none")]
    smaps: Option<Smaps>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemoryParams {
    /// Also break the memory down by mapping (from smaps).
    #[serde(default)]
    detail: bool,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeapProfileParams {
    /// Where to write the profile, replacing any file there.
    path: PathBuf,
}

impl Bridge {
    async fn measure(&self, detail: bool) -> Result<String, String> {
        let pid = self.pid().await?;
        let proc = |name: &str| {
            std::fs::read_to_string(format!("/proc/{pid}/{name}"))
                .map_err(|e| format!("reading /proc/{pid}/{name}: {e}"))
        };
        let heap = match self.profiling().await {
            true => None,
            false => {
                let path = self.temp_file("heap", "json");
                self.request(Op::HeapStats { path: path.clone() }, 0)
                    .await?;
                let text = std::fs::read(&path).map_err(|e| e.to_string())?;
                _ = std::fs::remove_file(&path);
                Some(serde_json::from_slice(&text).map_err(|e| e.to_string())?)
            }
        };
        let status = proc("status")?;
        let rollup = proc("smaps_rollup")?;
        let report = Report {
            pid,
            pss_kb: field(&rollup, "Pss"),
            private_dirty_kb: field(&rollup, "Private_Dirty"),
            swap_kb: field(&rollup, "Swap"),
            rss_kb: field(&rollup, "Rss"),
            rss_peak_kb: field(&status, "VmHWM"),
            threads: field(&status, "Threads"),
            heap,
            smaps: match detail {
                true => Some(parse_smaps(&proc("smaps")?)),
                false => None,
            },
        };
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())
    }
}

#[tool_router(router = memory_router, vis = "pub(super)")]
impl Bridge {
    #[tool(
        description = "Measure the memory of the running demarc: PSS, RSS and its peak, and what malloc has in use. Linux only.",
        annotations(title = "Memory", read_only_hint = true, open_world_hint = false)
    )]
    async fn memory(
        &self,
        Parameters(MemoryParams { detail }): Parameters<MemoryParams>,
    ) -> ToolResult {
        text_result(self.measure(detail).await)
    }

    #[tool(
        description = "Save a profile of the live heap of a demarc launched with `heap_profile`, with call stacks, for `jeprof --text target/release-fast/demarc <path>`. Counts bytes requested.",
        annotations(
            title = "Heap profile",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn heap_profile(
        &self,
        Parameters(HeapProfileParams { path }): Parameters<HeapProfileParams>,
    ) -> ToolResult {
        let result = match std::path::absolute(&path) {
            Ok(path) => self
                .request(Op::HeapProfile { path: path.clone() }, 0)
                .await
                .map(|()| format!("Profile: {}", path.display())),
            Err(e) => Err(e.to_string()),
        };
        text_result(result)
    }
}
