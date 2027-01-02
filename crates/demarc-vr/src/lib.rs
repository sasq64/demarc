//! `demarc-vr` — minimarc in VR, in a headset or in a window. What plays a release, and
//! the UI, are in `mini-player`; see `docs/QUEST.md`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use database::emu_file::EmuFile;
use retro_core::backend::{Backend, frame_bytes};
use retro_core::libretro;
use tracing::info;
use winit::event::{DeviceId, Touch, TouchPhase};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

#[cfg(target_os = "android")]
use mini_player::{android, web};
use mini_player::{FONT, load, media, paths, platform, roms, settings, ui};
use mini_player::player::*;
use ui::UiRequest;

mod app;
mod book;
mod cartridge;
mod disks;
mod documents;
mod drawing;
mod drop;
mod files;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod gamepad;
mod floppies;
mod game_box;
mod import;
mod made;
mod model_keys;
mod note;
mod objects;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod pace;
mod pack;
mod pages;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod panel;
mod places;
mod posters;
mod prop;
mod room;
mod scene;
mod shelf;
mod ssh;
mod stacking;
mod terminal;
mod things;
mod xr;
mod zone;

pub use app::VrApp;
#[cfg(not(target_os = "android"))]
pub use xr::run;

/// See `mini_player::player::run_android`.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    run_android(app, |app, dbs, data| xr::run(&app, &mut VrApp::new(dbs, Some(data))))
}
