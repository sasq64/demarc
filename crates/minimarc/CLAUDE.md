# minimarc — the Android app

A stripped-down demarc for browsing and watching C64, Amiga and MS-DOS demos on a
phone: it reads `csdb.txt` and `demozoo-mini.txt`, shows demarc's picker over
the navigator tree, downloads the picked release and runs it in the VICE,
amiberry or dosbox-pure libretro core. No Bevy, themes, slangp shaders,
grid or cross-fade. The same crate runs on the desktop.

The repo-root `CLAUDE.md` applies here too (read `docs/LEARNINGS.md` first,
record mistakes there, small changes, short comments, test layout).
`docs/ANDROID.md` has the app's design at the top; everything in it below
"The rest of this file is the log" is history, and its paths are stale.

The crate also runs on iOS: `scripts/run-ios.sh` on a Mac, see `docs/iOS.md`.
On a Meta Quest 3 the APK runs as a 2D panel, and `scripts/run-android.sh --quest` builds a VR app, which also runs in a window; see `docs/QUEST.md`.

## Where things are

```
crates/minimarc/src/window.rs   `App`: the winit window over a `Player`; lib.rs has android_main
crates/mini-player/src/player.rs   Player: loading, stepping the core, the UI; the phone's `App` and the VR app's `VrApp` each have one
crates/mini-player/src/player/  gfx.rs (wgpu 30, CRT pass, egui pass), keys.rs, touch.rs
                                (`TouchInput`: gestures), timing.rs (A/V delay, perf), startup.rs
                                (`run_android`, iOS setup, asset unpacking)
crates/demarc-vr/src/           the VR app: app.rs (`VrApp`), pages.rs (its pages and settings rows), xr.rs and xr/ (the room, `xr/room/`, and what is
                                done in it, `xr/interact.rs`), terminal.rs, scene.rs, room.rs, and more
crates/demarc-vr/src/documents.rs, book.rs   the PDFs and comics of the Local folder in VR (bookcase, magazine holders, desk: `documents/library.rs`, `shelf.rs`, `xr/library.rs`): pages by hayro or `documents/comic.rs`, and the book they are drawn as
crates/demarc-vr/src/documents/art.rs, game_box.rs, prop.rs   the boxes of games in VR, and the 3D models in them (`xr/game_boxes.rs`)
crates/demarc-vr/src/pages/create.rs  the dialog that makes or changes a disk box or a magazine holder in VR (A on the desk or on one)
crates/demarc-vr/src/pages/dialog.rs, xr/dialog.rs  the dialogs in the VR room: one that asks something (`Dialog`), the frame of each, and the panel they are on
crates/demarc-vr/src/places.rs  the Local folder's directories, each a place in the VR room, and moving files between them; `Trash` is what was
                                thrown in the bin under the desk (`Room::throw_away`), which a click on it empties after asking
crates/demarc-vr/src/disks.rs   the floppies in VR: those in the Local folder, and making them
crates/demarc-vr/src/import.rs  floppies out of picked files, with labels from their names
crates/demarc-vr/src/cartridge.rs  the CSDb cartridge in the C64: the BBS of `crates/bbs` on the monitor
crates/mini-player/src/crt.wgsl    minimarc's own cut-down lottes, and a plain entry point
crates/mini-player/src/pager.rs    scroll position between the picker and the emulator
crates/mini-player/src/stars.rs    star field behind the picker, with stars.wgsl; `Camera::advance` steers it
crates/mini-player/src/settings.rs the settings page's toggles, in SharedPreferences (MiniActivity.getSetting)
crates/mini-player/src/web.rs      the release page: JNI call to MiniActivity.openWeb, its Open button
crates/mini-player/src/ui.rs       Ui: picker + HUD + Navigator; draw() returns what is asked for (`UiRequest`), and takes the app's own `Pages`;
                                ui/ has the settings page, the key bar and the entry's menu
crates/mini-player/src/load.rs     Loader threads: db parse (CATEGORIES filter), download + unpack (per platform in load/platform.rs),
                                overrides.toml; `Platform` picks prepare and core
crates/mini-player/src/roms.rs     user-supplied ROMs: the drop dirs, the Android file picker
crates/mini-player/src/tos.rs      TOS images: recognising, importing, choosing one
crates/mini-player/src/amiga.rs    Kickstarts out of Amiga Forever Essentials' APK, amiga.zip
crates/retro-core/src/audio.rs  AudioSink (cpal, resampler, drift control), shared with demarc
crates/navigator                the tree of lists, shared with demarc (src/navigator.rs wraps it)
crates/retro-ui                 the egui picker/HUD, shared with demarc
crates/release-io               fetch, cache, unpack, WorkFile, c64, amiga and dos `prepare`
crates/database                 db parsing, EmuFile; used with default-features = false
android/                        Gradle project: MiniActivity (NativeActivity + immersive mode)
scripts/run-android.sh          the whole build-install-launch loop
scripts/build-amiberry-android.sh  amiberry core for the APK (~4 min from clean)
scripts/build-trackers-android.sh  pt2clone and ft2clone cores for the APK
scripts/build-dosbox-android.sh  dosbox-pure core for the APK
scripts/build-hatari-android.sh  hatari core for the APK
```

