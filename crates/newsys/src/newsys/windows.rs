//! Windows releases: run under wine inside a gamescope session on Linux, and
//! started on the desktop itself on Windows — see `crate::win_runner`.

use std::collections::HashMap;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use anyhow::Result;
#[cfg(target_os = "linux")]
use anyhow::{Context, bail};
use tracing::info;
#[cfg(target_os = "linux")]
use tracing::warn;

#[cfg(target_os = "linux")]
use super::META_REFRESH;
use super::{META_WIDESCREEN, System, get_ext, walk_dir};
use crate::backend::Backend;
#[cfg(target_os = "linux")]
use crate::libloader;
#[cfg(target_os = "linux")]
use crate::retro_emu::RetroCoreThreaded;
#[cfg(target_os = "linux")]
use crate::system_dir;
use crate::utils::read_at;
#[cfg(target_os = "windows")]
use crate::win_runner::WinRunner;
#[cfg(target_os = "linux")]
use crate::wine::{
    D3D10_1_OVERRIDE, DCOMP_OVERRIDE, DX8VB_OVERRIDE, GL_COMPAT_OVERRIDE, KERNELBASE_OVERRIDE,
    META_CNC_DDRAW, META_D3D_CONFIG, META_GL_KEEP_BACK, META_GLSL_PATCHES, META_GLSL_VERSION,
    META_SHADER_READ, OPENGL32_OVERRIDE, WINMM_OVERRIDE, close_prefix, dll_overrides, gl_compat,
    has_tool, wine_command, wine_prefix,
};
use crate::wine::{
    DEFAULT_DESKTOP, DEFAULT_GL_COMPAT, DEFAULT_GLSL_120_SUBSET, DEFAULT_RES, DEFAULT_WIDESCREEN,
    META_DESKTOP, META_DIALOG_RES, META_FILTER, META_GL_COMPAT, META_GLSL_120_SUBSET, META_NARROW,
    META_RES, NARROW_RES, default_dialog_res, fitting_modes, is_yes, on_steam_deck,
};
#[cfg(target_os = "linux")]
use crate::wine_sandbox::{self, Sandbox};
use crate::workfile::WorkFile;
use release_io::dos::{ExeKind, exe_kind};

#[cfg(target_os = "linux")]
const CORE_NAME_GAMESCOPE: &str = "gamescope";

/// The core option naming the rate a session is composited and paced at.
#[cfg(target_os = "linux")]
const META_GAMESCOPE_REFRESH: &str = "gamescope_refresh";

/// What holds the words of `gamescope_command` apart.
#[cfg(target_os = "linux")]
const ARG_SEPARATOR: &str = "\u{1f}";

pub struct WindowsSystem {}

/// Does this look like a Windows program?
///
/// The exact complement of the `.exe` half of the DOS system's own check, read
/// from the same header — see [`exe_kind`].
fn is_windows_program(path: &Path) -> bool {
    get_ext(path) == "exe" && exe_kind(path) == ExeKind::Windows
}

fn is_windows_platform(file: &WorkFile) -> bool {
    file.get_meta_or("platform", "") == "Windows"
}

/// A `.bat` an override boots in a Windows release, run by wine rather than DOS.
pub(super) fn is_windows_bat(file: &WorkFile) -> bool {
    get_ext(file) == "bat" && file.is_file() && is_windows_platform(file)
}

/// The best `.bat` in a Windows release that has no Windows program to start.
fn pick_bat(dir: &Path) -> Result<Option<PathBuf>> {
    let release = dir
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let mut best: Option<(i32, PathBuf)> = None;
    walk_dir(dir, 0, |path, ext, _| {
        if ext != "bat" || std::fs::metadata(path).is_ok_and(|m| m.len() == 0) {
            return Ok(());
        }
        let rank = launch_rank(path, &release);
        if best.as_ref().is_none_or(|(top, _)| rank > *top) {
            best = Some((rank, path.to_owned()));
        }
        Ok(())
    })?;
    Ok(best.map(|b| b.1))
}

