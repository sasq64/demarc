//! Tests that boot real libretro cores against demo content in the repo.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use ringbuf::traits::Split;

use crate::backend::frame_bytes;

use super::*;

/// The cores these tests boot, looked up the way the `minimarc` player does. demarc
/// downloads them on first use; nothing here does, so run demarc once (or point
/// `DEMARC_CORE_DIR` at a build) before running these.
fn core(name: &str) -> PathBuf {
    crate::find_core(name)
        .unwrap_or_else(|| panic!("{name} is not in the core cache; run demarc once to fetch it"))
}

pub fn save_png(emu: &RetroCoreDirect, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let width = emu.state.frame_width as u32;
    let height = emu.state.frame_height as u32;
    let expected = (width as usize) * (height as usize);
    if width == 0 || height == 0 || emu.state.frame.len() < expected {
        return Err("no frame available".into());
    }
    let bytes = frame_bytes(&emu.state.frame[..expected]).to_vec();
    let buf =
        image::RgbaImage::from_raw(width, height, bytes).ok_or("failed to build image buffer")?;
    buf.save(path)?;
    Ok(())
}
/// Paths here are rooted at the repo directory rather than left relative:
/// a conversion running in another test switches the process-wide working
/// directory for its duration (see `cbmconvert::CwdGuard`).
fn root(rel: &str) -> PathBuf {
    Path::new(env!("DEMARC_ROOT")).join(rel)
}

