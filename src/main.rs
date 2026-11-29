#![cfg_attr(windows, windows_subsystem = "windows")]
// Needed for bevy systems
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::Path;

use bevy::window::{PrimaryWindow, WindowMode};
use bevy::{prelude::*, window::PresentMode};
use clap::Parser;
use indexmap::IndexMap;

// The libretro layer lives in its own crate now; re-exported here so the rest
// of demarc keeps its `crate::backend` / `crate::retro_emu` paths.
pub use retro_core::{audio, backend, libretro, pixels, retro_emu};

// Likewise the loading pipeline and the backends that need no frontend. Both
// re-export blocks keep the rest of demarc's `crate::<module>` paths working.
#[cfg(target_os = "windows")]
pub use ::newsys::win_runner;
pub use ::newsys::wine;
#[cfg(target_os = "linux")]
pub use ::newsys::wine_sandbox;
pub use ::newsys::{
    cache, cbmconvert, degas, fetch, ffmpeg_emu, health, ilbm, image_emu, libloader, m3u,
    music_emu, music_vis, newsys, system_dir, tiff_pal, utils, workfile, zx_scr,
};

pub use ::database::{emu_file, files, load_error, modland, overrides};
pub use ::retro_ui::fuzzy_list;

mod commands;
mod config;
mod cross_fade;
mod demarc_settings;
mod dj;
#[cfg(target_os = "linux")]
mod dmabuf_import;
mod egui_settings;
mod egui_ui;
mod emulator;
#[cfg(test)]
#[path = "tests/fake_backend.rs"]
mod fake_backend;
mod frame_conv;
mod frame_log;
mod frame_upload;
mod frontend;
mod headless;
mod jobs;
mod loading;
#[cfg(feature = "mcp")]
mod mcp;
mod media_keys;
mod message_box;
mod mouse_cursor;
mod navigator;
mod patch_menu;
mod playlists;
mod post_process;
mod remote_control;
mod screensaver;
mod shader_dialog;
mod speed_test;
mod ui;
mod ui_shader;

use commands::CommandPlugin;
use cross_fade::CrossFadePlugin;
use dj::DjPlugin;
use egui_settings::AppSettingsExt;
use files::{
    DbFilter, collect_db, collect_db_stdin, collect_db_unless, collect_file, collect_files,
};
use frontend::FrontendPlugin;
use mouse_cursor::MouseCursorPlugin;
use navigator::NavigatorPlugin;
use newsys::NewSys;
use post_process::{DOWNSAMPLE_PRESET, PostProcessPlugin, ShaderPath};
use remote_control::RemoteControlPlugin;
use screensaver::ScreenSaverPlugin;
use speed_test::SpeedTestPlugin;

use tracing_subscriber::EnvFilter;

use crate::config::{
    AppSettings, Args, FrameConvMethod, GlobalSettings, InfoDisplay, RenderSettings, ShaderArg,
    ShaderEffect, SortArg,
};
use crate::egui_ui::EguiUiPlugin;
use crate::emu_file::EmuFile;
use crate::jobs::JobsPlugin;
use crate::shader_dialog::ShaderDialogPlugin;

fn enter_fullscreen(mut window: Single<&mut Window, With<PrimaryWindow>>) {
    window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
}

/// How many frames [`AppState::Startup`] lasts. The window is still settling on
/// its final size for the first few frames, and anything sized from it has to
/// wait for that.
const RUNNING_FRAMES_DELAY: u32 = 5;

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Startup,
    Running,
}

fn enter_running(mut next: ResMut<NextState<AppState>>, mut frame: Local<u32>) {
    *frame += 1;
    if *frame >= RUNNING_FRAMES_DELAY {
        next.set(AppState::Running);
    }
}

/// A `Write` that targets a raw fd directly, bypassing Rust's `Stdout`. Used to
/// keep logging going after we've pointed fd 1 at `/dev/null`. `Copy` so it can
/// be handed out repeatedly by a `MakeWriter` closure without owning the fd.
#[cfg(unix)]
#[derive(Clone, Copy)]
pub(crate) struct FdWriter(std::os::fd::RawFd);

