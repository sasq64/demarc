use super::*;
use std::time::{Duration, Instant};

use crate::SysOpts;
use crate::newsys::NewSys;

fn write(dir: &Path, name: &str, body: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, body).unwrap();
    path
}

/// The two cores split by content, not by system: a machine config drives
/// 86Box, everything else runs on DOSBox's own DOS.
#[test]
fn routes_each_kind_of_content_to_its_core() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = write(dir.path(), "486.cfg", "machine = ami486\n");
    assert_eq!(core_for(&cfg), CORE_NAME_86BOX);
    assert_eq!(core_for(Path::new("demo.exe")), CORE_NAME_DOSBOX);
    assert_eq!(core_for(Path::new("go.bat")), CORE_NAME_DOSBOX);
    assert_eq!(core_for(Path::new("tiny.com")), CORE_NAME_DOSBOX);
}

/// How long to give the machine. The XT counts all 640K before it looks
/// for something to boot, which takes about 35 emulated seconds — it
/// reaches BASIC around frame 2400.
const BOOT_FRAME_LIMIT: usize = 4000;

/// Decode one frame in this many. Reading 2000 character cells is not free
/// in a debug build, and neither milestone this test looks for is on
/// screen for less than a second.
const DECODE_EVERY: usize = 4;

/// Wall-clock ceiling, so a core that stops producing frames fails the test
/// instead of hanging it.
const TIMEOUT: Duration = Duration::from_secs(180);

/// Boot a real IBM PC/XT, BIOS and all, and read the screen back.
///
/// Ignored because it needs two things this repo does not and cannot ship:
/// a locally built 86Box core (`just 86box-core`), and IBM's copyrighted BIOS
/// ROMs under `<system dir>/86box/roms/`. With both in place:
///
///   DEMARC_CORE_DIR=external/86box/build-lr/src \
///       cargo test boots_an_ibm_xt -- --ignored --nocapture
///
/// With no disks attached the BIOS should fall through to the Cassette BASIC
/// in ROM, so a successful boot ends on a screen that cannot be mistaken for
/// anything else.
///
/// NOT PASSING on 86Box as it stands: `testdata/pc/ibmxt.cfg` gets through the
/// POST memory count and then resets to a blank screen instead of entering
/// BASIC, over and over. The config still needs work.
#[test]
#[ignore = "needs a locally built 86box core and IBM BIOS ROMs"]
fn boots_an_ibm_xt_to_rom_basic() {
    let roms = system_dir().join("86box").join("roms");
    assert!(
        roms.join("machines").join("ibmxt86").is_dir(),
        "no BIOS ROMs at {} - see testdata/pc/ibmxt.cfg",
        roms.display()
    );
    let font = super::screen::load_font(&roms);

    let cfg = Path::new(env!("DEMARC_ROOT"))
        .join("testdata")
        .join("pc")
        .join("ibmxt.cfg");

    let args = SysOpts::default();
    let systems = NewSys::new(&args);
    let mut loaded = systems
        .load_file(&cfg, &HashMap::new(), None)
        .expect("failed to load the XT config");
    assert_eq!(loaded.system_name, "MS/DOS");

    // Both milestones of a real boot: the BIOS sizing memory, then BASIC.
    let mut post_line: Option<String> = None;
    let mut basic_at: Option<usize> = None;
    let mut last = Vec::new();
    let mut frame = 0;
    let deadline = Instant::now() + TIMEOUT;

    while frame < BOOT_FRAME_LIMIT {
        // The core runs on its own thread and `run` only picks up a frame
        // it has already finished, so a `false` means "nothing ready yet",
        // not "no more frames".
        if !loaded.backend.run() {
            assert!(
                Instant::now() < deadline,
                "the core stopped producing frames"
            );
            std::thread::yield_now();
            continue;
        }
        frame += 1;
        if frame % DECODE_EVERY != 0 {
            continue;
        }

        let mut text = Vec::new();
        loaded.backend.with_frame(&mut |width, height, pixels| {
            if width == 640 && height == 200 {
                text = super::screen::decode(width, height, pixels, &font);
            }
        });
        if text.is_empty() {
            continue;
        }

        // Keep the newest count rather than the first: the POST writes the
        // running total to the same line as it climbs.
        if let Some(line) = text.iter().find(|l| l.ends_with("KB OK")) {
            post_line = Some(line.clone());
        }
        // The banner alone is not enough: it is printed a character at a
        // time, so sampling during it catches a half-drawn line. "Ok" is
        // BASIC's prompt, and only appears once the interpreter is up and
        // everything above it has been written.
        if text[0].contains("IBM Personal Computer Basic") && text.iter().any(|l| l == "Ok") {
            basic_at = Some(frame);
            last = text;
            break;
        }
        last = text;
    }

    let screen = last.join("\n");
    let frame = basic_at.unwrap_or_else(|| {
        panic!("never reached ROM BASIC in {BOOT_FRAME_LIMIT} frames. Last screen:\n{screen}")
    });
    println!("POST: {}", post_line.as_deref().unwrap_or("(never seen)"));
    println!("booted to ROM BASIC at frame {frame}:\n{screen}");

    // The POST memory count has to agree with `mem_size = 640` in the
    // config — the one number the config and the emulated hardware have to
    // negotiate before the machine will come up at all.
    assert_eq!(
        post_line.as_deref().map(str::trim),
        Some("640 KB OK"),
        "unexpected POST memory count"
    );

    assert!(
        last[1].contains("Copyright IBM Corp 1981"),
        "second line was {:?}",
        last[1]
    );
    assert!(
        last[2].ends_with("Bytes free"),
        "third line was {:?}",
        last[2]
    );
}
