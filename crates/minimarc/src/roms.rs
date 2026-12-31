//! The files the user brings: where machine ROMs are dropped, picking ROMs and
//! releases on Android, and finding the ROMs in what was picked.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use anyhow::Result;

/// The size of the largest ROM.
pub const MAX_ROM_SIZE: u64 = 0x80000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RomKind {
    Kickstart,
    Tos,
}

impl RomKind {
    pub fn name(self) -> &'static str {
        match self {
            RomKind::Kickstart => "Kickstarts",
            RomKind::Tos => "TOS",
        }
    }

    /// Where the core's side keeps them.
    fn dest(self) -> PathBuf {
        match self {
            RomKind::Kickstart => release_io::amiga::amiga_system_dir(),
            RomKind::Tos => release_io::atari_st::tos_dir(),
        }
    }

    /// Where the user can copy ROMs of their own.
    pub fn user_dir(self) -> PathBuf {
        let name = match self {
            RomKind::Kickstart => "kickstarts",
            RomKind::Tos => "tos",
        };
        USER_DIR
            .get()
            .map(|dir| dir.join(name))
            .unwrap_or_else(|| self.dest())
    }

    /// Install the missing ROMs out of [`user_dir`](Self::user_dir), whatever
    /// they are called there. Returns how many.
    pub fn import(self) -> Result<usize> {
        let import = match self {
            RomKind::Kickstart => crate::amiga::import_kickstarts,
            RomKind::Tos => crate::tos::import_tos,
        };
        import(&self.user_dir(), &self.dest())
    }
}

/// What the user picks files for.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Roms(RomKind),
    /// Releases for the Local folder.
    Local,
}

/// The ROMs a release could not start without.
#[derive(Debug)]
pub struct MissingRoms {
    pub kind: RomKind,
    pub names: String,
}

impl std::fmt::Display for MissingRoms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self.kind {
            RomKind::Kickstart => "Kickstart ROMs",
            RomKind::Tos => "TOS ROM",
        };
        write!(f, "Missing {kind}: {}", self.names)
    }
}

impl std::error::Error for MissingRoms {}

static USER_DIR: OnceLock<PathBuf> = OnceLock::new();

/// The directory holding the user's ROM directories, which are created.
#[cfg(target_os = "android")]
pub fn set_user_dir(dir: PathBuf) -> Result<()> {
    let _ = USER_DIR.set(dir);
    for kind in [RomKind::Kickstart, RomKind::Tos] {
        std::fs::create_dir_all(kind.user_dir())?;
    }
    Ok(())
}

/// Call `found` with every file in `from`, and in the zips in it, that is
/// small enough to be a ROM, and the path it has.
pub fn for_each_rom(from: &Path, mut found: impl FnMut(&[u8], &Path) -> Result<()>) -> Result<()> {
    let Ok(entries) = std::fs::read_dir(from) else {
        return Ok(());
    };
    for path in entries.flatten().map(|e| e.path()) {
        if let Ok(file) = std::fs::File::open(&path)
            && let Ok(mut zip) = zip::ZipArchive::new(file)
        {
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i)?;
                if entry.is_file() && entry.size() <= MAX_ROM_SIZE {
                    let mut data = vec![];
                    entry.by_ref().take(MAX_ROM_SIZE).read_to_end(&mut data)?;
                    found(&data, &path.join(entry.name()))?;
                }
            }
            continue;
        }
        if std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX_ROM_SIZE) {
            found(&std::fs::read(&path)?, &path)?;
        }
    }
    Ok(())
}

/// What the user was last asked to pick.
static PICKING: Mutex<Option<Pick>> = Mutex::new(None);
/// How many files were copied, once they are.
static PICKED: Mutex<Option<usize>> = Mutex::new(None);

/// What the user has picked files for since the last call, and how many.
pub fn take_picked() -> Option<(Pick, usize)> {
    let count = PICKED.lock().unwrap().take()?;
    Some(((*PICKING.lock().unwrap())?, count))
}

/// `MiniActivity.nativeFilesPicked()`, once the picked files are copied.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_demarc_c64_MiniActivity_nativeFilesPicked(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    count: i32,
) {
    *PICKED.lock().unwrap() = Some(count.max(0) as usize);
}

/// Let the user pick files to copy into the directory for `what`.
#[cfg(target_os = "android")]
pub fn pick(what: Pick) {
    use jni::JavaVM;
    use jni::objects::JObject;

    let Some(app) = crate::web::app() else {
        return;
    };
    // Zips of ROMs can be well over a ROM's size.
    let (dir, max_size) = match what {
        Pick::Roms(kind) => (kind.user_dir(), 16 << 20),
        Pick::Local => (crate::paths::local_dir(), i64::MAX),
    };
    *PICKING.lock().unwrap() = Some(what);
    let result = (|| -> jni::errors::Result<()> {
        // SAFETY: both pointers stay valid for as long as the activity.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let mut env = vm.attach_current_thread()?;
        let dest = env.new_string(dir.to_string_lossy())?;
        let call = env.call_method(
            &activity,
            "pickFiles",
            "(Ljava/lang/String;J)V",
            &[(&dest).into(), max_size.into()],
        );
        if call.is_err() {
            let _ = env.exception_clear();
        }
        call.map(|_| ())
    })();
    if let Err(e) = result {
        tracing::warn!("Can't pick files for {what:?}: {e}");
    }
}

#[cfg(test)]
#[path = "tests/roms_tests.rs"]
mod tests;