/// How much we want to start a given program, biggest first.
fn launch_rank(path: &Path, release: &str) -> i32 {
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();

    let mut rank = 0;
    if !release.is_empty() && stem == release {
        rank += 10;
    }
    if ["install", "setup", "config", "uninstal", "readme"].contains(&stem.as_str()) {
        rank -= 20;
    }
    rank
}

/// The smallest and largest either side of a resolution in a file name is
/// allowed to be.
///
/// Two numbers with something between them are not only ever a screen mode:
/// `pack2x2`, a hex `0x1000` and a `demo_2_1` all read the same way to a scan,
/// and none of them is a size to run a demo at. The bounds are what a display
/// could actually be — 320x200 at the bottom, 8K at the top — which throws all
/// three out without needing to understand the rest of the name.
const MIN_SIDE: u32 = 120;
const MAX_SIDE: u32 = 7680;

/// What can sit between the two numbers, most telling first.
///
/// An `x` between two numbers is nearly always a size; anything else that is
/// not a letter or digit could be holding apart a year and a version. So
/// `party_2009_640x480` is read by its `x`, and the rest is left for names
/// spelled `elevated_1920_1080`.
const RES_SEPARATORS: [fn(char) -> bool; 2] = [|c| c == 'x' || c == 'X', |c| !c.is_alphanumeric()];

/// Read the resolution a Windows release named itself after.
///
/// A demo built for one size often says so in the file name —
/// `demo_1920x1080.exe`, `elevated_1440_900.exe` — and that is the only place
/// it says it. It matters because the size has to be settled before the demo
/// starts: the dialog driver picks the mode by matching what demarc asked for
/// against the labels in the setup dialog, and gamescope is given a session
/// that size (see [`crate::wine`]).
///
/// The digits are taken as they lie, so `vga640x480` reads as well as
/// `demo_640x480` does; only the numbers have to make sense, per [`MIN_SIDE`].
fn res_from_name(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    RES_SEPARATORS
        .iter()
        .find_map(|&is_separator| scan_res(&stem, is_separator))
        .or_else(|| scan_lines(&stem))
}

/// A 16:9 mode spelled by its height, as in `intro_1080p`.
fn scan_lines(stem: &str) -> Option<String> {
    let bytes = stem.as_bytes();
    stem.match_indices(['p', 'P']).find_map(|(i, _)| {
        if bytes.get(i + 1).is_some_and(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let start = bytes[..i]
            .iter()
            .rposition(|c| !c.is_ascii_digit())
            .map_or(0, |p| p + 1);
        let width = match &stem[start..i] {
            "720" => 1280,
            "1080" => 1920,
            "1440" => 2560,
            "2160" => 3840,
            _ => return None,
        };
        Some(format!("{width}x{}", &stem[start..i]))
    })
}

/// The first `<digits><separator><digits>` in `stem` that could be a screen
/// mode, normalised to `WIDTHxHEIGHT`.
fn scan_res(stem: &str, is_separator: fn(char) -> bool) -> Option<String> {
    let bytes = stem.as_bytes();
    for (i, sep) in stem.match_indices(is_separator) {
        // Both runs stop at the first byte that isn't a digit, so the number
        // is whatever lies against the separator: `vga640x480` reads as
        // 640x480, and the name in front of it is no business of ours.
        let start = bytes[..i]
            .iter()
            .rposition(|c| !c.is_ascii_digit())
            .map_or(0, |p| p + 1);
        let rest = i + sep.len();
        let end = rest
            + bytes[rest..]
                .iter()
                .position(|c| !c.is_ascii_digit())
                .unwrap_or(bytes.len() - rest);
        // Digits on both sides, or the separator is part of a word rather than
        // between two numbers.
        let (Ok(width), Ok(height)) = (
            stem[start..i].parse::<u32>(),
            stem[rest..end].parse::<u32>(),
        ) else {
            continue;
        };
        if (MIN_SIDE..=MAX_SIDE).contains(&width) && (MIN_SIDE..=MAX_SIDE).contains(&height) {
            return Some(format!("{width}x{height}"));
        }
    }
    None
}

/// Where to write a size into the resource directory entry, and the size, when
/// the entry has an address but a size of 0. Windows ignores the size; wine takes
/// it for "no resources", so the setup dialog fails and the demo quits. squishy
/// packed 64Ks (Atlas, Dope on Wax) are written like this.
fn empty_resource_dir(header: &[u8]) -> Option<(usize, u32)> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(header.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(header.get(at..at + 4)?.try_into().ok()?));
    let opt = u32_at(0x3c)? as usize + 24;
    let dirs = opt
        + match u16_at(opt)? {
            0x10b => 96,
            0x20b => 112,
            _ => return None,
        };
    if u32_at(dirs - 4)? < 3 {
        return None;
    }
    let rva = u32_at(dirs + 16)?;
    let size_at = dirs + 20;
    if rva == 0 || u32_at(size_at)? != 0 {
        return None;
    }
    let image_size = u32_at(opt + 56)?;
    Some((size_at, image_size.checked_sub(rva).filter(|&s| s > 0)?))
}

