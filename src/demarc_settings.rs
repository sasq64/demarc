//! The app's own settings: the one struct the settings dialog opens (RightAlt+E,
//! [`crate::commands::Cmd::Settings`]) and the system that puts what comes back
//! into effect.
//!
//! Everything about *drawing* a settings dialog is generic and lives in
//! [`crate::egui_settings`]; this module is just its caller, and is the only
//! half that knows what any of these fields mean.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

use crate::commands::{Cmd, CmdMessage};
use crate::config::{AppSettings, GlobalSettings, Latency};
use crate::egui_settings::{ReflectDisplay, SettingsApplied, SettingsClosed};
use crate::post_process::ShaderPath;
// `wine` is Linux-only and this file is not, so the keys have to be nameable
// everywhere.
#[cfg(target_os = "linux")]
use crate::wine::{META_DIALOG_RES, META_RES, PICK};
#[cfg(all(not(target_os = "linux"), test))]
const META_RES: &str = "wine_res";
#[cfg(all(not(target_os = "linux"), test))]
const META_DIALOG_RES: &str = "wine_dialog_res";
#[cfg(all(not(target_os = "linux"), test))]
const PICK: &str = "pick";

#[derive(Default, Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Display)]
pub enum Resolution {
    /// Leave the size to the release: its name, tags or `overrides.toml`.
    #[default]
    Auto,
    Res320x200,
    Res512x384,
    Res640x480,
    Res800x600,
    Res1024x768,
    Res1280x1024,
    Res800x450,
    Res1024x576,
    Res1280x720,
    Res1920x1080,
    Res2560x1440,
}

impl Resolution {
    /// `WIDTHxHEIGHT`, or `None` for [`Resolution::Auto`].
    pub fn as_meta(&self) -> Option<&'static str> {
        match self {
            Resolution::Auto => None,
            Resolution::Res320x200 => Some("320x200"),
            Resolution::Res512x384 => Some("512x384"),
            Resolution::Res640x480 => Some("640x480"),
            Resolution::Res800x600 => Some("800x600"),
            Resolution::Res1024x768 => Some("1024x768"),
            Resolution::Res1280x1024 => Some("1280x1024"),
            Resolution::Res800x450 => Some("800x450"),
            Resolution::Res1024x576 => Some("1024x576"),
            Resolution::Res1280x720 => Some("1280x720"),
            Resolution::Res1920x1080 => Some("1920x1080"),
            Resolution::Res2560x1440 => Some("2560x1440"),
        }
    }
}

impl std::fmt::Display for Resolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_meta().unwrap_or("Auto"))
    }
}

#[derive(Default, Debug, Clone, PartialEq, Reflect)]
pub struct WineSettings {
    pub resolution: Resolution,
    /// Stop at the demo's own setup dialog instead of driving it.
    pub show_startup_dialog: bool,
}

#[derive(Default, Clone, Debug, PartialEq, Reflect)]
pub enum CpuType {
    #[default]
    Auto,
    X386,
    Pentium,
    MMx,
}

impl CpuType {
    pub fn as_meta(&self) -> &'static str {
        match self {
            CpuType::Auto => "auto",
            CpuType::X386 => "386",
            CpuType::Pentium => "pentium_slow",
            CpuType::MMx => "pentium_mmx",
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Reflect)]
pub enum CpuCycles {
    #[default]
    Auto, // "auto"
    X8080,      // 300
    X286,       // 3000
    X386,       // 8000
    X486,       // 25000
    XPentium,   // 50000
    XPentiumo2, // 100000
    XPentiumo3, // 200000
    Max,        // "max"
}

impl CpuCycles {
    pub fn as_meta(&self) -> &'static str {
        match self {
            CpuCycles::Auto => "auto",
            CpuCycles::X8080 => "300",
            CpuCycles::X286 => "3000",
            CpuCycles::X386 => "8000",
            CpuCycles::X486 => "25000",
            CpuCycles::XPentium => "50000",
            CpuCycles::XPentiumo2 => "100000",
            CpuCycles::XPentiumo3 => "200000",
            CpuCycles::Max => "max",
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq, Reflect)]
pub struct DosSettings {
    pub cycles: CpuCycles,
    pub cpu_type: CpuType,
}

#[derive(Default, Clone, Debug, PartialEq, Reflect)]
pub enum ChipMemSize {
    #[default]
    Auto,
    Kb512,
    Mb1,
    Mb2,
}

