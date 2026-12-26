use super::*;

/// Files packaged in the APK (`android/app/src/main/assets/`), and where each
/// one is unpacked under the app's data directory. A core cannot read out of
/// the APK, and VICE looks for cartridge images in `<system dir>/vice/<machine>`.
/// iOS copies the same files out of its app bundle.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) const ASSETS: [(&str, &str); 4] = [
    ("rr38ppal-auto.crt", "vice/C64/rr38ppal-auto.crt"),
    ("rr38ppal.crt", "vice/C64/rr38ppal.crt"),
    ("tar_v2_pal.crt", "vice/C64/tar_v2_pal.crt"),
    (
        database::overrides::FILE_NAME,
        database::overrides::FILE_NAME,
    ),
];

#[cfg(target_os = "ios")]
pub(super) const DB_ASSET: &str = "csdb.txt";

/// The Demozoo releases, cut out of demozoo.txt by `scripts/android_dbs.py`.
#[cfg(target_os = "ios")]
pub(super) const DEMOZOO_DB: &str = "demozoo-mini.txt";

/// What Fuse does not have built in: the Scorpion, which it runs TR-DOS disks
/// on, and the Pentagon.
#[cfg(target_os = "android")]
pub(super) const FUSE_ROMS: [&str; 7] = [
    "256s-0.rom",
    "256s-1.rom",
    "256s-2.rom",
    "256s-3.rom",
    "128p-0.rom",
    "128p-1.rom",
    "trdos.rom",
];

/// The drive skeletons and WHDLoad, unpacked into the system dir.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) const AMIGA_ZIP: &str = "amiga.zip";

/// Write each of `assets`, as `read` gives it, to its place under `dir`.
/// Unconditionally, so a rebuilt app replaces whatever the last one left behind.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) fn install_assets<'a>(
    dir: &std::path::Path,
    assets: impl IntoIterator<Item = (&'a str, &'a str)>,
    mut read: impl FnMut(&str) -> Result<Vec<u8>>,
) -> Result<()> {
    for (name, dest) in assets {
        let data = read(name)?;
        let path = dir.join(dest);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, &data)?;
        info!("Installed {} ({} bytes)", path.display(), data.len());
    }
    Ok(())
}

#[cfg(target_os = "android")]
pub(super) fn read_asset(
    app: &winit::platform::android::activity::AndroidApp,
    name: &str,
) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut asset = app
        .asset_manager()
        .open(&std::ffi::CString::new(name)?)
        .ok_or_else(|| anyhow!("no asset {name} in the APK"))?;
    let mut bytes = Vec::new();
    asset.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A model's file. It is not compressed in the APK, so this is mapped, not read.
#[cfg(all(target_os = "android", feature = "quest"))]
pub(super) fn pack(name: &str) -> &'static [u8] {
    let open = || {
        let file = std::ffi::CString::new(format!("packs/{name}.pack")).ok()?;
        let asset = crate::web::app()?.asset_manager().open(&file)?;
        Box::leak(Box::new(asset)).buffer().ok()
    };
    open().unwrap_or_else(|| panic!("no {name}.pack in the APK"))
}

/// The posters the room starts with, unless there is a directory for them already: what is
/// in it is the user's to change.
#[cfg(all(target_os = "android", feature = "quest"))]
fn install_posters(
    app: &winit::platform::android::activity::AndroidApp,
    dir: &std::path::Path,
) -> Result<()> {
    if dir.exists() {
        return Ok(());
    }
    let assets = app.asset_manager().open_dir(c"posters");
    let names = assets.into_iter().flatten();
    let names: Vec<_> = names.filter_map(|name| name.into_string().ok()).collect();
    // Renamed when it is whole.
    let new = dir.with_extension("new");
    std::fs::create_dir_all(&new)?;
    install_assets(&new, names.iter().map(|name| (&**name, &**name)), |name| {
        read_asset(app, &format!("posters/{name}"))
    })?;
    std::fs::rename(new, dir)?;
    Ok(())
}

/// The drive skeletons out of the APK, and the Kickstarts out of
/// Amiga Forever when it is installed.
#[cfg(target_os = "android")]
pub(super) fn install_amiga(
    app: &winit::platform::android::activity::AndroidApp,
    data: &std::path::Path,
) -> Result<()> {
    install_assets(data, [(AMIGA_ZIP, AMIGA_ZIP)], |name| read_asset(app, name))?;
    crate::amiga::unpack_zip(&data.join(AMIGA_ZIP), data)?;
    let apk = crate::amiga::package_path(app, crate::amiga::FOREVER_PACKAGE)
        .ok_or_else(|| anyhow!("{} is not installed", crate::amiga::FOREVER_PACKAGE))?;
    crate::amiga::install_kickstarts(&apk, &release_io::amiga::amiga_system_dir())?;
    Ok(())
}