/// Give `target` a resource directory size wine will accept — see
/// [`empty_resource_dir`]. Returns where `target` is now, as the release may
/// have had to be copied to be written to.
fn fix_resource_dir(file: &mut WorkFile, target: PathBuf) -> Result<PathBuf> {
    let Some((at, size)) = read_at(&target, 0, 0x400)
        .ok()
        .and_then(|header| empty_resource_dir(&header))
    else {
        return Ok(target);
    };
    let target = writable_target(file, target)?;
    info!("Setting the resource directory size of {target:?} to {size:#x}");
    let mut out = std::fs::OpenOptions::new().write(true).open(&target)?;
    out.seek(SeekFrom::Start(at as u64))?;
    out.write_all(&size.to_le_bytes())?;
    Ok(target)
}

/// Where `target` is once the release is in a temp dir that can be written to.
fn writable_target(file: &mut WorkFile, target: PathBuf) -> Result<PathBuf> {
    let rel = target
        .strip_prefix(&file.path)
        .unwrap_or(Path::new(""))
        .to_owned();
    file.make_temp()?;
    Ok(if rel.as_os_str().is_empty() {
        file.path.clone()
    } else {
        file.path.join(rel)
    })
}

/// A `.bat` that is really a cabinet holding the program, which the batch text
/// stored as the cab's file name unpacks with `expand` or `extrac32` and runs
/// (Calodox' 4Ks). Wine's `extrac32` takes the second argument as a file to
/// pick rather than where to write, so the program is unpacked here instead.
/// Returns where the program to start is now.
fn unpack_cab_bat(file: &mut WorkFile, bat: PathBuf) -> Result<PathBuf> {
    if read_at(&bat, 0, 4).ok().as_deref() != Some(b"MSCF") {
        return Ok(bat);
    }
    let mut cab = cab::Cabinet::new(std::fs::File::open(&bat)?)?;
    let Some(name) = cab
        .folder_entries()
        .flat_map(|folder| folder.file_entries())
        .map(|entry| entry.name().to_owned())
        .next()
    else {
        return Ok(bat);
    };
    let exe = writable_target(file, bat)?.with_extension("exe");
    std::io::copy(
        &mut cab.read_file(&name)?,
        &mut std::fs::File::create(&exe)?,
    )?;
    info!("Unpacked {exe:?} from its batch file");
    Ok(exe)
}

/// The cnc-ddraw files, relative to [`system_dir`].
#[cfg(target_os = "linux")]
const CNC_DDRAW_DIR: &str = "win/cnc-ddraw";

/// Put cnc-ddraw beside `target` — see [`META_CNC_DDRAW`]. Returns where
/// `target` is now.
#[cfg(target_os = "linux")]
fn add_cnc_ddraw(file: &mut WorkFile, target: PathBuf) -> Result<PathBuf> {
    let target = writable_target(file, target)?;
    let dir = target.parent().context("The demo has no directory")?;
    for name in ["ddraw.dll", "ddraw.ini"] {
        std::fs::copy(system_dir().join(CNC_DDRAW_DIR).join(name), dir.join(name))
            .with_context(|| format!("Failed to copy cnc-ddraw's {name}"))?;
    }
    info!("Running {target:?} on cnc-ddraw");
    Ok(target)
}

