//! Starting a machine without a release.

use anyhow::ensure;
use release_io::amiga_config::{AmigaMeta, Kickstart, Machine};
use release_io::cbmconvert::{self, CwdGuard};
use release_io::m3u::M3u;
use release_io::utils::get_ext;
use release_io::{c64, hard_drive};

use super::*;

/// The Retro Replay's image that stops at its menu.
const RETRO_REPLAY: &str = "rr38ppal.crt";

const C64_DISK: &str = "floppy.d64";

/// What a machine is started with.
#[derive(Clone, Debug)]
pub struct Boot {
    pub platform: Platform,
    /// In the C64's port.
    pub retro_replay: bool,
    /// The disk image in the first drive, and whether its back is up.
    pub disk: Option<(PathBuf, bool)>,
    /// The image of the Amiga's.
    pub hard_drive: PathBuf,
}

/// A machine that was started so.
#[derive(Clone, Debug)]
pub struct Booted {
    pub boot: Boot,
    /// It has nothing to boot but a disk.
    pub waits: bool,
    /// The core started with the disk.
    pub has_disk: bool,
}

impl Boot {
    pub fn new(platform: Platform, retro_replay: bool) -> Self {
        let hard_drive = crate::paths::local_dir().join("HardDrives/Amiga.hdf");
        Self { platform, retro_replay, disk: None, hard_drive }
    }
}

pub(super) fn boot(boot: &Boot) -> Result<Demo> {
    let platform = boot.platform;
    let mut waits = false;
    // The cores can lose what is inserted before they have started.
    let mut work = match (platform, &boot.disk) {
        (Platform::C64, Some((image, flipped))) => c64_disk(image, *flipped)
            .inspect_err(|e| tracing::warn!("Could not insert {}: {e:#}", image.display()))
            .map(|disk| {
                let (path, temp_dir) = disk.into_parts();
                let mut work = WorkFile::new(path);
                work.temp_dir = temp_dir;
                work
            })
            .unwrap_or_else(|_| WorkFile::new("")),
        (Platform::AtariSt | Platform::AtariXl | Platform::Dos, Some((image, _))) => WorkFile::new(image),
        _ => WorkFile::new(""),
    };
    let has_disk = !work.path.as_os_str().is_empty() || platform == Platform::Amiga;
    if platform == Platform::C64 && has_disk {
        work.set_meta("vice_autostart", "disabled");
    }
    match platform {
        Platform::Amiga => {
            check_kickstarts()?;
            waits = !hard_drive::prepare(&boot.hard_drive, boot.disk.is_some())?;
            work = WorkFile::new_dir()?;
            work.path.push("a1200.uae");
            work.set_machine(Machine::A1200);
        }
        Platform::AtariSt => crate::tos::check_tos("st")?,
        Platform::C64 if boot.retro_replay => work.set_meta("vice_cartridge", RETRO_REPLAY),
        // The one in the room.
        Platform::Spectrum => work.set_meta("fuse_machine", "Spectrum 48K"),
        // Else it starts its self test.
        Platform::AtariXl => work.set_meta("atari800_internalbasic", "enabled"),
        _ => {}
    }
    let mut meta = work.get_all_meta();
    set_disk_sound(&mut meta);
    for (key, val) in meta {
        work.set_meta(&key, val);
    }
    set_defaults(platform, &mut work);
    if platform == Platform::Amiga {
        std::fs::write(&work.path, amiga_config(&work, boot)?)?;
    }
    Ok(Demo {
        platform,
        work,
        events: Vec::new(),
        info: String::new(),
        picture: None,
        booted: Some(Booted { boot: boot.clone(), waits, has_disk }),
    })
}

/// Amiberry adds a drive that boots to a shell when it is given the hard drive itself. A config does not have the
/// options that are read before it.
fn amiga_config(work: &WorkFile, boot: &Boot) -> Result<String> {
    let kickstart = release_io::amiga::amiga_system_dir().join(<&str>::from(Kickstart::V31A1200));
    let mut lines = vec![
        "quickstart=A1200,0".to_owned(),
        format!("kickstart_rom_file={}", kickstart.display()),
        format!("hardfile2=rw,DH0:{},0,0,0,512,0", std::path::absolute(&boot.hard_drive)?.display()),
        format!("floppy_speed={}", work.get_meta_or("amiberry_floppy_speed", "100")),
    ];
    if let Some((image, _)) = &boot.disk {
        lines.push(format!("floppy0={}", std::path::absolute(image)?.display()));
    }
    if work.is_enabled("amiberry_jit") {
        let off = ["cpu_cycle_exact", "cpu_memory_cycle_exact", "blitter_cycle_exact", "cpu_compatible"];
        lines.extend(off.map(|key| format!("{key}=false")));
        lines.push("cachesize=16384".into());
    }
    if work.is_enabled("amiberry_floppy_sound") {
        let volume = work.get_meta_or("amiberry_floppy_sound_volume", "67").parse().unwrap_or(67);
        lines.extend((0..4).map(|drive| format!("floppy{drive}sound=1")));
        lines.push(format!("floppy_volume={}", 100 - volume.min(100)));
    }
    Ok(lines.join("\n") + "\n")
}

/// `image` as a disk image that can go in the drive of a C64 that runs. VICE takes a program for a cartridge,
/// and starts again with it.
pub fn c64_disk(image: &Path, flipped: bool) -> Result<WorkFile> {
    let (mut work, _) = unpack_for(Platform::C64, image, &HashMap::new(), None)?;
    if get_ext(&work.path) == "m3u" {
        let files = M3u::from_file(&work.path)?.files;
        let side = files.get(usize::from(flipped)).or(files.first()).context("no disks")?;
        work.path = work.path.with_file_name(side);
    }
    match get_ext(&work.path).as_str() {
        "d64" | "d81" => return Ok(work),
        "crt" | "tap" => bail!("{} is not a disk", work.path.display()),
        _ => work.make_temp()?,
    }
    let dir = work.temp_dir().context("no temp dir")?;
    let mut programs = c64::bootable_files(&dir)?;
    programs.retain(|path| !["crt", "tap"].contains(&get_ext(path).as_str()));
    let programs = programs.iter().map(|path| path.to_string_lossy().into_owned());
    let _guard = CwdGuard::enter(&dir);
    let code = cbmconvert::run(["-n", "-D4o", C64_DISK].map(String::from).into_iter().chain(programs));
    work.path = dir.join(C64_DISK);
    ensure!(code == 0 && work.path.is_file(), "cbmconvert failed on {} ({code})", image.display());
    Ok(work)
}

#[cfg(test)]
#[path = "../tests/boot_tests.rs"]
mod tests;
