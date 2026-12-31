//! The app in VR.

use super::*;

mod app;
mod book;
mod drop;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod gamepad;
mod floppies;
pub(crate) mod made;
mod model_keys;
mod objects;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod pace;
mod pack;
mod pages;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod panel;
mod posters;
mod room;
mod scene;
mod shelf;
mod terminal;
mod things;
mod xr;
mod zone;

pub use app::VrApp;
#[cfg(not(target_os = "android"))]
pub use xr::run;
#[cfg(target_os = "android")]
pub(super) use xr::run;