`retro-ui`, `navigator`, `release-io` and `database` are shared with demarc: a
change there must keep demarc's behaviour, so run the whole test suite.

## Build, run, test

```sh
scripts/run-android.sh              # cargo ndk + gradle + adb install + launch (~1 min)
cargo nextest run --workspace       # ~3 s
cargo run --profile release-fast -p minimarc -- demodb/csdb.txt   # desktop; opens a window, and uses ./local if there is one
cargo run --profile release-fast -p demarc-vr     # the VR app in a window
```

Do not open the desktop window unasked (root rule: windows and audio). The
phone is the test target; it is a Unihertz Titan 2 (1076x1200, Android 16,
physical keyboard) that shows up in `adb devices` when attached.

The cross-compile gate, when touching dependencies of the shared crates:

```sh
cargo ndk -t arm64-v8a -P 26 check -p release-io -p navigator
cargo ndk -t arm64-v8a -P 26 check -p database --no-default-features
```

## Looking at the phone

```sh
adb exec-out screencap -p > <scratchpad>/shot.png      # then Read the PNG
adb logcat -d | grep -E " demarc *:" | grep -v spurious | tail -30
adb shell input tap X Y
adb shell input swipe X1 Y1 X2 Y2 150
adb shell input keyevent 4                             # Back
adb shell pidof se.minnberg.demarc.dev                 # the run-android.sh build
adb shell dumpsys activity activities | grep -m1 ResumedActivity
```

- `adb shell setprop debug.minimarc.perf 1` before launch logs `perf:` lines
  every 5 s (core frames and load, ui and render ms per frame, avg/max); `MINIMARC_PERF` on
  the desktop.
- Tracing and the core's own log both go to logcat tag `demarc`. A crash shows
  as `Fatal signal` / `DEBUG   :` lines, not under that tag.
- After `run-android.sh` returns, the splash is still up for a second or two
  and the db takes a few more to parse: a screenshot taken at once shows the
  launcher or an empty screen.
- A black screenshot usually means the phone went to sleep
  (`adb shell dumpsys power | grep mWakefulness`). It has a lock screen; ask
  the user to unlock rather than trying to get past it.
- The user is often using the phone at the same time. Keys and picks in the
  log that you did not send are theirs, and an `adb shell input` lands in
  whatever they are doing.

## How it behaves

- Starts in the picker with no core. A pick goes to a loader thread; the
  result replaces the core (`Player::start`). Stale results are dropped.
- Picker open: all input goes to egui. Closed: keys go to the core.
- The picker and the emulator are two pages side by side (`pager.rs`): a
  sideways drag scrolls between them and snaps on release
  (`touch::Gesture::Pan`). `Ui::draw` moves the picker's egui layer and
  `Gfx::frame_rect` the emulator; the stars fade by the scroll position. A picked demo is scrolled to at
  its first frame (`App::reveal`), a skip does not scroll.
  A failed load shows its error there too (`Ui::load_error`), until the next load. A finger belongs to
  the page it came down on (`TouchInput::ui_touches`). On the emulator the left mouse
  button is a finger (`App::mouse_event`).
- In VR there is no emulator page (`Ui::one_page`), see `docs/QUEST.md`.
- Folders are pages too: entering one, or going back, scrolls (`Ui::lists`
  over two `Picker`s, `Ui::show_changed`). Only the lists move
  (`Picker::list_dx`), not the title and search box. A drag right in the picker goes back, a drag left
  goes to the folder ahead or, with none, to the emulator (`Ui::pan_start`).