/// The threaded `run()` is non-blocking, so the main loop must give the
/// worker thread time to boot and deliver frames. Drive `emu` until it has
/// produced its first frame, or panic after `timeout`.
fn run_until_frame(emu: &mut dyn Backend, timeout: Duration) {
    let start = Instant::now();
    while emu.get_frame_size().0 == 0 {
        emu.run();
        assert!(
            start.elapsed() < timeout,
            "worker never produced a frame within {timeout:?}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn retro_amiga_works() {
    let core_path = core("amiberry");
    let system_dir = &root("system/amiga");
    let game_path = root("testdata/amiga/rebels.adf");

    let settings = HashMap::new();

    let mut retro_emu =
        RetroCoreDirect::new(&core_path, system_dir, Some(&game_path), settings).unwrap();
    println!("## RUN");
    for _ in 0..200 {
        retro_emu.run();
    }
    save_png(&retro_emu, &root("test_amiga.png")).unwrap();
    // The power, and the drive that it boots from.
    assert_eq!(crate::backend::leds(retro_emu.state()).1 & 0b11, 0b11);
}

/// Boot a self-booting directory under Kickstart 1.3 (A500).
#[test]
fn retro_amiga_dir_works() {
    let core_path = core("amiberry");
    let system_dir = &root("system/amiga");
    let game_path = root("testdata/amiga/o2-intro");

    let mut settings = HashMap::new();
    settings.insert("amiberry_model".into(), "A500".into());

    let mut retro_emu =
        RetroCoreDirect::new(&core_path, system_dir, Some(&game_path), settings).unwrap();
    for _ in 0..200 {
        retro_emu.run();
    }
    save_png(&retro_emu, &root("test_amiga_dir.png")).unwrap();
}

#[test]
fn retro_threaded_works() {
    let core_path = core("amiberry");
    let system_dir = &root("system/amiga");
    let game_path = root("testdata/amiga/rebels.adf");

    let mut settings = HashMap::new();
    settings.insert("amiberry_model".into(), "A500".into());

    let mut emu =
        RetroCoreThreaded::new(&core_path, system_dir, Some(&game_path), settings, false).unwrap();
    // Object-safety / interchangeability check.
    let emu: &mut dyn Backend = &mut emu;

    // Pace the loop so the worker keeps up and the demo advances.
    for _ in 0..200 {
        emu.run();
        std::thread::sleep(Duration::from_millis(2));
    }
    // The worker may still be a few frames behind; make sure we have one.
    run_until_frame(emu, Duration::from_secs(5));
    //emu.save_png(&root("test_amiga_threaded.png")).unwrap();
    let (w, h) = emu.get_frame_size();
    assert!(w > 0 && h > 0, "no frame produced by worker");
}

#[test]
fn a_paused_worker_does_not_free_run_on_a_low_ring() {
    let core_path = core("amiberry");
    let system_dir = &root("system/amiga");
    let game_path = root("testdata/amiga/rebels.adf");

    let mut settings = HashMap::new();
    settings.insert("amiberry_model".into(), "A500".into());

    let mut emu =
        RetroCoreThreaded::new(&core_path, system_dir, Some(&game_path), settings, false).unwrap();

    // With no resampler nothing reaches this ring, so it stays low.
    let sink = crate::audio::AudioSink::default();
    let (producer, _consumer) = ringbuf::HeapRb::<f32>::new(crate::audio::RING_SIZE).split();
    sink.set_producer(producer);
    sink.set_low_water(1);
    emu.set_audio_out(sink.out());
    emu.set_latency(1);

    let stepped_over = |emu: &RetroCoreThreaded, time| {
        std::thread::sleep(time);
        let before = emu.frames_stepped();
        std::thread::sleep(time);
        emu.frames_stepped() - before
    };

    emu.keep_alive(true);
    assert_eq!(stepped_over(&emu, Duration::from_millis(500)), 0);

    emu.keep_alive(false);
    assert!(stepped_over(&emu, Duration::from_millis(500)) > 0);
}

#[test]
fn a_warping_worker_runs_unheard_with_its_queue_full() {
    let core_path = core("vice_x64sc");
    let game = root("testdata/c64/quantum.prg");
    let mut emu = RetroCoreThreaded::new(
        &core_path,
        &root("system"),
        Some(&game),
        HashMap::new(),
        false,
    )
    .unwrap();
    emu.set_latency(1);
    emu.set_warp(true);
    // Far more than the queue holds.
    let deadline = Instant::now() + Duration::from_secs(20);
    while emu.frames_stepped() < 20 {
        assert!(Instant::now() < deadline, "{} frames", emu.frames_stepped());
        std::thread::sleep(Duration::from_millis(5));
    }

    emu.set_warp(false);
    // The frame it was in may still be counted.
    std::thread::sleep(Duration::from_millis(300));
    let before = emu.frames_stepped();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(emu.frames_stepped(), before);
}

#[test]
fn retro_threaded_multi_works() {
    super::set_dupe_cores(true);
    let amiga_core = core("amiberry");
    let vice_core = core("vice_x64sc");
    // The two cores no longer share a system dir — the Amiga one is a subdir of
    // it (see `amiga_system_dir()`).
    let amiga_system = root("system/amiga");
    let vice_system = root("system");
    let amiga_game = root("testdata/amiga/rebels.adf");
    let vice_game = root("testdata/c64/quantum.prg");

    let amiga_settings = || {
        let mut s = HashMap::new();
        s.insert("amiberry_model".to_string(), "A500".to_string());
        s
    };

    let cores = [
        (
            &amiga_core,
            &amiga_system,
            &amiga_game,
            amiga_settings(),
            "test_threaded_amiga_0.png",
        ),
        (
            &amiga_core,
            &amiga_system,
            &amiga_game,
            amiga_settings(),
            "test_threaded_amiga_1.png",
        ),
        (
            &vice_core,
            &vice_system,
            &vice_game,
            HashMap::new(),
            "test_threaded_vice_0.png",
        ),
        (
            &vice_core,
            &vice_system,
            &vice_game,
            HashMap::new(),
            "test_threaded_vice_1.png",
        ),
    ];

    let mut emus: Vec<(&str, RetroCoreThreaded)> = cores
        .iter()
        .map(|(core, system, game, settings, png)| {
            let emu =
                RetroCoreThreaded::new(core, system, Some(game), settings.clone(), false).unwrap();
            (*png, emu)
        })
        .collect();

    // Pace the loop so the workers keep up and the demos advance.
    for _ in 0..200 {
        for (_, emu) in emus.iter_mut() {
            let emu: &mut dyn Backend = emu;
            emu.run();
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    for (path, emu) in emus.iter_mut() {
        // A worker may still be a few frames behind; make sure it has one.
        run_until_frame(emu, Duration::from_secs(5));
        let (w, h) = emu.get_frame_size();
        assert!(w > 0 && h > 0, "no frame produced by worker for {path}");
        //emu.save_png(Path::new(path)).unwrap();
    }
}

/// Different models loading at the same time used to trade Kickstarts through
/// libc's `strtok` and jump to a null opcode handler — see `LOAD_LOCK`.
#[test]
fn retro_amiga_concurrent_loads_work() {
    super::set_dupe_cores(true);
    let core = core("amiberry");
    let barrier = &std::sync::Barrier::new(4);
    let core = &core;
    std::thread::scope(|s| {
        for model in ["A500", "A1200", "A500", "A1200"] {
            s.spawn(move || {
                let settings = HashMap::from([("amiberry_model".to_string(), model.to_string())]);
                barrier.wait();
                let mut emu = RetroCoreDirect::new(
                    core,
                    &root("system/amiga"),
                    Some(&root("testdata/amiga/rebels.adf")),
                    settings,
                )
                .unwrap();
                for _ in 0..50 {
                    emu.run();
                }
                let (w, h) = emu.get_frame_size();
                assert!(w > 0 && h > 0, "no frame from {model}");
            });
        }
    });
}

/// Boots a disc image on pcsx_rearmed, the default PSX core. No BIOS is
/// installed here, so this also covers the HLE path.
///
/// Runs under the PAL region `create_core` now pins, since forcing a region
/// is the one way this default could break a disc that booted on `auto`.
#[test]
fn retro_psx_works() {
    let core_path = core("pcsx_rearmed");
    // A temp dir, not `system/`: PSX needs nothing from it, and the core
    // writes memory-card files into the system dir — which `build.rs` would
    // then pack into the embedded `system.zip`.
    let system_dir = tempfile::Builder::new()
        .prefix("demarc-")
        .tempdir()
        .unwrap();
    let game_path = root("testdata/psx/thisispsx/thisispsx_rc1c_iso.bin");

    let mut meta = HashMap::new();
    meta.insert("pcsx_rearmed_region".to_string(), "PAL".to_string());
    let mut emu =
        RetroCoreDirect::new(&core_path, system_dir.path(), Some(&game_path), meta).unwrap();
    for _ in 0..1000 {
        emu.run();
    }
    // emu.save_png(&root("test_psx.png")).unwrap();

    let (w, h) = emu.get_frame_size();
    assert!(w > 0 && h > 0, "no frame produced");
    let distinct = emu
        .state
        .frame
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len();
    assert!(distinct > 16, "frame looks blank: only {distinct} colours");
}

#[test]
fn retro_vice_works() {
    let core_path = core("vice_x64sc");
    let system_dir = &root("system");
    let game_path = root("testdata/c64/quantum.prg");

    let mut retro_emu =
        RetroCoreDirect::new(&core_path, system_dir, Some(&game_path), HashMap::new()).unwrap();
    println!("## RUN");
    for _ in 0..200 {
        retro_emu.run();
    }
    save_png(&retro_emu, &root("test_d64.png")).unwrap();
    assert_eq!(crate::backend::leds(retro_emu.state()).1 & 1, 1);
}

#[test]
fn settings_reach_the_core() {
    let core_path = core("amiberry");
    let system_dir = &root("system/amiga");
    let game_path = root("testdata/amiga/rebels.adf");

    let mut settings = HashMap::new();
    settings.insert("amiberry_model".into(), "A1200".into());
    settings.insert("amiberry_video_standard".into(), "ntsc".into());

    let retro_emu =
        RetroCoreDirect::new(&core_path, system_dir, Some(&game_path), settings).unwrap();

    let var = |key: &str| {
        retro_emu
            .vars
            .get(key)
            .unwrap_or_else(|| panic!("core never saw {key}, has {:?}", retro_emu.vars))
            .to_string_lossy()
            .into_owned()
    };
    assert_eq!(var("amiberry_model"), "A1200");
    assert_eq!(var("amiberry_video_standard"), "ntsc");
    // Announced by the core, never set by us, so it must have kept its
    // default — this is what proves the core did announce its options.
    assert!(!var("amiberry_floppy_speed").is_empty());
}

#[test]
fn led_bits_keep_state_bits() {
    let state = std::sync::atomic::AtomicU64::new(crate::backend::STATE_SKIPPING);
    threaded::set_led_bits(&state, (3 << 48) | (0b101 << 32));
    let s = state.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(
        s & crate::backend::STATE_SKIPPING,
        crate::backend::STATE_SKIPPING
    );
    assert_eq!(crate::backend::leds(s), (3, 0b101));
}

/// `change` puts a floppy in the drive, which is `unit`, or takes it out.
fn check_drive(unit: &str, change: impl Fn(&mut RetroCoreDirect, Option<&Path>)) {
    let drive = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(drive.path().join("s")).unwrap();
    std::fs::create_dir_all(drive.path().join("c")).unwrap();
    for name in ["Info", "Wait"] {
        std::fs::copy(root("system/amihdd/C").join(name), drive.path().join("c").join(name)).unwrap();
    }
    let script = "C:Wait 3\nC:Info >DH0:first\nC:Wait 8\nC:Info >DH0:second\nC:Wait 1\nEcho >DH0:done ok\n";
    std::fs::write(drive.path().join("s/startup-sequence"), script).unwrap();
    let settings = HashMap::from([("amiberry_model".to_string(), "A1200".to_string())]);
    let mut emu =
        RetroCoreDirect::new(&core("amiberry"), &root("system/amiga"), Some(drive.path()), settings).unwrap();
    if emu.set_floppy_fn.is_none() {
        eprintln!("this amiberry has no amiberry_set_floppy");
        return;
    }
    let image = root("testdata/amiga/desert/disk2.adf");
    change(&mut emu, Some(&image));
    let mut ejected = false;
    for _ in 0..3000 {
        emu.run();
        if !ejected && std::fs::metadata(drive.path().join("first")).is_ok_and(|file| file.len() > 0) {
            // Info has written all of it by then.
            (0..50).for_each(|_| emu.run());
            change(&mut emu, None);
            ejected = true;
        }
        if drive.path().join("done").exists() {
            break;
        }
    }
    let line = |name: &str| {
        let text = String::from_utf8_lossy(&std::fs::read(drive.path().join(name)).unwrap()).into_owned();
        text.lines().find(|line| line.starts_with(unit)).unwrap_or_else(|| panic!("{text}")).to_owned()
    };
    let (first, second) = (line("first"), line("second"));
    assert!(!first.contains("No disk") && second.contains("No disk"), "{first}\n{second}");
}

#[test]
fn an_amiga_reads_a_floppy_in_its_second_drive() {
    check_drive("DF1:", |emu, image| emu.set_floppy(1, image));
}

#[test]
fn an_amiga_reads_a_disk_that_is_inserted_later() {
    check_drive("DF0:", |emu, image| emu.insert_disk(image));
}