impl ChipMemSize {
    /// In the core's 512K units.
    pub fn as_meta(&self) -> &'static str {
        match self {
            ChipMemSize::Auto => "",
            ChipMemSize::Kb512 => "1",
            ChipMemSize::Mb1 => "2",
            ChipMemSize::Mb2 => "4",
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Reflect)]
pub enum SlowMemSize {
    #[default]
    Auto,
    Mb0,
    Kb512,
}

impl SlowMemSize {
    /// In the core's 256K units.
    pub fn as_meta(&self) -> &'static str {
        match self {
            SlowMemSize::Auto => "",
            SlowMemSize::Mb0 => "0",
            SlowMemSize::Kb512 => "2",
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Reflect)]
pub enum FastMemSize {
    #[default]
    Auto,
    Mb0,
    Mb2,
    Mb8,
    Mb32,
    Mb128,
}

impl FastMemSize {
    /// Zorro II and Zorro III sizes in MB; past 8 MB it has to be Zorro III.
    pub fn as_meta(&self) -> (&'static str, &'static str) {
        match self {
            FastMemSize::Auto => ("", ""),
            FastMemSize::Mb0 => ("0", "0"),
            FastMemSize::Mb2 => ("2", "0"),
            FastMemSize::Mb8 => ("8", "0"),
            FastMemSize::Mb32 => ("0", "32"),
            FastMemSize::Mb128 => ("0", "128"),
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Reflect)]
pub enum Machine {
    #[default]
    Auto,
    A500,
    A500P,
    A1200,
    A3000,
    A4000,
}

impl Machine {
    pub fn as_meta(&self) -> &'static str {
        match self {
            Machine::Auto => "",
            Machine::A500 => "A500",
            Machine::A500P => "A500P",
            Machine::A1200 => "A1200",
            Machine::A3000 => "A3000",
            Machine::A4000 => "A4040",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Reflect)]
pub struct AmigaSettings {
    pub chip_mem: ChipMemSize,
    pub slow_mem: SlowMemSize,
    pub fast_mem: FastMemSize,
    pub machine: Machine,
    pub drive_sound: bool,
}

impl Default for AmigaSettings {
    fn default() -> Self {
        Self {
            chip_mem: Default::default(),
            slow_mem: Default::default(),
            fast_mem: Default::default(),
            machine: Default::default(),
            drive_sound: true,
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Reflect)]
pub enum RecordSource {
    #[default]
    Original,
    Resampled,
}

#[derive(Debug, Clone, PartialEq, Reflect)]
pub struct RecordingSettings {
    pub source: RecordSource,
    pub start_on_audio: bool,
    pub stop_on_silence: bool,
    pub mp3: bool,
}

impl Default for RecordingSettings {
    fn default() -> Self {
        Self {
            source: RecordSource::default(),
            start_on_audio: true,
            stop_on_silence: true,
            mp3: true,
        }
    }
}

impl RecordingSettings {
    pub fn options(&self) -> retro_core::audio_recorder::RecorderOptions {
        use retro_core::audio_recorder::{RecordSource as Source, RecorderOptions};
        RecorderOptions {
            source: match self.source {
                RecordSource::Original => Source::Original,
                RecordSource::Resampled => Source::Resampled,
            },
            start_on_audio: self.start_on_audio.then_some(0.01),
            stop_on_silence: self
                .stop_on_silence
                .then_some(std::time::Duration::from_secs(3)),
            mp3: self.mp3,
            tags: Default::default(),
        }
    }
}

/// The settings the dialog edits.
///
/// The resource is seeded from the command line in `main` and thereafter holds
/// what was last applied, which is both what a fresh open shows and the
/// baseline [`apply_settings`] compares against.
#[derive(Resource, Reflect, Clone, Debug, Default)]
pub struct DemarcSettings {
    pub fullscreen: bool,
    pub background: Color,

    pub c64_fast_load: bool,

    /// Draw the picker with larger text.
    pub zoom_launcher: bool,

    pub latency: Latency,

    /// Every display frame without a new emulator frame is black: sharper
    /// motion at 100 and 120 Hz, but darker.
    pub black_frame_insertion: bool,

    pub crt_limit: f32,
    pub downsample_limit: f32,

    pub dos: DosSettings,

    pub amiga: AmigaSettings,

    pub recording: RecordingSettings,