#[cfg(unix)]
impl std::io::Write for FdWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // SAFETY: `self.0` is a live fd (the dup of the original stdout, kept
        // open for the process lifetime); the buffer is valid for `buf.len()`.
        let n = unsafe { libc::write(self.0, buf.as_ptr().cast(), buf.len()) };
        if n < 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(n as usize)
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(unix)]
static SAVED_STDOUT: std::sync::OnceLock<FdWriter> = std::sync::OnceLock::new();
/// Set by [`log_to_file`]: the log follows fd 1 into the file.
#[cfg(unix)]
static LOG_TO_FILE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Send the log and the cores' own output to `path`; [`println`] keeps the terminal.
#[cfg(unix)]
pub(crate) fn log_to_file(path: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::fd::{AsFd, AsRawFd, IntoRawFd};
    let file = std::fs::File::create(path)?;
    if SAVED_STDOUT.get().is_none() {
        let saved = std::io::stdout().as_fd().try_clone_to_owned()?;
        let _ = SAVED_STDOUT.set(FdWriter(saved.into_raw_fd()));
    }
    let _ = std::io::stdout().flush();
    // SAFETY: dup2 onto STDOUT_FILENO/STDERR_FILENO; all fds are valid for the call.
    for target in [libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        if unsafe { libc::dup2(file.as_raw_fd(), target) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    LOG_TO_FILE.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

#[cfg(not(unix))]
pub(crate) fn log_to_file(_path: &std::path::Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Print a line to the real terminal, bypassing the `/dev/null` redirect that
/// [`silence_stdout`] installs on fd 1 to muzzle the libretro cores.
pub(crate) fn println(text: impl std::fmt::Display) {
    let mut line = text.to_string();
    line.push('\n');
    #[cfg(unix)]
    if let Some(mut writer) = SAVED_STDOUT.get().copied() {
        use std::io::Write;
        let _ = writer.write_all(line.as_bytes());
        return;
    }
    use std::io::Write;
    let _ = std::io::stdout().write_all(line.as_bytes());
}

/// `*.txt` / `*.txt.gz` databases next to the binary, in `../../demodb` from
/// it, and in `~/.config/demarc/demodb`.
fn default_dbs() -> Vec<std::path::PathBuf> {
    let mut roots = vec![];
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        roots.push(exe_dir.to_path_buf());
        roots.push(exe_dir.join("../../demodb"));
    }
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".config/demarc/demodb"));
    }
    let mut found = vec![];
    for dir in roots {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut dbs: Vec<_> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let name = p.to_string_lossy().to_lowercase();
                p.is_file() && (name.ends_with(".txt") || name.ends_with(".txt.gz"))
            })
            .collect();
        dbs.sort();
        found.append(&mut dbs);
    }
    found
}

/// Print what [`health::check`] found and give back the exit code for it.
fn check_and_report() -> i32 {
    let report = health::check();
    println(&report);
    if report.ok() { 0 } else { 1 }
}

#[cfg(target_os = "linux")]
fn setup_wine_and_report() -> i32 {
    let code = wine::setup_wine();
    if code == 0 { check_and_report() } else { code }
}

#[cfg(not(target_os = "linux"))]
fn setup_wine_and_report() -> i32 {
    println("Wine setup is Linux only.");
    1
}

/// Can Windows releases be run here at all?
#[cfg(target_os = "linux")]
fn wine_enabled() -> bool {
    wine::check_wine().ok()
}

/// Windows needs nothing to run its own releases; nowhere else can.
#[cfg(not(target_os = "linux"))]
fn wine_enabled() -> bool {
    cfg!(target_os = "windows")
}

/// Does this db entry name Windows and nothing else? Such a release needs wine,
/// so without it there is nothing left that could run it.
fn is_windows_only(file: &emu_file::EmuFile) -> bool {
    !file.platforms.is_empty()
        && file
            .platforms
            .iter()
            .all(|name| name.eq_ignore_ascii_case("windows"))
}

