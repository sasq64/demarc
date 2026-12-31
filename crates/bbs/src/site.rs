//! What there is to call.

use std::path::Path;

use anyhow::Result;
use database::emu_file::EmuFile;
use database::files::{DbFilter, collect_db};
use indexmap::IndexMap;
use navigator::{Navigator, setup_navigator};

pub struct Site {
    /// As [`setup_navigator`] knows the database.
    pub name: &'static str,
    /// See `art.rs`.
    pub logo: &'static str,
    /// Rows of the main menu to leave out.
    pub hidden: &'static [&'static str],
    /// Rows of the main menu whose list has to be fetched first.
    pub online: &'static [(&'static str, fn() -> Result<()>)],
}

pub static CSDB: Site = Site {
    name: "CSDb",
    logo: include_str!("../art/csdb.txt"),
    // Two cartridges of the emulator.
    hidden: &["System"],
    online: &[("New Releases", || database::csdb_latest::new_releases().map(|_| ()))],
};

impl Site {
    /// The lists of `files`, at the main menu.
    pub(crate) fn navigator(&self, files: &'static [EmuFile]) -> Result<Navigator> {
        let mut navigator = Navigator::new();
        // The directory is that of the hidden cartridges.
        setup_navigator(&IndexMap::from([(self.name.to_owned(), files)]), &mut navigator, Path::new(""))?;
        navigator.goto_path(vec![self.name.to_owned()]);
        Ok(navigator)
    }
}

pub fn load_db(path: &Path) -> Result<&'static [EmuFile]> {
    let mut files = Vec::new();
    collect_db(path, &DbFilter::default(), &mut files)?;
    // The best first, and what has no rank last.
    files.sort_by_key(|file| file.game_info.rank.wrapping_sub(1));
    Ok(files.leak())
}
