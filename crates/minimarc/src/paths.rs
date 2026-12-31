//! The directories with what is the user's.

use std::path::PathBuf;
use std::sync::OnceLock;

static LOCAL_DIR: OnceLock<PathBuf> = OnceLock::new();

#[cfg(not(target_os = "ios"))]
pub fn set_local_dir(dir: PathBuf) {
    let _ = LOCAL_DIR.set(dir);
}

pub fn local_dir() -> PathBuf {
    LOCAL_DIR
        .get()
        .cloned()
        .unwrap_or_else(database::playlists::local_dir)
}

/// Where the terminal's key and known hosts are.
#[cfg(feature = "quest")]
pub fn ssh_dir() -> PathBuf {
    playlist_dir().with_file_name("ssh")
}

/// Where the favorites are kept: the app's data dir on a phone, demarc's
/// playlists elsewhere.
pub fn playlist_dir() -> PathBuf {
    if cfg!(any(target_os = "android", target_os = "ios")) {
        retro_core::system_dir().join("playlists")
    } else {
        database::playlists::default_dir()
    }
}
