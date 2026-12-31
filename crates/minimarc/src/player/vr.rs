//! The app in VR.

use super::*;

mod book;
mod drop;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(super) mod gamepad;
pub(crate) mod made;
mod model_keys;
mod objects;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod pace;
mod pack;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod panel;
mod posters;
mod room;
pub(super) mod scene;
mod shelf;
pub(super) mod terminal;
mod things;
mod xr;
mod zone;

#[cfg(not(target_os = "android"))]
pub use xr::run;
#[cfg(target_os = "android")]
pub(super) use xr::run;