/// What `android-activity`'s NativeActivity glue calls on its own thread, in
/// place of `main`. Declared `extern "Rust"` there, so no `extern "C"` here.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    retro_core::android::init_logging();
    crate::web::set_app(app.clone());
    crate::settings::load();
    // A dimmed screen throttles the CPU, and the demo with it.
    {
        use winit::platform::android::activity::WindowManagerFlags;
        app.set_window_flags(
            WindowManagerFlags::KEEP_SCREEN_ON,
            WindowManagerFlags::empty(),
        );
    }

    let run = || -> Result<()> {
        // The app's private data directory is the only writable place: the
        // core's system dir, the download cache and every temp dir go there.
        let data = app
            .internal_data_path()
            .ok_or_else(|| anyhow!("no internal data path"))?;
        let tmp = data.join("tmp");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp)?;
        // SAFETY: nothing else in the process reads the environment this early.
        unsafe { std::env::set_var("TMPDIR", &tmp) };
        // `adb shell setprop debug.minimarc.perf 1` turns the perf log on.
        let perf = std::process::Command::new("getprop")
            .arg("debug.minimarc.perf")
            .output();
        if perf.is_ok_and(|out| out.stdout.starts_with(b"1")) {
            // SAFETY: as above.
            unsafe { std::env::set_var("MINIMARC_PERF", "1") };
        }
        release_io::set_cache_dir(data.join("cache"));
        retro_core::set_system_dir(data.clone());
        install_assets(&data, ASSETS, |name| read_asset(&app, name))?;
        install_assets(
            &data,
            [
                ("dos4gw.exe", "dos/dos4gw.exe"),
                // The empty floppy of hatari's hard drive boot.
                ("BOOT.ST", "hatari/BOOT.ST"),
            ],
            |name| read_asset(&app, name),
        )?;
        for rom in FUSE_ROMS {
            install_assets(&data, [(rom, &*format!("fuse/{rom}"))], |name| {
                read_asset(&app, name)
            })?;
        }
        if let Some(dir) = app.external_data_path()
            && let Err(e) = crate::roms::set_user_dir(dir)
        {
            tracing::warn!("No directory for ROMs: {e:#}");
        }
        if let Err(e) = install_amiga(&app, &data) {
            tracing::warn!("No Amiga: {e:#}");
        }
        if let Some(dir) = app.external_data_path() {
            let dir = dir.join("local");
            let _ = std::fs::create_dir_all(&dir);
            crate::ui::set_local_dir(dir);
        }
        #[cfg(feature = "quest")]
        {
            let dir = app.external_data_path().unwrap_or(data.clone()).join("posters");
            if let Err(e) = install_posters(&app, &dir) {
                tracing::warn!("No posters: {e:#}");
            }
            posters::set_dir(dir);
            let dir = app.external_data_path().unwrap_or(data.clone());
            crate::disks::set_dir(dir.join("disks"));
        }

        let dbs = crate::dbsync::DBS.map(|(_, name)| data.join(name)).to_vec();
        let mut minimarc = App::with_db_dir(dbs, Some(data.clone()));
        #[cfg(feature = "quest")]
        xr::run(&app, &mut minimarc)?;
        #[cfg(not(feature = "quest"))]
        {
            use winit::event_loop::EventLoop;
            use winit::platform::android::EventLoopBuilderExtAndroid;
            let event_loop = EventLoop::builder().with_android_app(app).build()?;
            event_loop.run_app(&mut minimarc)?;
        }
        Ok(())
    };
    // The panic hook has logged a panic already.
    if let Ok(Err(e)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        tracing::error!("{e:#}");
    }
    // Android keeps the process after the activity is gone and would call
    // this again in it, where the logger, winit and the core are all set up.
    std::process::exit(0);
}

/// Point everything writable into the app's container and copy what the core
/// reads from its system dir out of the bundle (`scripts/run-ios.sh` puts it
/// there). Returns the databases to open.
#[cfg(target_os = "ios")]
pub fn ios_setup() -> Result<Vec<std::path::PathBuf>> {
    let bundle = std::env::current_exe()?
        .parent()
        .ok_or_else(|| anyhow!("no bundle directory"))?
        .to_owned();
    let home = std::env::var_os("HOME").ok_or_else(|| anyhow!("no HOME"))?;
    let home = std::path::PathBuf::from(home);
    let data = home.join("Library/Application Support");
    release_io::set_cache_dir(home.join("Library/Caches/releases"));
    retro_core::set_system_dir(data.clone());
    // The database is read in place.
    install_assets(&data, ASSETS, |name| {
        std::fs::read(bundle.join(name)).with_context(|| format!("no {name} in the app bundle"))
    })?;
    play_audio();
    Ok(vec![bundle.join(DB_ASSET), bundle.join(DEMOZOO_DB)])
}

/// The default audio session is muted by the silent switch and stops in the
/// background.
#[cfg(target_os = "ios")]
pub(super) fn play_audio() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    #[link(name = "AVFoundation", kind = "framework")]
    unsafe extern "C" {
        static AVAudioSessionCategoryPlayback: *const AnyObject;
    }
    let no_error = std::ptr::null_mut::<*mut AnyObject>();
    // SAFETY: plain AVAudioSession calls with valid arguments.
    unsafe {
        let session: *mut AnyObject = msg_send![class!(AVAudioSession), sharedInstance];
        let category: bool =
            msg_send![session, setCategory: AVAudioSessionCategoryPlayback, error: no_error];
        let active: bool = msg_send![session, setActive: true, error: no_error];
        if !(category && active) {
            tracing::warn!("could not set up the audio session");
        }
    }
}

/// A locked screen stops the demo.
#[cfg(target_os = "ios")]
pub(super) fn keep_screen_on() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    // SAFETY: called from the event loop, which is the main thread.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
        let _: () = msg_send![app, setIdleTimerDisabled: true];
    }
}