pub(crate) fn on_steam_deck() -> bool {
    #[cfg(target_os = "linux")]
    return wine::on_steam_deck();
    #[cfg(not(target_os = "linux"))]
    false
}

/// Raise the process's soft open-file limit to the hard limit
#[cfg(unix)]
fn raise_fd_limit() {
    const FALLBACK_LIMIT: libc::rlim_t = 65536;
    unsafe {
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) != 0 {
            return;
        }
        let target = if limit.rlim_max == libc::RLIM_INFINITY {
            FALLBACK_LIMIT
        } else {
            limit.rlim_max
        };
        if target > limit.rlim_cur {
            limit.rlim_cur = target;
            libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
        }
    }
}

/// Silence stdout *and* stderr for the rest of the process by redirecting fds 1
/// and 2 to `/dev/null`, so libretro cores' `printf`/`fprintf`/`puts` output is
/// discarded.
#[cfg(unix)]
fn silence_stdout() -> std::io::Result<FdWriter> {
    use std::os::fd::{AsFd, AsRawFd, IntoRawFd};

    // Duplicate the current stdout; the dup outlives this call (never closed).
    let saved = std::io::stdout().as_fd().try_clone_to_owned()?;
    let devnull = std::fs::OpenOptions::new().write(true).open("/dev/null")?;
    // SAFETY: dup2 onto STDOUT_FILENO/STDERR_FILENO; all fds are valid for the call.
    for target in [libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        if unsafe { libc::dup2(devnull.as_raw_fd(), target) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(FdWriter(saved.into_raw_fd()))
}

/// Keep the OpenMP-using cores (bsnes, bsnes-hd, flycast) from eating the machine.
fn tame_openmp_cores() {
    for (key, value) in [("OMP_WAIT_POLICY", "passive"), ("OMP_NUM_THREADS", "4")] {
        // Leave anything the user set on the command line alone.
        if std::env::var_os(key).is_none() {
            // SAFETY: single-threaded here — this is the first thing `main`
            // does, before any thread is spawned.
            unsafe { std::env::set_var(key, value) };
        }
    }
}

/// The GUI subsystem gets no console, so borrow the terminal's when there is one.
#[cfg(target_os = "windows")]
fn attach_parent_console() {
    unsafe extern "system" {
        fn AttachConsole(pid: u32) -> i32;
    }
    unsafe { AttachConsole(u32::MAX) };
}

/// Wine's FXC refuses the `cs_5_1` target that wgpu's indirect-call validation
/// shader is built with, so the DX12 backend loses the device before the first
/// frame. Vulkan (through winevulkan) has no such problem.
#[cfg(target_os = "windows")]
fn prefer_vulkan_under_wine() {
    unsafe extern "system" {
        fn GetModuleHandleA(name: *const u8) -> *mut std::ffi::c_void;
        fn GetProcAddress(module: *mut std::ffi::c_void, name: *const u8) -> *mut std::ffi::c_void;
    }
    let under_wine = unsafe {
        let ntdll = GetModuleHandleA(c"ntdll.dll".as_ptr().cast());
        !ntdll.is_null() && !GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()).is_null()
    };
    if under_wine && std::env::var_os("WGPU_BACKEND").is_none() {
        // SAFETY: single-threaded here — called at the top of `main`.
        unsafe { std::env::set_var("WGPU_BACKEND", "vulkan") };
    }
}

/// How many glibc malloc arenas `cap_malloc_arenas` leaves us, and so how many
/// threads can allocate hard at once without queueing on an arena lock.
#[cfg(all(unix, target_env = "gnu"))]
const MALLOC_ARENAS: usize = 8;

/// Keep glibc's per-thread malloc arenas from crowding the address space
/// a JIT core (Amiberry) needs for its translation cache.
#[cfg(all(unix, target_env = "gnu"))]
fn cap_malloc_arenas() {
    // Leave an explicit choice on the command line alone, the way
    // `tame_openmp_cores` does.
    if std::env::var_os("MALLOC_ARENA_MAX").is_some() {
        return;
    }
    // SAFETY: `mallopt` is thread-safe, and nothing has spawned a thread yet.
    unsafe { libc::mallopt(libc::M_ARENA_MAX, MALLOC_ARENAS as libc::c_int) };
}

/// Keep rayon's pool from outrunning those arenas.
///
/// The heavy rayon user in the tree is librashader, which compiles the passes
/// of a `.slangp` in parallel — glslang work that is nearly all allocation.
///
/// Setting the variable rather than calling `ThreadPoolBuilder::build_global`
/// keeps rayon out of demarc's dependencies;
#[cfg(all(unix, target_env = "gnu"))]
fn cap_rayon_threads() {
    // Leave an explicit choice on the command line alone, as above.
    if std::env::var_os("RAYON_NUM_THREADS").is_some() {
        return;
    }
    let threads = std::thread::available_parallelism()
        .map_or(MALLOC_ARENAS, |cores| cores.get().min(MALLOC_ARENAS));
    // SAFETY: single-threaded here — `main` has not spawned a thread yet.
    unsafe { std::env::set_var("RAYON_NUM_THREADS", threads.to_string()) };
}

// A pass-through to `System` unless `hotpath-alloc` is on.
#[global_allocator]
static GLOBAL: hotpath::CountingAllocator = hotpath::CountingAllocator::new();

fn main() {
    #[cfg(target_os = "windows")]
    attach_parent_console();
    #[cfg(all(unix, target_env = "gnu"))]
    cap_malloc_arenas();
    #[cfg(all(unix, target_env = "gnu"))]
    cap_rayon_threads();
    #[cfg(target_os = "linux")]
    wine::add_wine_to_path();
    tame_openmp_cores();
    #[cfg(target_os = "windows")]
    prefer_vulkan_under_wine();

    #[cfg(unix)]
    raise_fd_limit();

    #[cfg(unix)]
    if let Some(code) = retro_emu::process_worker_main() {
        std::process::exit(code);
    }
    // After the worker check, so worker processes don't profile themselves.
    let _hotpath = hotpath::HotpathGuardBuilder::new("main").build();

    // Parse args before touching stdout/stderr so clap's help/errors are visible,
    // and so `--no-silence` can be honoured when setting up logging below.
    let mut args = Args::parse();
    // stdout belongs to JSON-RPC here, so nothing else may be set up first.
    #[cfg(feature = "mcp")]
    if args.mcp {
        std::process::exit(mcp::bridge::serve());
    }
    if cfg!(debug_assertions) {
        args.no_silence = true;
    }
    // The cue window shows the cross fade emulator, so there has to be one.
    if args.dj_mode {
        args.cross_fade = true;
    }
    retro_emu::set_dupe_cores(args.copy_cores || args.grid.is_some() || args.cross_fade);

    // Before the silencing below: the script talks to the terminal.
    if args.setup_wine {
        std::process::exit(setup_wine_and_report());
    }
    if args.check {
        std::process::exit(check_and_report());
    }

    // On Unix, silence the cores by redirecting stdout/stderr to /dev/null
    #[cfg(unix)]
    let saved_stdout = if args.no_silence {
        None
    } else {
        silence_stdout().ok()
    };
    // Hand the dup to `println` so the rest of the app can still print.
    #[cfg(unix)]
    if let Some(writer) = saved_stdout {
        let _ = SAVED_STDOUT.set(writer);
    }

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(if cfg!(debug_assertions) {
            "demarc=debug,warn"
        } else {
            "error"
        })
    });
    let builder = tracing_subscriber::fmt()
        .with_ansi(cfg!(not(target_os = "windows")))
        .with_env_filter(filter)
        .with_target(true)
        .compact();
    #[cfg(unix)]
    match saved_stdout {
        Some(writer) => builder
            .with_writer(move || {
                if LOG_TO_FILE.load(std::sync::atomic::Ordering::Relaxed) {
                    FdWriter(libc::STDOUT_FILENO)
                } else {
                    writer
                }
            })
            .init(),
        // Silencing disabled or redirect failed: use the default stdout writer.
        None => builder.init(),
    }
    #[cfg(not(unix))]
    builder.init();

    if let Some(path) = &args.frame_log
        && let Err(e) = frame_log::open(path)
    {
        eprintln!("Could not open frame log {}: {e}", path.display());
        std::process::exit(1);
    }

    // Trim the caches before anything writes into them, so this run's own
    // downloads and built discs can't be evicted out from under it.
    fetch::prune_cache();
    libloader::prune_cache();
    newsys::prune_caches();

    // Each db becomes one entry; plain files and directories share `Files`.
    let mut dbs: IndexMap<String, Vec<EmuFile>> = IndexMap::new();

    let exclude = args.exclude.clone();
    let filter = DbFilter {
        include: &args.include,
        exclude: &exclude,
    };
    if let Some(db) = &args.db {
        let path = Path::new(db);
        if !path.exists() {
            println(format!("** Error: Can't load database {path:?}"));
            return;
        }
        let mut files = vec![];
        let name = collect_db(path, &filter, &mut files).unwrap();
        dbs.entry(name).or_default().append(&mut files);
    }

    // Anything piped in is a db too, so it can be filtered before loading. Not
    // under --remote-control: a script runner's stdin may never close.
    let mut files = vec![];
    if args.remote_control.is_none()
        && let Some(name) = collect_db_stdin(&filter, &mut files).unwrap()
    {
        dbs.entry(name).or_default().append(&mut files);
    }

    if dbs.values().all(Vec::is_empty) && args.files.is_empty() {
        let defaults = default_dbs();
        if defaults.is_empty() {
            println("** Error: No files given and no default databases found");
            return;
        }
        // `csdb.txt` and `csdb.txt.gz` are the same db; only the first is read.
        let mut db_stems = HashSet::new();
        for file in defaults {
            let name = file.to_string_lossy().to_lowercase();
            let stem = name.trim_end_matches(".gz").trim_end_matches(".txt");
            let stem = Path::new(stem).file_name().map(|s| s.to_os_string());
            if !db_stems.insert(stem) {
                continue;
            }
            let mut files = vec![];
            let db = collect_db_unless(&file, &filter, &mut files, |name| dbs.contains_key(name));
            if let Some(db_name) = db.unwrap() {
                dbs.entry(db_name).or_default().append(&mut files);
            }
        }
        args.select = true;
    }

    // Expand any directory in `games` into the `.m3u` files found within it.
    for file in std::mem::take(&mut args.files) {
        let mut files = vec![];
        if file.is_dir() && args.collect {
            collect_files(&file, &mut files, args.many).unwrap();
        } else {
            files.push(collect_file(&file).unwrap());
        }
        dbs.entry("Files".into()).or_default().append(&mut files);
    }

    // Every list is ordered, limited and shuffled on its own.
    for files in dbs.values_mut() {
        if !wine_enabled() {
            files.retain(|file| !is_windows_only(file));
        }

        match args.sort {
            SortArg::Random => {
                use rand::seq::SliceRandom;
                files.shuffle(&mut rand::rng());
            }
            // Ranks are positions, so the best comes first. Entries without a rank
            // sort last, keeping the order they were collected in.
            SortArg::Rank => files.sort_by_key(|f| f.game_info.rank.wrapping_sub(1)),
            SortArg::Date => files.sort_by_key(|f| Reverse(f.game_info.date)),
            SortArg::Title => files.sort_by_key(|f| f.game_info.title),
            SortArg::Author => files.sort_by_key(|f| f.game_info.group),
            SortArg::Id => {
                files.sort_by_key(|f| Reverse(f.get_meta("id").parse::<u32>().unwrap_or(0)))
            }
        }

        if args.limit > 0 {
            files.truncate(args.limit);
        }

        if args.skip_count > 0 {
            files.drain(0..args.skip_count.min(files.len()));
        }

        if args.shuffle {
            use rand::seq::SliceRandom;
            files.shuffle(&mut rand::rng());
        }
    }

    // A db left with nothing — everything filtered out, or Windows-only with no
    // wine — would otherwise be what `default_db` picks.
    dbs.retain(|_, files| !files.is_empty());

    let multiple = dbs.values().map(Vec::len).sum::<usize>() > 1;
    let mut window = Window {
        title: "Demarc".into(),
        present_mode: if args.speed_test {
            PresentMode::AutoNoVsync
        } else {
            PresentMode::Fifo
        },
        mode: if args.window.is_some() {
            WindowMode::Windowed
        } else {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        },
        resizable: false,
        ..Default::default()
    };
    if let Some(size) = args.window {
        window.resolution = size.into();
    }
    // `--headless` opens no window at all; everything renders into the
    // offscreen image `HeadlessTarget` holds instead.
    let primary_window = (!args.headless).then_some(window);

    let shader = args.shader.unwrap_or(ShaderArg::Lottes);

    // A user-supplied `--slangp` wins; otherwise resolve the bundled shader by
    // name — a `.wgsl` path selects the single-pass WGSL backend, anything
    // else a `.slangp` preset run through librashader.
    let shader_path = ShaderPath {
        effect: match &args.slangp {
            Some(path) => ShaderEffect::Slangp(path.clone()),
            None => shader.effect(),
        },
        downsample: system_dir().join(DOWNSAMPLE_PRESET),
        downsample_limit: args.downsample,
        params: Default::default(),
    };

    let render_settings = RenderSettings {
        border_mode: args.border.into(),
        scale_mode: args.scale.into(),
        // `--shader none` starts with the shaders disabled; an
        // explicit `--slangp` always enables it.
        crt_effect: args.slangp.is_some() || !matches!(shader, ShaderArg::None),
        no_motion: false,
        rife: args.frame_convert == Some(FrameConvMethod::Rife),
    };
    let sys = std::sync::Arc::new(NewSys::new(&(&args).into()));
    let settings = AppSettings {
        overrides: overrides::load_default(emulator::Emulator::resolve_key_name).unwrap_or_else(
            |err| {
                println(format!("** Error: {err:#}"));
                std::process::exit(1);
            },
        ),
        boot_file: args.boot_file.clone().map(files::leak),
        system: sys,
        current_game: -1,
        show_info: args.info == InfoDisplay::Always
            || (multiple && args.info == InfoDisplay::OnMulti),
        show_leds: args.led,
        files: dbs
            .into_iter()
            .map(|(name, files)| (name, &*files.leak()))
            .collect(),
        maximized: args.grid.is_none() || args.focus_first,
        speed_test: args.speed_test,
        frame_convert: args.frame_convert,
        latency: args.latency,
        tv_mode: args.tv_mode,
        record: args.record,
        idle_timeout: args.idle_timeout,
        info_delay: args.info_delay,
        info_duration: args.info_duration,
        crt_limit: args.crt_limit,
        ..Default::default()
    };

    let win = args.window.is_some();
    let headless = args.headless;
    let clear_color = args.clear_color;

    let demo_settings = demarc_settings::DemarcSettings {
        fullscreen: !win && !headless,
        latency: args.latency,
        crt_limit: args.crt_limit,
        downsample_limit: args.downsample,
        background: clear_color,
        c64_fast_load: args.c64_fast_load,
        zoom_launcher: args.zoom_launcher.unwrap_or_else(on_steam_deck),
        dos: Default::default(),
        amiga: Default::default(),
        recording: Default::default(),
        #[cfg(target_os = "linux")]
        wine: Default::default(),
    };

    let speed_test = args.speed_test;
    let mut app = App::new();
    if speed_test {
        // Drive the update loop as fast as possible regardless of window focus.
        app.insert_resource(bevy::winit::WinitSettings::continuous());
    }

    // `main` installs its own tracing subscriber above, so the default one is
    // dropped.
    let mut default_plugins = DefaultPlugins.build().disable::<bevy::log::LogPlugin>();
    if headless {
        default_plugins = default_plugins
            // No window, so no event loop either -- which also means demarc
            // runs where there is no display at all. `ScheduleRunnerPlugin`
            // below takes over driving the app.
            .disable::<bevy::winit::WinitPlugin>();
    }

    let global_settings = GlobalSettings(
        [("c64_fast_load", args.c64_fast_load.to_string())]
            .into_iter()
            .collect(),
    );

    let max_threads = args.max_threads as usize;
    app.insert_resource(args)
        .insert_resource(global_settings)
        .insert_resource(settings)
        .insert_resource(render_settings)
        .insert_resource(ClearColor(clear_color))
        .add_plugins((
            default_plugins
                // Bevy's default compute pool grabs every remaining core and runs
                // the multi-threaded ECS executor across all of them. This app has
                // only a handful of trivial systems and is GPU-bound plus one
                // dedicated emulator worker thread, so those extra threads spend
                // their time coordinating (task-queue push/pop, mutex contention)
                // rather than computing — ~34% of total CPU on a 24-core machine.
                // Capping the pool removes that spin with no throughput cost.
                .set(bevy::app::TaskPoolPlugin {
                    task_pool_options: bevy::app::TaskPoolOptions {
                        compute: bevy::app::TaskPoolThreadAssignmentPolicy {
                            min_threads: 1,
                            max_threads,
                            percent: 0.5,
                            on_thread_spawn: None,
                            on_thread_destroy: None,
                        },
                        ..Default::default()
                    },
                })
                .set(WindowPlugin {
                    primary_window,
                    // Without this, having no window is "all windows closed".
                    exit_condition: if headless {
                        bevy::window::ExitCondition::DontExit
                    } else {
                        bevy::window::ExitCondition::OnAllClosed
                    },
                    ..Default::default()
                })
                // Load assets from the extracted `system` dir so they can ship
                // inside `system.zip` (embedded in the binary) rather than a
                // loose `assets/` folder next to the executable.
                .set(AssetPlugin {
                    file_path: system_dir().to_string_lossy().into_owned(),
                    ..Default::default()
                }),
            FrontendPlugin,
            CrossFadePlugin,
            DjPlugin,
            CommandPlugin,
            NavigatorPlugin,
            PostProcessPlugin {
                shader: shader_path,
            },
            EguiUiPlugin,
            ScreenSaverPlugin,
            MouseCursorPlugin,
            SpeedTestPlugin,
            RemoteControlPlugin,
            JobsPlugin,
            ShaderDialogPlugin,
        ))
        .add_plugins(patch_menu::PatchMenuPlugin)
        .add_plugins(message_box::MessageBoxPlugin)
        .init_state::<AppState>()
        .add_systems(Update, enter_running.run_if(in_state(AppState::Startup)));
    #[cfg(feature = "mcp")]
    app.add_plugins(mcp::agent::McpAgentPlugin);
    if headless {
        // Nothing drives the loop with winit gone. Emulation paces itself, so
        // this only needs to update about as often as a display would.
        let wait = if speed_test {
            std::time::Duration::ZERO
        } else {
            std::time::Duration::from_secs_f64(1.0 / 60.0)
        };
        app.add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(wait));
        if !speed_test {
            headless::wait_for_gpu_each_frame(&mut app);
        }
        let target = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            headless::HeadlessTarget::new(&mut images)
        };
        app.insert_resource(target);
    }
    // The settings dialog, registered per settings type. `DemarcSettings` is
    // the one the RightAlt+E hotkey opens.
    app.insert_resource(demo_settings)
        .add_settings_type::<demarc_settings::DemarcSettings>()
        .add_systems(Update, demarc_settings::apply_settings);
    // `RetroPlugin::fix_window` unconditionally forces `Windowed` at Startup
    // (so early setup systems see a stable, non-transitional window size);
    // this restores the actually-requested fullscreen mode afterward.
    if !win && !headless {
        app.add_systems(PostStartup, enter_fullscreen);
    }
    let result = app.run();
    retro_core::audio_recorder::wait_for_writes();
    if result.is_error() {
        // Without atexit handlers: a shader chain still building on another
        // thread would crash in glslang's freed statics.
        #[cfg(unix)]
        unsafe {
            libc::_exit(1)
        };
        #[cfg(not(unix))]
        std::process::exit(1);
    }
}