impl WindowsSystem {
    /// Which of the files in a release is the one to start.
    ///
    /// The programs are ranked against each other and the best one taken — see
    /// [`launch_rank`]. `dir` names the release, which is how a program named
    /// after it is recognised, and may equally be a single file.
    ///
    /// A program named after a resolution in `dialog_res` beats any other, the
    /// earlier in the list the better.
    fn pick_target(&self, dir: &Path, dialog_res: &str) -> Result<Option<PathBuf>> {
        let release = dir
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let modes: Vec<String> = dialog_res
            .split(',')
            .map(|mode| mode.trim().to_ascii_lowercase())
            .collect();
        let mut best: Option<((usize, i32), PathBuf)> = None;
        walk_dir(dir, 0, |path, _ext, _| {
            if path.to_string_lossy().contains("redist") {
                return Ok(());
            }
            if !self.can_load(path) {
                return Ok(());
            }
            let res_rank = res_from_name(path)
                .and_then(|res| modes.iter().position(|mode| *mode == res))
                .map_or(0, |i| modes.len() - i);
            let rank = (res_rank, launch_rank(path, &release));
            if best.as_ref().is_none_or(|(top, _)| rank > *top) {
                best = Some((rank, path.to_owned()));
            }
            Ok(())
        })?;
        Ok(best.map(|b| b.1))
    }
}

