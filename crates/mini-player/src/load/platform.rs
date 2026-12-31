//! What each platform needs done to a release before it starts.

use super::*;

const ADAPTIVE_CYCLES: u32 = 50_000;
/// The tracker core that loads `path`, by its type at either end of the name.
pub(super) fn tracker_core(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_str()?.to_lowercase();
    let named = |exts: &[&str]| {
        exts.iter()
            .any(|e| name.ends_with(&format!(".{e}")) || name.starts_with(&format!("{e}.")))
    };
    if named(&["mod", "stk", "nst", "m15"]) {
        Some(PROTRACKER_CORE)
    } else if named(&["xm", "ft", "s3m", "stm", "fst", "digi", "bem"]) {
        Some(FASTTRACKER_CORE)
    } else {
        None
    }
}

/// The Atari `file` runs on, as far as it shows before it is unpacked.
pub(super) fn expected_machine(file: &EmuFile, over: Option<&Override>) -> &'static str {
    let given = over.and_then(|o| o.meta.get("hatari_machinetype"));
    let falcon = match given {
        Some(machine) => *machine == "falcon",
        None => atari_platform(file) == Some(FALCON_PLATFORM),
    };
    if falcon { "falcon" } else { "st" }
}

/// Make a fixed speed a phone may not reach the limit of an adaptive one.
/// Slower ones are left exact, as what they are for is timing.
pub(super) fn cap_cycles(work: &mut WorkFile) {
    let cycles = work.get_meta_or("dosbox_pure_cycles", "");
    if cycles.parse().is_ok_and(|n: u32| n >= ADAPTIVE_CYCLES) {
        work.set_meta("dosbox_pure_cycles", "max");
        work.set_meta("dosbox_pure_cycles_max", cycles);
    }
}

pub(super) fn check_kickstarts() -> Result<()> {
    let dir = amiga::amiga_system_dir();
    if let Err(e) = RomKind::Kickstart.import() {
        tracing::warn!("Could not import Kickstarts: {e:#}");
    }
    let missing = crate::amiga::missing_kickstarts(&dir);
    if !missing.is_empty() {
        let names: Vec<_> = missing.iter().map(|rom| rom.version).collect();
        return Err(MissingRoms {
            kind: RomKind::Kickstart,
            names: names.join(", "),
        }
        .into());
    }
    Ok(())
}

pub(super) fn unpack_for(
    platform: Platform,
    path: &std::path::Path,
    meta: &HashMap<String, String>,
    over: Option<&Override>,
) -> Result<(WorkFile, Platform)> {
    let mut work = release_io::unpack_release(path, meta)
        .with_context(|| format!("Could not unpack {}", path.display()))?;
    if let Some(over) = over {
        release_io::apply_override(&mut work, over, &retro_core::system_dir())?;
    }
    match platform {
        Platform::C64 => {
            if !release_io::c64::prepare(&mut work, false, false)? && !sid_to_prg(&mut work)? {
                bail!("Nothing in this release runs on a C64");
            }
        }
        Platform::Amiga => {
            if !amiga::prepare(&mut work, &amiga::AmigaOpts::default())? {
                bail!("Nothing in this release runs on an Amiga");
            }
        }
        Platform::Dos => {
            if !dos::prepare(&mut work, dos::Accept::Programs)? {
                bail!("Nothing in this release runs in DOS");
            }
        }
        Platform::AtariSt => {
            if !atari_st::prepare(&mut work, false)? {
                bail!("Nothing in this release runs on an Atari ST");
            }
        }
        Platform::AtariXl => {
            if !atari_xl::prepare(&mut work)? {
                bail!("Nothing in this release runs on an Atari XL");
            }
        }
        Platform::Spectrum => {
            if !spectrum::prepare(&mut work)? {
                bail!("Nothing in this release runs on a ZX Spectrum");
            }
        }
        Platform::Cpc => {
            if !amstrad::prepare(&mut work)? {
                bail!("No Amstrad CPC disk in this release");
            }
        }
        Platform::Tic80 => {
            if !tic80::prepare(&mut work)? {
                bail!("No TIC-80 cartridge in this release");
            }
        }
        Platform::Picture => {
            let Some(found) = files_in(&work.path)
                .into_iter()
                .filter_map(|p| Some((picture_rank(&p)?, p)))
                .min_by_key(|(rank, _)| *rank)
            else {
                bail!("No picture in this release");
            };
            work.path = found.1;
        }
        Platform::Tracker(_) => {
            let Some((core, path)) = files_in(&work.path)
                .into_iter()
                .find_map(|p| Some((tracker_core(&p)?, p)))
            else {
                bail!("No ProTracker or Fasttracker module in this release");
            };
            work.path = path;
            return Ok((work, Platform::Tracker(core)));
        }
    }
    Ok((work, platform))
}

/// Turn the first SID tune in `work` into a program that plays it.
fn sid_to_prg(work: &mut WorkFile) -> Result<bool> {
    let is_sid = |p: &Path| {
        p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sid"))
            || release_io::utils::read_header(p, 4)
                .is_ok_and(|h| h == b"PSID" || h == b"RSID")
    };
    let Some(sid) = files_in(&work.path).into_iter().find(|p| is_sid(p)) else {
        return Ok(false);
    };
    let data = std::fs::read(&sid)?;
    let tune = psid64::SidFile::parse(&data)?;
    let prg = psid64::Psid64::default().convert_tune(&tune, None)?.prg;
    if work.temp_dir.is_none() {
        work.temp_dir = Some(tempfile::Builder::new().prefix("minimarc-").tempdir()?);
    }
    let name = Path::new(sid.file_name().unwrap_or_default()).with_extension("prg");
    let path = work.temp_dir.as_ref().unwrap().path().join(name);
    std::fs::write(&path, prg)?;
    work.path = path;
    if tune.sid_model == psid64::SidModel::Mos6581 {
        work.set_meta("vice_sid_model", "6581");
    }
    Ok(true)
}