    #[cfg(target_os = "linux")]
    pub wine: WineSettings,
}

/// Puts an applied [`DemarcSettings`] into effect.
///
/// Field by field against the last applied value, rather than writing all of
/// them: the dialog edits a snapshot, and a field it never touched must not
/// clobber what something else did while it was open -- RightAlt+F moving the
/// window, say.
pub fn apply_settings(
    mut reader: MessageReader<SettingsApplied<DemarcSettings>>,
    mut current: ResMut<DemarcSettings>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut clear_color: ResMut<ClearColor>,
    mut app_settings: ResMut<AppSettings>,
    mut shader_path: ResMut<ShaderPath>,
    mut global: ResMut<GlobalSettings>,
    mut closed: MessageReader<SettingsClosed<DemarcSettings>>,
    mut cmds: MessageWriter<CmdMessage>,
    mut needs_reload: Local<bool>,
) {
    for SettingsApplied(new) in reader.read() {
        *needs_reload |= new.latency != current.latency
            || new.c64_fast_load != current.c64_fast_load
            || new.dos != current.dos
            || new.amiga != current.amiga;
        #[cfg(target_os = "linux")]
        {
            *needs_reload |= new.wine != current.wine;
        }
        if new.fullscreen != current.fullscreen {
            window.mode = if new.fullscreen {
                WindowMode::BorderlessFullscreen(MonitorSelection::Current)
            } else {
                WindowMode::Windowed
            };
        }
        if new.background != current.background {
            clear_color.0 = new.background;
        }
        if new.latency != current.latency {
            app_settings.latency = new.latency;
            app_settings
                .system
                .set_meta("latency", new.latency.setting().latency.to_string());
        }
        if new.c64_fast_load != current.c64_fast_load {
            global
                .0
                .insert("c64_fast_load", new.c64_fast_load.to_string());
        }
        if new.crt_limit != current.crt_limit {
            app_settings.crt_limit = new.crt_limit;
        }
        if new.downsample_limit != current.downsample_limit {
            shader_path.downsample_limit = new.downsample_limit;
        }
        if new.dos.cycles != current.dos.cycles {
            app_settings
                .system
                .set_meta("dosbox_pure_cycles", new.dos.cycles.as_meta().into());
        }
        if new.dos.cpu_type != current.dos.cpu_type {
            app_settings
                .system
                .set_meta("dosbox_pure_cpu_type", new.dos.cpu_type.as_meta().into());
        }
        if new.amiga != current.amiga {
            apply_amiga(
                &new.amiga,
                &current.amiga,
                &mut app_settings.system.meta_mut(),
            );
        }
        #[cfg(target_os = "linux")]
        if new.wine != current.wine {
            apply_wine(
                &new.wine,
                &current.wine,
                &mut app_settings.system.meta_mut(),
            );
        }
        *current = new.clone();
    }
    if closed.read().count() > 0 && std::mem::take(&mut *needs_reload) {
        cmds.write(CmdMessage(Cmd::Reload));
    }
}

/// An empty value removes the key, so the release's own meta applies again.
fn set_meta(meta: &mut HashMap<String, String>, key: &str, value: &str) {
    if value.is_empty() {
        meta.remove(key);
    } else {
        meta.insert(key.to_owned(), value.to_owned());
    }
}

fn apply_amiga(new: &AmigaSettings, old: &AmigaSettings, meta: &mut HashMap<String, String>) {
    if new.machine != old.machine {
        set_meta(meta, "amiberry_model", new.machine.as_meta());
    }
    if new.chip_mem != old.chip_mem {
        set_meta(meta, "amiberry_chipmem_size", new.chip_mem.as_meta());
    }
    if new.slow_mem != old.slow_mem {
        set_meta(meta, "amiberry_bogomem_size", new.slow_mem.as_meta());
    }
    if new.fast_mem != old.fast_mem {
        let (fast, z3) = new.fast_mem.as_meta();
        set_meta(meta, "amiberry_fastmem_size", fast);
        set_meta(meta, "amiberry_z3mem_size", z3);
    }
    if new.drive_sound != old.drive_sound {
        let value = if new.drive_sound {
            "enabled"
        } else {
            "disabled"
        };
        set_meta(meta, "amiberry_floppy_sound", value);
    }
}

/// Writes the wine fields that changed as run-wide meta.
#[cfg(any(target_os = "linux", test))]
fn apply_wine(new: &WineSettings, old: &WineSettings, meta: &mut HashMap<String, String>) {
    if new.resolution != old.resolution {
        set_meta(meta, META_RES, new.resolution.as_meta().unwrap_or(""));
    }
    if new.show_startup_dialog != old.show_startup_dialog {
        set_meta(
            meta,
            META_DIALOG_RES,
            if new.show_startup_dialog { PICK } else { "" },
        );
    }
}

#[cfg(test)]
#[path = "tests/demarc_settings_tests.rs"]
mod tests;