impl System for WindowsSystem {
    fn extensions(&self) -> &'static [&'static str] {
        &["exe"]
    }

    fn can_load(&self, path: &Path) -> bool {
        self.handles_ext(path) && is_windows_program(path)
    }

    fn load(&self, file: &mut WorkFile) -> Result<bool> {
        // Which modes to ask the dialog for depends on the shape of the screen,
        // which only the frontend knows; set here rather than in `default_meta`
        // because that one can only hand back a fixed string.
        let narrow = is_yes(&file.get_meta_or(META_NARROW, ""));
        if narrow {
            file.set_meta(META_WIDESCREEN, "false");
        }
        let widescreen = is_yes(&file.get_meta_or(META_WIDESCREEN, DEFAULT_WIDESCREEN.to_string()));
        let given_res = file.get_meta_or(META_RES, String::new());
        let dialog_res = file.get_meta_or(META_DIALOG_RES, default_dialog_res(widescreen));
        // A release that ships its 16:9 version as its own exe runs that one
        // on a narrow screen too.
        let pick_res = file.get_meta_or(META_DIALOG_RES, default_dialog_res(!narrow));
        let target = if is_windows_bat(file) {
            Some(file.path.clone())
        } else {
            match self.pick_target(file, &fitting_modes(&pick_res, &given_res))? {
                None if is_windows_platform(file) && file.is_dir() => pick_bat(file)?,
                target => target,
            }
        };
        let Some(target) = target else {
            return Ok(false);
        };
        let mut target = unpack_cab_bat(file, target)?;
        if crate::crinkler::should_unpack(file, &target) {
            target = writable_target(file, target)?;
            crate::crinkler::unpack_exe(target.clone())?;
        }

        for tag in [
            "512x384", "320x200", "320x240", "640x480", "800x600", "1024x768", "1280x720",
        ] {
            if file.has_tag(tag) {
                file.set_meta(META_RES, tag);
                break;
            }
        }

        // Native for all D3D seems to work
        #[cfg(target_os = "linux")]
        {
            let mut overrides = format!(
                "d3d*=n,b;{WINMM_OVERRIDE};{DCOMP_OVERRIDE};{KERNELBASE_OVERRIDE};{DX8VB_OVERRIDE};{OPENGL32_OVERRIDE};{D3D10_1_OVERRIDE}"
            );
            if is_yes(&file.get_meta_or(META_CNC_DDRAW, "")) {
                overrides.push_str(";ddraw=n,b");
            }
            if let Some(extra) = dll_overrides(&file.get_all_meta()) {
                overrides = format!("{overrides};{extra}");
            }
            file.set_meta("gamescope_dll_overrides", &overrides);
            file.set_meta("gamescope_wine_dll_overrides", &overrides);
        }

        if !file.has_meta(META_RES)
            && let Some(res) = res_from_name(&target)
        {
            info!("Running {target:?} at {res}, after its name");
            file.set_meta(META_RES, res);
        }
        if !widescreen && !file.has_meta(META_RES) {
            file.set_meta(META_RES, NARROW_RES);
        }
        let dialog_res = fitting_modes(&dialog_res, &file.get_meta_or(META_RES, String::new()));

        if !file.has_meta(META_DIALOG_RES) {
            file.set_meta(META_DIALOG_RES, dialog_res);
        }

        // Pace the session at the screen rather than at the core's own 60: a
        // demo held to 60Hz on a 165Hz display is both slower than it was built
        // to be and unevenly spread over the refreshes it does get. Same reason
        // the dialog modes are settled here — only the frontend knows the
        // screen. Without one (headless, or a monitor that will not say) the
        // core's default stands.
        #[cfg(target_os = "linux")]
        {
            let hz = file.get_meta_or(META_REFRESH, "");
            if !file.has_meta(META_GAMESCOPE_REFRESH) && !hz.is_empty() {
                file.set_meta(META_GAMESCOPE_REFRESH, hz);
            }
        }

        let target = fix_resource_dir(file, target)?;
        #[cfg(target_os = "linux")]
        let target = if is_yes(&file.get_meta_or(META_CNC_DDRAW, "")) {
            add_cnc_ddraw(file, target)?
        } else {
            target
        };
        file.path = target;
        Ok(true)
    }

    /// The size of the session, whether the demo gets a wine virtual desktop to
    /// run in and whether Mesa is asked for a compatibility profile. The modes
    /// to ask the setup dialog for are set in [`load`](Self::load), which is
    /// where the screen's shape can be read. Spelled out here rather than left
    /// to the backend so they show up with the rest of an entry's settings.
    fn default_meta(&self) -> HashMap<&str, &str> {
        HashMap::from([
            (META_RES, DEFAULT_RES),
            (META_DESKTOP, if DEFAULT_DESKTOP { "true" } else { "false" }),
            (META_FILTER, if on_steam_deck() { "false" } else { "true" }),
            (
                META_GL_COMPAT,
                if DEFAULT_GL_COMPAT { "true" } else { "false" },
            ),
            (
                META_GLSL_120_SUBSET,
                if DEFAULT_GLSL_120_SUBSET {
                    "true"
                } else {
                    "false"
                },
            ),
        ])
    }

    fn name(&self) -> &'static str {
        "Windows"
    }

    #[cfg(target_os = "windows")]
    fn create(&self, path: &WorkFile) -> Result<Box<dyn Backend + Send + Sync>> {
        Ok(Box::new(WinRunner::new(path)?))
    }

    #[cfg(target_os = "linux")]
    fn create(&self, path: &WorkFile) -> Result<Box<dyn Backend + Send + Sync>> {
        // wine is exec'd inside the session, so a machine without it would
        // otherwise show a session that comes up empty and a line in the core's
        // log. Said here instead, once and plainly, at load time. Not for a
        // command someone typed: `-x gamescope_command=...` may be anything,
        // and often is nothing to do with wine.
        if !path.has_meta("gamescope_command") && !has_tool("wine") {
            bail!("Running Windows demos needs `wine`, which is not on PATH");
        }
        let core = libloader::get_libretro(CORE_NAME_GAMESCOPE)
            .context("Could not load the gamescope core")?;

        let sandbox = sandbox_for(path);
        if sandbox.is_none() && wine_sandbox::cpus(&path.get_all_meta()).is_some() {
            warn!(
                "{} needs the wine sandbox; ignoring it",
                wine_sandbox::META_CPUS
            );
        }
        if sandbox.is_none()
            && let Ok(prefix) = wine_prefix()
        {
            // Every unsandboxed session runs in the one prefix, so anything
            // still alive in it belongs to a demarc that never got to shut it
            // down — a crash, or a core unloaded without teardown. Clearing it
            // here is what keeps those from piling up one tree per launch.
            //
            // It is also why this cannot happen when there *is* a sandbox: the
            // shared prefix would be closed out from under a demo that is using
            // it, which is exactly the "one at a time" this is meant to end.
            close_prefix(&prefix);
        }
        let mut meta = capture_meta(path, sandbox.as_ref());
        if let Some(command) = meta.get_mut("gamescope_command")
            && command.contains(ARG_SEPARATOR)
        {
            let argv = command.split(ARG_SEPARATOR).map(str::to_string).collect();
            *command = crate::wine_log::capture(argv).join(ARG_SEPARATOR);
        }
        Ok(Box::new(RetroCoreThreaded::new(
            &core,
            system_dir(),
            Some(path),
            meta,
            false,
        )?))
    }
}

