//! CSDb as a BBS of the C64 era. A [`Bbs`] is a [`Screen`] of characters and the pages that draw on it;
//! the program it is in passes on keys, shows the screen and is its [`Host`].

mod art;
#[cfg(feature = "desktop")]
pub mod disk;
pub mod font;
mod host;
mod job;
mod page;
mod pages;
mod screen;
mod site;

pub use host::Host;
pub use page::{Bbs, Key};
pub use screen::{Color, Screen};
pub use site::{CSDB, Site, load_db};
