//! What `minimarc` and `demarc-vr` share: browsing the csdb database and
//! playing what is picked in VICE. wgpu, egui and cpal, no Bevy, which
//! is the stack the Android build needs — see `docs/ANDROID.md`.

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod amiga;
#[cfg(target_os = "android")]
pub mod android;
mod dbsync;
mod key_table;
pub mod load;
pub mod media;
pub mod pager;
pub mod paths;
pub mod platform;
pub mod player;
pub mod roms;
pub mod settings;
mod stars;
mod tos;
pub mod ui;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub mod web;

/// What the UI is written in.
pub const FONT: &[u8] = include_bytes!("../../../system/font.ttf");