/// A throwaway prefix for this session, if it can have one.
///
/// Nothing here is fatal: a machine without `bwrap`, a kernel that will not
/// give an unprivileged overlay, or a first run with no prefix to copy yet all
/// mean the session runs in the shared prefix as it always did — one demo at a
/// time, which is what demarc did up to now anyway. See [`crate::wine_sandbox`].
#[cfg(target_os = "linux")]
fn sandbox_for(file: &WorkFile) -> Option<Sandbox> {
    let meta = file.get_all_meta();
    if !wine_sandbox::wanted(&meta) {
        return None;
    }
    // A command someone typed is not one we built, so there is no telling what
    // it is or whether a prefix is even involved; wrapping it in a sandbox it
    // never asked for would only make `-x gamescope_command=glxgears` harder to
    // reason about. See [`capture_meta`].
    if meta.contains_key("gamescope_command") {
        return None;
    }
    // A bare file name has a parent, and it is the empty path — which is not a
    // directory to start anything in. Left out, the sandbox keeps demarc's own
    // working directory, which is the one that name was relative to anyway.
    let workdir = file.path.parent().filter(|dir| !dir.as_os_str().is_empty());
    match wine_sandbox::prepare(
        &wine_prefix().ok()?,
        workdir,
        file.is_in_place(),
        wine_sandbox::cpus(&meta),
        wine_sandbox::ntsync(&meta),
    ) {
        Ok(sandbox) => Some(sandbox),
        Err(err) => {
            info!("Running in the shared wine prefix: {err}");
            None
        }
    }
}

