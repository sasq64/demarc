//! What the files of the Local folder are.

use std::path::{Path, PathBuf};

/// The extensions of what is a document.
const KINDS: [&str; 3] = ["pdf", "cbz", "cbr"];
/// What the disk images of a system are called.
const SYSTEMS: [(&str, &[&str]); 5] = [
    ("Amiga", &["adf", "dms"]),
    ("C64", &["d64", "dd64", "g64"]),
    ("Atari ST", &["st", "msa", "stx"]),
    ("Atari XL", &["atr"]),
    ("Amstrad CPC", &["dsk"]),
];
/// What a holder or a box has for itself.
pub const CONTAINER: &str = "container.toml";

/// The files in `dir` that are not hidden.
pub fn visible(dir: &Path) -> Vec<PathBuf> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|file| file.path());
    files.filter(|path| path.is_file() && !is_hidden(path)).collect()
}

pub fn is_hidden(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'))
}

pub fn is_document(path: &Path) -> bool {
    KINDS.contains(&release_io::utils::get_ext(path).as_str())
}

/// A 3D model.
pub fn is_prop(path: &Path) -> bool {
    release_io::utils::get_ext(path) == "glb"
}

pub fn system(extension: &str) -> Option<&'static str> {
    SYSTEMS.iter().find(|(_, all)| all.contains(&extension)).map(|(name, _)| *name)
}

pub fn is_image(path: &Path) -> bool {
    system(&release_io::utils::get_ext(path)).is_some()
}