- Dragging left on the emulator slides in a strip with an arrow
  (`Ui::draw_next`); letting go with all of it in view (`Pager::armed`, the
  arrow lights up) plays the next release, else it snaps back.
- Dragging right at the root of the picker does the same with a power icon on
  the left (`Pager::quit_armed`, lit red), which quits the app.
- `Ui::touch_input` (the key bar's lock, off again at the next load) makes a swipe
  during a demo a cursor key, and moves the mouse on an Amiga, instead of scrolling.
  Without it a swipe up shows the soft keyboard and one down hides it. A long press
  (held past `SWIPE_TIME` without moving) or a tap opens or closes the key bar
  (`Ui::draw_keys`, `ui::ROWS`).
  Its buttons are hit-tested in `TouchInput::touch`, not by egui. Row one is
  F1/F3/F5/F7/Space/Return (held keys, `Button::key`), the input lock and C; on an Amiga
  (`ui::AMIGA_ROWS`) the first four are mouse left/right (held), Tab and Esc; row two (`Player::bar_button`) is disk flip (shows
  the disk number), stop (unloads the core, back to the picker), reset, pause,
  warp (while held, audio dropped), prev, next and back. `Button::closes_bar`
  says which buttons close the bar: C and all of row two.
  With the lock on nothing closes it, and a tap is a left click on an Amiga, Space
  on the C64, else Return (`Player::tap`). One touch gesture
  at a time (`touch::Gesture`).
- C opens the release's page in `WebActivity`, a WebView: the db header's
  `release_url` (with `{id}`) and `release_css`, an APK asset from
  `system/web/` injected on load (`web.rs` calls `MiniActivity.openWeb` over
  JNI; Android only). Back finishes it; the demo plays on underneath.
  On a CSDb event/group or Demozoo party/group page whose name a db has releases under, an Open
  button in the header (a JS bridge to `nativeHasPath`/`nativeOpenPath` in
  `web.rs`) finishes it and opens Parties/<name> or Authors/<name>. On a release's page whose id is
  in that host's db, a Run button finishes it and loads the release instead.
- The cog at the right of the picker's title opens the settings page (`Ui::draw_settings`):
  CRT Filter picks `Gfx::plain_pipeline`, Fast Load off sets `c64_fast_load = disabled`;
  Disk Sound sets VICE's, amiberry's and cap32's drive sound; Hide AI is stored
  only. Autoplay skips to the next release after 10 s of silence (once sound was heard)
  or when the core shuts down, which pt2clone/ft2clone do at song end (`*_song_end`). Each row is one tap target. It is a page of its own (`Ui::settings`, a `Pager`):
  it scrolls in over the picker, and Back or a drag right scrolls it out.
- Escape or Back toggles the picker;
  Left/Right keys go back and forward in the tree.
- The picker has a button column left of the info box: back closes the
  picker, play picks the highlighted row (an arrow when it is a directory,
  `Picker::dir_buttons`). The db is sorted by rating on load.
- Reset is VICE's `vice_reset = hard` (set in `c64::prepare`), so it does not
  autostart the release.
- The screen is kept on for as long as the app is up (`android_main`).
- In the background (or with the screen off; not in the VR app, which stops) the core keeps running without
  a surface, so the sound goes on; `MiniActivity` starts `PlaybackService`, a
  media foreground service, in `onPause` and stops it in `onResume`, or the
  process would be frozen.
- Headset/media buttons (`media.rs`): a tap of play-pause or the headset
  button toggles pause after `DOUBLE_TAP`, a second tap within it skips to the
  next release; play and pause both toggle (a Bluetooth headset sends
  those, see `docs/LEARNINGS.md`). In the foreground they are winit keys; in the background
  `MiniActivity`'s `MediaSession` passes the keycode in over JNI
  (`nativeMediaKey`), and `Player::step` drains them.
- The picker redraws on input and while egui asks for a repaint, not only on
  the core's frame tick.
- `UI_ZOOM` in `player.rs` is 2.0 on Android, 1.0 elsewhere. The UI scales
  with the window height up to `UI_MAX_HEIGHT` logical pixels, so it keeps its
  physical size on a tablet. `MiniActivity` pads the content view by the
  camera cutout, the rounded corners and (in portrait) the soft keyboard;
  `Gfx::safe_area` reads that back from `content_rect` as egui's safe-area
  insets. The picker's list
  height is `visible_rows` in `retro-ui/src/picker.rs`, which gives up rows
  when the zoom leaves no room (`CHROME_HEIGHT`).
- The C64 load path: fast-load cartridge `rr38ppal-auto.crt`, then F1 at core
  frame 50 and Return at 55 (`release_io::c64::FAST_LOAD_EVENTS`).
- On Android `csdb.txt` and `demozoo-mini.txt` are not in the APK: `dbsync.rs`
  downloads them at startup from the `demodb` release (`android-*.txt.gz`, cut
  down by `scripts/android_dbs.py` in `.github/workflows/demodb.yml`), only those
  whose sha256 in its `manifest.json` differs from the local `dbs.json`.
  Settings' Update databases does the same and reloads the dbs if one changed.
- Amiga: an entry whose platform starts with "Amiga" (demozoo-mini.txt) runs in amiberry, with
  `<data>/amiga` as its system dir. The buildbot has no Android amiberry:
  `scripts/build-amiberry-android.sh` cross-compiles `external/amiberry` in a
  copy under `target/`, and `run-android.sh` runs it when the .so is missing,
  so rerun it by hand after changing amiberry. The Kickstarts are decrypted at startup
  out of the installed Amiga Forever Essentials APK (`MiniActivity.packagePath`,
  a `<queries>` entry in the manifest); without it an Amiga pick is an error.
  `amiga.zip` (`ami13`, `amihdd`, `amiga/WHDBoot`, `amiga/floppy_sounds`) is unpacked over the data
  dir on every start. Pinch zoom is C64 only.
- MS-DOS: an entry whose platform is "MS-Dos" (same db) runs in dosbox-pure, with
  `<data>/dos` as its system dir (`dos4gw.exe` from the APK). Built by
  `scripts/build-dosbox-android.sh` from `libretro/dosbox-pure`; rerun it by hand
  after changing the core. 86Box releases do not run. A fixed
  `dosbox_pure_cycles` of `ADAPTIVE_CYCLES` or more becomes the cap of an
  adaptive speed (`load::cap_cycles`). The key bar is `ui::DOS_ROWS`, and typing uses a US layout (`dos::char_key`).
- Atari ST: an entry whose platform is "Atari ST" or "Atari Falcon" runs in hatari
  (`release_io::atari_st`), built by `scripts/build-hatari-android.sh` from the fork demarc
  uses (the buildbot's has other options). `tos.rs` picks a TOS for the machine out of
  `<data>/hatari/tos` and boots from `<data>/hatari/<machine>`, which gets it as `tos.img`.
  No TOS is shipped. The key bar and the mouse are the Amiga's, typing is as in DOS.
- ROMs the user brings (`roms.rs`): Kickstarts and TOS go in `kickstarts/` and `tos/` of the
  app's external files dir, by hand or with the Import button of the message a pick without
  them shows (`MissingRoms`, `MiniActivity.pickFiles`), and are told by their contents.
- The root's last line, Import (Android only), opens the same file picker and copies what is
  picked to the Local folder (`local/` of the external files dir); in VR disk images become floppies (`import.rs`).
- A long press on an entry opens a menu (`Ui::open_menu`, `retro_ui::popup_menu`):
  Open... (`Navigator::open`: pick a download, a file in it, a program on a D64),
  Add Favorite, Delete in Favorites or Local, and in VR Create (downloads it and puts its floppies in the room, `disks.rs` and `made.rs`, which start it when put in a drive).
- ZX Spectrum: an entry whose platform is "ZX Spectrum" runs in the buildbot's fuse
  (`release_io::spectrum`: a tape or a TR-DOS disk). Fuse switches from the 128K to a
  Scorpion for a disk, whose ROMs (`FUSE_ROMS`) go from the APK to `<data>/fuse`. The
  key bar is `ui::SPECTRUM_ROWS`; Ctrl (right shift) is symbol shift, and only letters
  and digits are typed as such (`spectrum::char_key`).
- Atari 8-bit: an entry whose platform is "Atari XL" runs in the buildbot's atari800
  (`release_io::atari_xl`) on its built-in AltirraOS; no ROM is shipped. The key bar
  (`ui::ATARI_XL_ROWS`) has Option, Select and Start (F2-F4). The core only sees the right
  shift and Ctrl, so `Player::press` sends those; typing is as in DOS.
- Amstrad CPC and TIC-80: entries with those platforms run in the buildbot's cap32
  (`release_io::amstrad`, `.dsk` only) and tic80 (`release_io::tic80`, a `.tic`). Both
  use the DOS key bar and typing.
- Music and Graphics that are not C64 (`Platform::of`) are modules and
  pictures: a module plays in pt2clone or ft2clone by its type
  (`tracker_core`), a picture (IFF via the `ilbm` crate, else `image`) is
  shown without a core (`Player::picture`), where any pinch toggles fit and
  cover. `android_dbs.py` keeps all Tracked
  Music that is for the Amiga, MS-Dos or no platform, other music only when
  its download is such a module, and Amiga graphics or bare IFF files.
- From Demozoo, `android_dbs.py` keeps every C64 release with a download and
  either a party or the Music category; csdb.txt is the rest of the C64. A C64
  release with nothing else to run plays its SID through `psid64`.
- The `[csdb.<id>]` and `[zoo.<id>]` entries of `overrides.toml` (an APK asset on Android, the
  system dir elsewhere) are applied in `load.rs`: download, meta, patches,
  boot file and key events. Other sections are skipped unparsed.
- A started release shows title, author and "<platform> <category>" for five seconds
  (`Ui::info`): top left of the window in portrait, bottom right of the
  picture in landscape (`Hud::info_place`).
- The core runs on a thread of its own (`RetroCoreThreaded`), up to `QUEUE` frames ahead;
  `Player::pull` takes one a tick. Anything counted in core frames goes by `frames_stepped`.
- Sound goes from there to `retro_core::audio::AudioSink`; `Player::step` steers the
  resample ratio by the ring fill (`AUDIO_BUF`). The core's thread runs an extra frame when
  the ring is nearly dry.

## Android facts that cost time

- Gradle gunzips `.gz` assets and drops the suffix; assets are shipped plain
  and `unzip -l` on the APK is the check.
- Back only reaches the app because the manifest sets
  `enableOnBackInvokedCallback="false"`; winit then reports it as the logical
  key `NamedKey::BrowserBack` with an `Unidentified` physical key.
- The core is loaded in place by soname from the APK's lib dir; nothing
  executable may be loaded from the data dir. Cores cannot be downloaded.
- Everything writable is under the app data dir: `TMPDIR`, the release cache
  (`release_io::set_cache_dir`) and the system dir.
- `egui-wgpu` 0.36 needs wgpu 30; the rest of the workspace is on 29 for Bevy.
  Only `mini-player`, `minimarc` and `demarc-vr` name 30.
- `unarc-rs` (RAR, LHA) needs `release-io`'s `build.rs` Android link fixes;
  see `docs/ANDROID.md`.
- NativeActivity's `onDestroy` blocks until `android_main` returns, and winit
  0.30 drops Destroy, so `MiniActivity.onDestroy` kills the process first;
  without it a relaunch hangs on the splash screen.
- Swiping the app out of recents need not call the activity's `onDestroy`;
  `PlaybackService.onTaskRemoved` kills the process instead (it is only called
  without `stopWithTask`).
- The system's peak refresh setting (`settings get system peak_refresh_rate`,
  "Smooth display") caps `preferredDisplayModeId`; a touch boosts to 120 Hz
  anyway. `dumpsys SurfaceFlinger --latency <layer>` gives real present times.
- `cargo ndk -o` copies every cdylib it builds into `jniLibs`; the script
  removes the `sevenz_rust2` one.

## State

Seen working on the phone: db load from the asset, the picker, picking a demo
(download, unpack, VICE up to the cartridge screen), Back toggling the picker,
swipe navigation, 2x text.

Not yet confirmed on the phone:

- that the picker fits the screen at 2x (title not clipped, info panel
  visible) — the phone locked before the check;
- a second demo after the first (core reload in place); if stale globals show
  up, keep the library loaded and use `retro_unload_game`/`retro_load_game`;
- sound, touch scrolling of the list, a demo running past the loader.

Known rough edges: the soft keyboard is only asked for after a tap on the
search box (`Ui::soft_keyboard`), until a tap elsewhere, or a swipe up on the emulator; no on-screen C64 keyboard; no playlists.

The shared audio sink, the overrides and the info text have only been run by
the tests and the cross-compile check, not on the phone.

Nothing from this work is committed yet. Commit only when asked.