/// Restate a Windows entry's settings as the gamescope core's options.
///
/// The two name the same things differently: an entry says `wine_res` and
/// `wine_desktop`, and the core — which also runs Chrome, and whatever else
/// a session can hold — says `gamescope_resolution` and `gamescope_command`.
/// Translating here keeps the entry vocabulary the one people already write, and
/// keeps `overrides.toml` working unchanged whichever backend runs the release.
///
/// The command is the whole point of doing it here rather than leaving the core
/// to work it out from the file name. Left alone the core runs `wine <exe>`,
/// which is a demo sitting on its setup dialog with nobody to answer it; what it
/// is given instead is the whole command — the dialog driver, the resolution to
/// pick, the virtual desktop if one was asked for — built by
/// [`crate::wine::wine_command`], which is where all of that is decided. See
/// `docs/GAMESCOPE.md`.
///
/// Anything already set explicitly wins, so `-x gamescope_command=...` still
/// overrides the whole thing, which is how the core gets tested against a client
/// that is not wine at all.
///
/// `sandbox`, when there is one, goes on the front of that command and takes the
/// prefix with it — see [`sandbox_for`] and [`crate::wine_sandbox`].
#[cfg(target_os = "linux")]
fn capture_meta(path: &WorkFile, sandbox: Option<&Sandbox>) -> HashMap<String, String> {
    let mut meta = path.get_all_meta();
    meta.insert("absolute_pointer".into(), "true".into());

    match wine_command(&path.path, &meta) {
        Ok(cmd) => {
            // The size of the session, as `wine_res` asked for it.
            meta.entry("gamescope_resolution".into())
                .or_insert_with(|| format!("{}x{}", cmd.width, cmd.height));
            let mut argv = cmd.argv;
            if let Some(patches) = meta.get(META_GLSL_PATCHES) {
                argv.splice(
                    0..0,
                    ["env".to_string(), format!("DEMARC_GLSL_PATCHES={patches}")],
                );
            }
            if let Some(config) = meta.get(META_D3D_CONFIG) {
                argv.splice(
                    0..0,
                    ["env".to_string(), format!("WINE_D3D_CONFIG={config}")],
                );
            }
            if meta.get(META_GL_KEEP_BACK).is_some_and(|v| is_yes(v)) {
                argv.splice(
                    0..0,
                    ["env".to_string(), "DEMARC_GL_KEEP_BACK=1".to_string()],
                );
            }
            if meta.get(META_SHADER_READ).is_some_and(|v| is_yes(v))
                && let Some(dir) = path.path.parent()
            {
                argv.splice(
                    0..0,
                    [
                        "env".to_string(),
                        format!("MESA_SHADER_READ_PATH={}", dir.display()),
                    ],
                );
            }
            let argv = match sandbox {
                Some(sandbox) => sandbox.wrap(argv),
                None => argv,
            };
            meta.entry("gamescope_command".into())
                .or_insert_with(|| argv.join(ARG_SEPARATOR));
        }
        Err(err) => {
            // Only a release that has gone missing between being unpacked and
            // being started gets here. The core can still make a command out of
            // the path it is handed, so let it: a demo with an unanswered dialog
            // is better than no demo at all.
            warn!(
                "Could not work out the wine command for {:?}: {err}",
                path.path
            );
            meta.entry("gamescope_command".into())
                .or_insert_with(|| "wine".into());
        }
    }

    // Whatever DLLs the release brought with it, or an entry asked for by hand.
    // The core exports it to the session as `WINEDLLOVERRIDES`; an entry says it
    // as `wine_dll_overrides`, and this is where the one becomes the other.
    if let Some(overrides) = dll_overrides(&meta) {
        meta.entry("gamescope_wine_dll_overrides".into())
            .or_insert(overrides);
    }

    // `wine_gl_compat` is a yes/no an entry's author can answer; what the core
    // exports is the Mesa variable itself, so the two are not the same key and
    // the translation happens here with the rest of them. Only set when the
    // answer is yes: unset is what leaves the demo's own profile request alone.
    if gl_compat(&meta) {
        meta.entry("gamescope_mesa_gl_version_override".into())
            .or_insert_with(|| GL_COMPAT_OVERRIDE.to_string());
    }

    if let Some(version) = meta.get(META_GLSL_VERSION).map(|v| v.trim().to_string())
        && !version.is_empty()
    {
        meta.entry("gamescope_mesa_glsl_version".into())
            .or_insert(version);
    }

    if meta.get(META_GLSL_120_SUBSET).is_some_and(|v| is_yes(v)) {
        meta.entry("gamescope_mesa_allow_glsl_120_subset_in_110".into())
            .or_insert_with(|| "true".into());
    }

    // demarc's own prefix — the one `just wine-prefix` prepares — and never the
    // user's `~/.wine`. Sandboxed, it is that prefix seen through a throwaway
    // overlay at a path of this session's own, which is the whole difference.
    if !meta.contains_key("gamescope_wineprefix") {
        let prefix = match sandbox {
            Some(sandbox) => Some(sandbox.prefix.clone()),
            None => wine_prefix().ok(),
        };
        if let Some(prefix) = prefix {
            meta.insert(
                "gamescope_wineprefix".into(),
                prefix.to_string_lossy().into_owned(),
            );
        }
    }

    // A sandboxed prefix is nobody's to close but the kernel's. `wineserver -k`
    // reaches a socket in the sandbox's own `/tmp`, which is unreachable from
    // out here, and there is nothing to reach anyway: the pid namespace goes
    // when the demo does and takes wine's services with it. Left armed, the
    // core's teardown would spend its timeout talking to a prefix that no longer
    // exists. See `StopWineServer` in the core and [`crate::wine_sandbox`].
    if sandbox.is_some() {
        meta.insert("gamescope_close_prefix".into(), "false".into());
    }

    meta
}

#[cfg(all(test, target_os = "linux"))]
#[path = "tests/windows_tests.rs"]
mod tests;
