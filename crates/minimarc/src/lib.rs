//! `minimarc` — demarc cut down to one thing: browsing the csdb database and
//! playing what is picked in VICE. winit, wgpu, egui and cpal, no Bevy, which
//! is the stack the Android build needs — see `docs/ANDROID.md`.

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod amiga;
#[cfg(target_os = "android")]
mod android;
mod dbsync;
#[cfg(feature = "quest")]
mod disks;
#[cfg(feature = "quest")]
mod documents;
#[cfg(feature = "quest")]
mod drawing;
#[cfg(feature = "quest")]
mod files;
mod key_table;
mod load;
mod media;
pub mod pager;
mod paths;
#[cfg(feature = "quest")]
mod places;
pub mod platform;
pub mod player;
mod roms;
pub mod settings;
#[cfg(feature = "quest")]
mod ssh;
mod stars;
mod tos;
pub mod ui;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod web;

/// What the UI is written in.
pub(crate) const FONT: &[u8] = include_bytes!("../../../system/font.ttf");
