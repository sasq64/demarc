# Learnings

Read **General** and the sections of the area you work in. Print one with
`sed -n '/^## Web demos/,/^## /p' docs/LEARNINGS.md`; list them with `grep '^## '`.

Adding an entry: put it in its section, first look for one to extend, and keep it to what
helps next time (the sign, the cause, what to do), in one to three lines. Leave out what the code now
prevents, and what an `overrides.toml` entry already says about one demo. A
Windows demo's findings go in the `wine-demo-debug` skill.

## General

**How to look**

- Measure before patching. The long detours all came from fixing a first guess: several settings tried in
  turn, a profile taken outside the slow part, a trace of the wrong process. Find the one log line,
  counter or A/B run that tells the candidates apart.
- Get a baseline made the same way, and check that a change took effect (the option in the core's log, the edited line with
  `grep`, the `Found override` line) before believing a result either way.
- For a fault that comes and goes, one good run is no fix. For a regression, run the old version too.
- Read the whole error, and the log from before the restart. `| tail` and `| head` have hidden the line that mattered.
- Ask when a report is vague: which app ("desktop" can be demarc or minimarc), when in the demo a glitch is
  heard, how large a lag is, what a recording was played with (mpv's own volume boost sounded like distortion).
- "Cmd+<key>" in a request is the app's hot key, RightAlt/RightCtrl held (`handle_hotkey`), not Super.
- Grep for a helper before writing one.
- A check script that greps a log for errors passes when the log is not there (its path had an unset variable). Go by the
  exit code of what it checks, and see it fail once.

**Shell**

- `pkill -f` and `pgrep -f` match the calling shell's own command line, over ssh too: the call kills itself (exit 144)
  or waits forever. Use `ps -eo pid,comm` or `pgrep -x` (names are cut at 15 characters), and kill by PID.
- The shell is zsh: `$var` is not split into words (`${=var}`), arrays start at 1, an unmatched glob aborts the
  command (quote `--include='*.rs'`), and `find $U/` with `U` empty searches `/`.
- `cat > /dev/null` in a tool call waits on stdin until the timeout.
- Do not search from `/` for a file: it runs into the timeout. The databases are in `demodb/`, downloads in `~/.cache/demarc`.
- `ptrace_scope` is 1 and `perf_event_paranoid` 2 here: gdb cannot attach to a running demarc, and perf may be refused.
  `/proc/<pid>/task/*/{stat,status,wchan,syscall,io}` and `top -H` found every stuck thread so far.
- Nerd Font glyphs are lost when source goes through a heredoc. Copy them from the file, in Python.

**Git and formatting**

- Never run `cargo fmt`, with or without `-p` or a file: the tree is not fmt-clean and dozens of files change.
  `rustfmt --edition 2024 <file>` also formats every module that file declares. Format your own lines by hand.
- List merge conflicts with `git diff --name-only --diff-filter=U`, not from the output of `git merge`.

- "Highlighted" about things in VR means the glow of what is pointed at until told otherwise. I took it for too much
  light on the magazine holders and dimmed the bookcase, which did not help. Ask when it happens (always, or when
  pointed at) and reproduce it before changing anything.
- The scratch directory in `/tmp` has a quota that a copy of `local/BookCase` fills. A backup made there was empty, and copying it back emptied an untracked
  source file: check a backup with `cmp` before the edit, and copy large folders into `target/` with `cp -r --reflink=auto`.

## Building and testing

- Test the whole workspace. With `-p demarc` or `--bin demarc`, crates whose tests fail or do not compile go unseen.
- `DEMARC_ROOT` comes from the `.cargo/config.toml` of the *current directory*: run cargo from inside the tree, not with
  `--manifest-path`. Put a worktree's target dir on `/home`; `/tmp` is a tmpfs with a quota.
- A slow build with no changes: `cargo build -v` says why a crate is `Dirty`. A build script that watches a missing file reruns
  every time. Flipping `--features mcp` in one target dir costs over a minute.
- A new directory directly under `system/` is packed only when the build script reruns: `touch crates/newsys/build.rs`,
  and check `system.zip` under `target/<profile>/build/newsys-*/out/` with `unzip -l`.
- `XDG_CACHE_HOME` set for cargo itself makes it build nearly everything again, and a build during a test run deletes the
  binaries under it (`failed to exec`). For another cache, build first and set it on the test binary only.
- `ButtonInput::clear()` keeps keys held: `release()` first, or a second `press()` is not `just_pressed`.
- A test that drops a wgpu device just before the process ends crashes at random after passing; leak the device.
- Bulk copies, not per-pixel loops, in tests over frames: a debug build took 15 minutes and looked hung.
- `panic = "abort"` breaks Luau, whose errors are C++ exceptions through Rust frames.
- Trimming Bevy features: without `bevy_post_process` the frame is black with no error. Take a headless screenshot after
  each feature change.
- An early exit goes through `libc::_exit`: librashader still builds chains on other threads, and atexit handlers crash them.
- A check of a decoder or unpacker needs every matching file in `~/.cache/demarc/downloads`, not three samples: a third of
  the Crinkler exes used a prologue the samples lacked. Sweep the old version as well.
- In TOML every key after a `[table]` header belongs to that table.

## Running demarc headless

- Typical run: `demarc <files> --headless --no-silence --remote-control x.lua </dev/null`, under `timeout`. Without
  `--no-silence`, `println!` output (`--speed-test`, Lua `print`) is swallowed. An open stdin can be read as a piped db.
- Luau has no `os.getenv`, and key names are Bevy's (`Key.ArrowDown`, `Key.Enter`); an unknown one is nil. A script that
  errors says nothing and leaves demarc idling until the timeout. Write one script per run.
- `screenshot()` is saved later: `wait_frames(60)` before `quit()`. A black one proves nothing alone; shoot several seconds apart,
  and check `audio_level()`.
- "Working" needs `video_level()`'s hash to keep changing, *and* a look at the pictures. Dead demos have passed on a loading screen,
  one flat colour, or a last frame left behind.
- One session at a time: two spoil each other's results and can read each other's half-written downloads. A `timeout`
  leaves gamescope, bwrap and wine running (`gamescopereaper` in `ps`).
- No audio device is opened, so the ring fill is a constant 6000, `is_low` is never true and nothing about A/V sync can be judged.
- Headless counts as 16:9; the laptop's panel is 3:2. Use `-x widescreen=false` to get a windowed failure there.
- `wait_frames` counts render frames, override `events` count core frames, which run ~150 ahead.
- Logs: a core's own at `RUST_LOG=retro=debug` (look here first when a core refuses a file), a backend's at
  `newsys=warn`, a core's stderr after `log_to_file(path)` in the script. `Audio drop` is logged on every exit.
- Never drive a window with `wtype`: the keys go to whatever has focus.
- The picker: a positional `.txt` is a file, not a db, so use `--db demodb/demozoo.txt.gz`. `--select` starts at the root,
  with the db as a row of its own. It remembers its cursor, so look before a blind `Enter`.
- `test_demos.lua` prints its reasons to stdout, not to its log. `get_navigator` gives an empty list for a wrong path. Its window is
  too short for intros that compute for 60-90 s.
- `scripts/libretro-smoke.py` passes only a path: a core with `need_fullpath=False` (fuse) boots to its menu.

## Databases, overrides, downloads

- An override is found by the db's *file name* and the id: a one-line test db must be called `demozoo.txt` or `csdb.txt`. A line
  taken with `grep -n` has a number in front and no id. A file argument gets no override at all.
- An unknown key, or a second `[zoo.N]` for the same id, disables the whole `overrides.toml`: grep the log for `** Error`.
- `load_demo("demozoo.1234")`: a bare number takes the first db with that id.
- A db line's `download` must be an http(s) URL. Serve local files with `python3 -m http.server`; that also gives a release
  real meta, which `-x` cannot: it sets core options and splits on commas.
- Overrides are read from `~/.cache/demarc/system`, unpacked again when a build changes `system.zip`: edit `system/` and rebuild. (An edit
  in the cache works until then.) Cores get another directory: `$DEMARC_SYSTEM_DIR`, else `./system` when
  it exists, so from the repo root they read and write the repo's `system/`. Remove what a run left there.
- The global settings' meta wins over an override's or a db line's. `c64_fast_load:false` in a line does nothing
  (`--c64-fast-load=false` does), nor does `widescreen` in an override.
- Downloads are cached by normalized URL (`cache_key`), a failed one's HTML page too: delete the entry, or change the file name, when testing a
  changed file. Find an entry by archive name, as its mtime is old.
- `is_cached` takes the entry's lock and the UI thread calls it: never hold that lock during a download.
- The release's name is in the `archive_name` meta, not the temp directory's name. Run the real archive after changing the picking of files.
- Code that copies "the release" should use `RELEASE_DIR` when the path is a single file.
- The first system in `NewSys`'s list that claims an extension wins. Grep `extensions()` before adding one (`.asc` is also a music format).
- `platform` is in `EmuFile::platforms`, not in the meta. A platform list can name yours anywhere, not just first.
- Not every entry has a `date:`; `year()` is 0 then. CSDb's is only a year, so break ties by id. Awards stop at 2012.
- Two dbs cut from demozoo.txt are both named "Demozoo", and the name is the key for the navigator, overrides and favorites.
- Demozoo's API is undocumented: `released_since` works, `ordering` is ignored, pages are 100, lists have no
  downloads, and it allows about 2 requests a second (429 after a burst of 20). Pouet's: `api.pouet.net/v1/prod/?id=`.
- scene.org: a `get:<mirror>/` link redirects elsewhere when its index is wrong, so `LINK_BASES` names hosts directly; time them with
  curl to rank them again. files.dhs.nu refuses curl; `FujiologyFile` links have the same.

## Cores and emulated machines

- demarc uses the *first* value a core lists for an option, not its `default`, and an option the core never declared is
  dropped silently. Check the core's option table, and print the value inside the core before reasoning from it.
- Check which core ran. The buildbot's or the cached one can lack our fixes: set `DEMARC_CORE_DIR` from the first run, and compare
  the checkout with `origin/demarc` before building or "fixing" it (hatari, gamescope).
- **DOSBox Pure.** Sound Blaster not found: lower `dosbox_pure_cycles` before trying cards. Settings changed in the UI apply at the next
  load. Clicks need `dosbox_pure_mouse_input = "direct"`, as the logged click is the host's cursor. The dynamic core has FPU decoders of its own
  (`dyn_fpu*.h`) beside `fpu.cpp`.
- **DOSBox Pure, debugging.** Log the DSP commands for sound that stops, the `int 10h` 4Fxx calls for a black VESA mode, `read_p60` for
  dead keys, or a CS:IP trace from `retro_run`. A boot sector under `qemu-system-i386 -s -S` gives a reference.
- **86Box.** Device names are the source's `internal_name` (`sb2.0`; `sb2` silently installs nothing).
- **Amiberry, machine.** More than 512K chip RAM on an OCS model needs `amiberry_chipset=ecs`, or DMA wraps onto the vectors
  (`Exception 3 ... CPU halted`).
- **Amiberry, JIT.** `JIT: SIGSEGV` lines do not mean the JIT is on; `JIT: cache=0` means off. Map the PC to the .so and `addr2line` it.
  A demo that freezes while its music plays on may need `amiberry_jit = "disabled"`.
- **Amiberry, building.** The libretro Makefile has no header dependencies: delete the `.o` files or `make clean` after a header edit. Check an upstream
  merge with `scripts/build-amiberry-android.sh` too.
- **Amiga demos.** One that dies while loading: compare the asset names in the exe with the archive first (an lha
  lacked seven that the party zip had). One that crashes differently on each model: grep for `UNKNOWN PACKET`. Read an alert's
  code from screenshots every 50 frames. `-x amiga_model=<model>` sets the model.
- **Amiga boot.** An `.adf` runs its own startup-sequence, so what it needs goes in `assign_commands` with `unadf = true`. `ami13`'s
  `MakeDir` takes one directory a call. Test hard drive access with `nocpuchallenge.lha`; many lhas boot an `.adf` they hold.
- **Kickstarts.** Amiga Forever's `amiga-os-130.rom` is the A3000's 1.3 (`e0f37258`), not the A500's (`c4f0f55f`).
- **Atari ST.** TOS 2.06 is no safe default: old demos (The Cuddly Demos) need 1.0x. A US TOS image (`os_conf` at 0x1c is 0) boots
  at 60 Hz, and a demo that does not set 50 itself runs too fast: `set_pal`.
- **C64.** The PAL Retro Replay stalls on an NTSC machine. To find VICE's key for a C64 key, press them all over ctypes and read $CB and $028D, without
  RETROK_END, which resets.
- **PlayStation.** pcsx_rearmed looks for a cue's `FILE` in the working directory first: a rewritten track needs a new name.
- **Lynx.** Holani without `lynxboot.img` is black and silent at full speed.
- **MicroW8.** An invalid cart calls `exit(1)` inside the core. `tunnel.uw8` in its repo is corrupt; test with `skipahead.uw8`.
- **musix.** `Could not find a plugin` also means that every plugin failed to load it. Play a whole pair (`smpl.*` and so on) and check `audio_level()` before
  adding a row to `SECONDARY_FILES`; UADE's table lists formats musix will not open.
- `external/psid64` (C++) builds only with `-Werror` taken out of the generated Makefiles.
- VICE's disk control takes a `.prg` or `.crt` for a cartridge: it resets, and the next eject takes out every cartridge. A `.zip` with a program crashes it.
  Give a running C64 disk images only (`load/boot.rs`, `c64_disk`).
- Amiberry adds a bootable `WHDSaves` drive to an `.hdf` it is given, which boots to a shell. A `.uae` config as content has only its own drives, but resets
  what the core options set: start it with `quickstart=A1200,0`.
- VICE and Amiberry lose a disk that is inserted before their first frames. Start them with it.
- Test with the core that is downloaded, not only with one built here: `DEMARC_CORE_DIR` hid that the released Amiberry booted to a shell.
- An unformatted `.hdf` without an RDB gives a "Not a DOS disk" requester, not the insert-disk screen. Kickstart only waits for a floppy when no partition is bootable.
- Workbench 3.0's installer (`GuessBootDev`) wants a hard drive partition that was bootable at the start, with a priority over -128, and else treats the
  Install floppy as the hard drive. Over -128 Kickstart does not wait for a floppy, so the drive's flag has to differ between the two starts.

## Wine and gamescope

Symptoms, tools and past cases are in `.claude/skills/wine-demo-debug/SKILL.md`; read that first.

- `libretro/gamescope` can be behind the fork the released core is built from. The sign of a stale core: a session's music plays on the user's
  speakers. Grep the `.so` for `capturing the session's audio`.
- An old build dir can point at a deleted `vulkan-headers` (`-I` in `meson-info/intro-buildoptions.json`): put a clone at the
  loader's tag there.
- Importing gamescope's ring as a dmabuf: its modifier is `DRM_FORMAT_MOD_INVALID`, not `LINEAR`. On NVIDIA only the
  `HOST_CACHED` memory type works, and a failed import may close the fd, so pick the type up front.
- `queue.submit` from another thread blocks while the render thread waits on the swapchain: wgpu holds the device's fence. Do not submit
  from a core's worker.
- VfW codecs in the prefix: `regsvr32 /u ffdshow.ax` also breaks `ff_vfw.dll`; delete its DirectShow filter entries instead.
- Counting frames in plain wine: a registry `RelayInclude` of `gdi32.SwapBuffers` (functions by name) with `+timestamp,+relay`.
  Delete the key afterwards.
- The Windows VM (`scripts/winvm.sh`) has only WARP: 1-3 render fps, so `wait_frames` takes minutes. Programs over ssh get no desktop; use `winvm.sh gui`.
- Steam Deck: dead buttons are wine's `wineusb.sys` taking the controller's USB interface (it has an override; Steam's
  `logs/controller.txt` shows it). The launcher starts in the picker, where pad hot keys must pass `ui_state.modal`.
  `console_log.txt` logs each `ExecuteSteamURL`.

## Web demos

- Read the console first, over CDP: `chromium --headless=new --remote-debugging-port`, on `python3 -m http.server`, with
  `--ozone-platform=headless --use-angle=gl-egl` for the real driver. The port cannot be reached inside a session.
- Use a new `--user-data-dir` when testing a patched file, or the HTTP cache serves the old one.
- Old pages break on removed APIs (`noteOn`), renamed WebGL methods, and `../` or root-relative URLs that leave demarc's `/<n>/`
  prefix. Garbage text at the top is a PNG-packed page whose script failed.
- "Click" at the top left is usually an 18 px high link, which may come only after a 20-40 s precalc: aim at y < 0.025 and
  repeat the click.
- Check the `launched` line: the wrong page or exe may have been picked.

## Performance, audio and sync

- perf on demarc: `--call-graph fp` (frame pointers are on), as dwarf stacks come out two frames deep. `flamegraph -c` takes the arguments
  *without* `perf`; view the SVG in a browser. perf shows no kernel time here: compare with `/proc/<pid>/task/*/stat`.
- Profiling the x86 interpreter by instruction counts misses `rep stos`; sum `_rdtsc()` per `eip`.
- Measure a cost inside the app: RIFE takes 3 ms alone and 10.5 ms beside wgpu. `upload_frames` is only ~75 µs a frame
  (`--features hotpath`), and `VideoFrame.pixels` must stay CPU-readable, so mapped wgpu buffers do not fit.
- The audio ring runs near `audio_buf_min` (20-55 ms), so a stall timeout longer than that comes too late, and catching up on every
  missed frame afterwards overflows it.
- Judder with `--frame-convert`: look for `dropped`/`repeated` at `RUST_LOG=demarc::emulator=debug` before touching
  `frameconv`, and record `--frame-log` and read `av_offset`. C64 PAL is 50.1245 Hz, not 50. `display_fps` climbs through wrong rates at startup.
- Emulation stops with no log line: check cpal's thread. Its error callback in a loop took 100% CPU and kept the ring full.
- A backend with several decoder threads must block on all its streams in `run()`; `try_recv` makes them drift apart.
- `Backend::set_cpu_frames` is called every tick: act only when the value changes.
- ffmpeg: judge decode cost with `-readrate 1` on a high-bitrate clip, not flat out on `testsrc2`. Keep the RGBA conversion in
  software (`scale_vaapi` ignores colour tags). `color=black` does not decode to exactly 0. `:` in a filter argument is `\\:`.
- "Too slow" can be pitch: compare `record_audio` with an `openmpt123` render of the module, on the desktop first.
- `frameconv` motion search: static pixels outvote a thin moving edge, and a regular bitmap font ties a vector with its multiples. Test with
  text as well as rectangles, leave out the frame's sides, and use perfect vectors to tell estimation from interpolation errors. A
  numpy model shows it before any shader is written.
- Cross fade: a load that should fade must arrive as a `LoadFile` message. Reproduce with `DEMARC_FRAME_STATS` before changing a measure.

## egui, shaders, themes

- A new `Area`, or one that skipped a frame, is invisible or fades in for a frame, which shows as a blink. Request a discard, and
  draw it every frame.
- Paint from inside an `Area`: a bare `layer_painter` layer showed in tests but not on the phone. An `Area` stays inside
  `content_rect`, so above the safe area it is clipped.
- `with_layout(right_to_left)` takes all the height that is left; use `horizontal` with a computed width. A `ScrollArea` in a panel wants
  `auto_shrink([false, true])`.
- A `ScrollArea` in an `Area` only gets the height that had before, so it starts low and stays so: give it `min_scrolled_height`. Its
  drag by touch is off until egui has seen a touch, so the first does nothing: `DragScroll::Always`.
- Tests use the `Harness` (`crates/retro-ui/src/tests/lib_tests.rs`): move the pointer a frame before the press, send modifiers as
  `Event::ModifiersChanged`, and idle between clicks, as frames are 0.1 s apart and two clicks make a double.
  Use it to settle whether the picker or bevy_egui is at fault.
- `TexturesDelta` panics when dropped unapplied, also when the surface is gone. The font atlas is sent only once per `Context`.
- bevy_egui gives a paint callback's `update` a screen size of 0; only `render` has the real one.
- Debug a theme shader by drawing its uniforms as colours. To see that a setting (a font) is applied, diff a crop against a run
  without it.
- demarc logs only the top of a naga error. `librashader-cli transpile -s <pass.slang> -o vertex -f wgsl` prints the chain.
- CRT banding: measure in linear light, with a white picture and the mask and clip in it. Tuned on grey, it made white worse.

## minimarc on Android

- `lto` in `[profile.android]` does nothing: cargo passes no `-C lto` to a crate that is both `rlib` and `cdylib`. The slow
  last step is minimarc's own code in one codegen unit. Check flags with `cargo rustc -v`, not from the profile.
- `run-android.sh` uninstalls an installed build with a higher version code, and the app's data with it.
- Something "does nothing": look in logcat for `Can't read .../overrides.toml`. A release that is missing: grep the db the phone has, and
  `scripts/android_dbs.py`, before the filters.
- New files under `system/amiga/` must be added to `amiga.zip` in `run-android.sh`.
- Closes without a trace: a configuration change missing from the manifest (`Config changes=70` is hex `CONFIG_*` flags) recreates the
  activity, and `onDestroy` kills the process. Check `dumpsys activity exit-info`.
- The process can outlive the activity, so `android_main` may run twice in one. Keep the wgpu device and egui renderer
  across suspend; only the surface goes.
- `set_window_flags` works only in `android_main`, before the event loop.
- Keyboards: a Bluetooth headset sends `MEDIA_PLAY` or `MEDIA_PAUSE` by the session's state, never play-pause, and does the double tap itself.
  The Titan's built-in keyboard is device 0, which android-activity gives no key map; `adb shell input` does not show that.
  Letters acting as arrows come from the Plektra keyboard app (device id -1), which also swallows releases.
- Focus requests to the search box every frame make the soft keyboard flicker, and the backlog lasts for minutes after a fix.
- egui sees events only while the picker is open, so its `modifiers` can be stale after a pick.
- Bionic: iconv needs API 28 and knows no CP850. A C++ `thread_local` below API 29 is slow emulated TLS; keep it out of a core's hot path.
- Scudo shrinks in place: `shrink_to_fit` on a block under a page frees nothing. A memory figure after `screenshot` has ~70 MB of its own.
- Shaders on Mali: arrays filled in loops and a branch on a mode uniform ran 3x slower. Unroll, and use one pipeline per mode.

**Speed and sync on the phone**

- Read the `perf:` lines first: a core below its rate is one problem, a core at full rate with a slow demo another (the 68k is
  short of time). `amiberry_cpu_thread` trades them: on, Beam Riders went from 2.6 to 25 fps; off, Neocolora stopped
  falling 2-3% behind. `top` shows nothing, as both threads spin.
- `audio min` near zero with clean core output is the ring's target, not the core. A core that paces itself fights `rate_adjust`; check
  `amiberry_internal_vsync`.
- Lag: check for a Bluetooth headset, whose track latency is 410-450 ms in `dumpsys media.audio_flinger` (270 on the speaker). cpal's
  timestamp and `getOutputLatency` are useless on AAudio; `aaudio.rs` uses `AAudioStream_getTimestamp`. Then log `queued`, `held` and the ring
  together. A pause moves the sound ~100 ms for 15-20 s.
- Profile with `simpleperf record --app <package>` as the shell user, after `setprop security.perf_harden 0` and `setprop
  debug.perf_event_max_sample_rate 100000`. Our .so files have no build id: reinstall, then symbolize an unstripped build.
- `gpu_busy` is at the current clock, so compare at equal clocks or use timestamp queries. Count frames with `screenrecord` and
  `mpdecimate`; `screencap` is too slow.

## minimarc on iOS

- `inner_size()` is the safe area and `outer_size()` the screen; size the surface by the outer one, and set no window size.
- Soft keyboard text has `PhysicalKey::Unidentified` and the character in `logical_key`.
- `ddiServicesAvailable: false` can just be a locked phone: `devicectl device info apps` has the full error.
- Signing over ssh fails (`errSecInternalComponent`) until the user unlocks the login keychain.

## Quest and the VR room

- The ignored `desktop::` tests need the GPU. All at once they run out of its 12 GB (`wgpu error: Out of Memory`):
  `cargo nextest run -p demarc-vr --cargo-profile release-fast --run-ignored only -j 4 -E 'test(desktop::)'`.
- The document tests (`opens_in_the_hand`) with real PDFs (`MINIMARC_LOCAL`) take minutes and miss their waits in a debug build, as `hayro` is slow
  there: use `--cargo-profile release-fast`, about a minute each.
- `image::imageops::resize` takes 120 ms for one page even in release: use `fast_image_resize` for large pictures (15 ms).
- The debug build of the three app crates' tests links for up to 5 minutes, nearly all of it debug info. With
  `--config 'profile.dev.debug=0'` on `cargo nextest run` the assertions stay and that goes.
- Black captures: the compositor's fade-in just after launch (check `LCnt` and `FPS` in `logcat -s VrApi`, shoot later), or
  `secure layer detected`, a system panel. A `screencap` can hold parts of two frames, so judge tearing by `Tear` in VrApi's log.
- A gamepad over adb: `input gamepad keyevent BUTTON_A` and `input joystick motionevent MOVE 1 0` reach the VR app; `sendevent` is refused.
- The whole view blinks black: compare the times with `dsi_display_set_mode` (a change of refresh rate) and `empty frames` in
  `adb logcat`, recorded to a file while playing. Get those times first: I blamed the system's camera calibration, every 21 s, for blinks
  that came with a machine's start and stop.
- An `am start` during a Guardian dialog is lost. Start again once it is answered.
- An app that exits at `XR session: READY`: look for an `ERROR` line first. A layer whose swapchain never had an image released
  ends it.
- `debug.minimarc.*` properties stay until the headset restarts: clear all of them before each measurement and afterwards. A script that restores
  settings at its end does not when adb drops (`prox_close` drains the battery): `timeout` each `adb` call, and keep runs short.
- `adb install` always sends the whole APK. `--fastdeploy` sends only changed entries but is broken in platform-tools 36.0.2 ("only
  compatible with devices of API version 24"), deprecated in 37 and off in Arch's `android-tools`. With the packs in a split APK,
  `install-multiple -r -p <package> base.apk` sends the base alone (5.7 s against 12).
- `adb push` into a directory it has just made in `/sdcard/Android/data` can say "1 file pushed" and leave nothing: `md5sum`
  there afterwards. `run-as` cannot read those files, though the app can.
- Gradle strips bytes appended to a `.so`, so to fake a changed library change a byte inside it.
- Placed things keep their saved size and place: read `files/monitor.json` with `run-as` before tuning sizes.
- Timing: pick a demo that moves, as the light is only computed when the picture changes.
- To compare GPU times, hold the clock: `setprop debug.oculus.gpuLevel 4` and `cpuLevel 4` give 545 MHz (clear them afterwards).
  `ovrgpuprofiler -r"<ids>"` has counters for stalls, bandwidth and shading without a relaunch. A switch polled while running
  beats a relaunch per setting.
- Drops only on battery: the GPU has 545 MHz there and up to 640 plugged in, so scale `GPU%` by the clock. `gpuLevel` and `cpuLevel` do not
  hold the clocks down for a demo at 120 Hz with the charger in (it went to 640).
- `App` in VrApi's log wanders by 0.5 ms from run to run at times: take turns between versions. `ovrgpuprofiler`'s instructions a pixel
  repeat to 0.1%, and show whether a change is in the build at all.
- A desktop GPU does not tell shaders apart: a 4070 takes as long for one of half the instructions (triangles and multisampling). Mesa's
  freedreno driver runs on a PC without the GPU (`-Dtools=drm-shim`, `FD_GPU_ID=740`, 660 for the Quest 2) and prints what it compiles
  (`IR3_SHADER_DEBUG=fs`).
- `adb logcat -d` holds only the last few minutes of VrApi: log to a file while playing. In its lines `GPU%` over 0.9 with stale frames is the
  GPU, and `max` the most in a row. On battery the clock stayed at 545 MHz; Meta gives 640 with a charger, so note which when measuring.
- A new fragment shader with textures has to be in the list of names in `Pipelines::new`, or its layout has no group 1. `cargo check` passes
  without it; the ignored GPU tests do not.
- Adreno has 16 bit floats in shaders but not in uniforms, so wgpu hides `SHADER_F16`: `device.rs` turns it on.
- Black specks that flicker are NaN: a divisor that goes to 0 (`2 + 2 dot(a, b)` with a and b opposite) is infinite in 16 bits. Bound it with `max`.
  Desktop tests may not show it; the same sums in numpy's `float16` do.
- The headsets the app is for are in two manifests, `main` and `quest`, which must agree or gradle fails. Remove the old APK before
  a build, and do not `grep` its output: an old one got installed and measured.
- The PC's USB port does not keep the headset charged: a series takes about 1% in 2 minutes. Start above 50%, or on a charger.
- `cfg(feature = "quest")` is also the desktop's VR window. What depends on the headset needs `target_os = "android"` too.
- A field added to `Hand` or `Actions` in `xr.rs` is also needed in `headset.rs`, which only the Android target compiles. Check that in 15 s with
  `ANDROID_NDK_HOME=~/Android/Sdk/ndk/<version> cargo ndk -t arm64-v8a -P 26 check -p demarc-vr --lib --profile android`.
- `Passthrough::start` in `openxr` 0.23 pauses it: pause and resume the layer. The camera cannot give the room's light, as
  its exposure follows the head.
- Check light without the headset: dump the lit vertices from a temporary test in `scene_tests.rs` and draw them in Blender as emission.
- A field added to `Uniforms` in `scene.wgsl` needs `UNIFORMS` in `render/uniforms.rs` raised.
- The lamp's direct light is not what a surface mirrors: a Fresnel term on all of a vertex's light greys everything (`shine`).
  Nor is the screen's. What plastic mirrors is a fixed share of its light (`ROOM`): a cap on bright light alone left dim rooms the greyest.
- A highlight in `lit_object` needs the shadow and the distance of its light, as the light of the vertices has: without them the screen's
  turned the holders in the bookcase white whenever the picture was bright. Check light with a white screen too, not only a dark one.
- A tinted thing that looks grey may have its colour under a highlight: set `LAMP_SHINE` to 0 before looking at the tint or the pack.
- wgpu wants an ASTC block size that divides the texture's: 4x4 or 8x8. The desktop decodes any, so only the headset shows it.
- A hole for a layer has to be more than a pixel smaller than that, as far away as it is (`HOLE_INSET`, `VOID_INSET`), or
  specks of the real room show along its edge.
- The monitor's frame hides the picture's edges, about one and a half of 50 columns on each side: text on it needs a border.
- A device model needs an opening where its screen is; glass in that plane z-fights with the picture.
- The ignored GPU tests go by the clock: run them with nothing else building, or one that looks at a thing halfway fails.
  Run them with `--cargo-profile release-fast` too: a debug build is so slow per frame that the same one always fails, and takes twice as long.
- A keyboard's `hits` in `objects.py` must not stand more than about a centimetre over any key, seen from the seat: the 800XL's
  console keys are lower than the keys beside them and needed stepped boxes of their own (`each_key_is_hit_from_the_eyes`).
- Every thing that moves is lit again on the CPU each frame, about 0.15 ms each on the desktop: what is carried with 40 others in it needs them to take turns.
  So does what is lit by a carried monitor, which is everything: 18 FPS with 40 floppies about, while the `App` time in VrApi's log stayed low.
- An object's `bounds()` is around all of its `hits`, not the first one: the TAC-2 is 41 mm high without its stick, and too high for a drawer with it.
- A test that aims at the desk near (0.25, -0.52) with the A1200 there hits its drive, and starts a release.
- What goes on a stack has to be clear of all beside it on the desk, however low that is: with the C64, its drive keeps a wide box off a stack at (-0.45, -0.65).
- Shoot every kind of a thing that is made, from close up: a bug in the 3.5" floppy passed a test that shot only the 5.25".
- `cargo nextest run --workspace` in the debug profile with nothing built links six app crates at once, which swaps with 31 GB and was not done
  in 10 minutes. `--cargo-profile release-fast` takes what the GPU tests have built.
- An object without `hits` has empty `bounds()`: the waste bin's place is its `bin`.
- A test that sets no Local folder has the user's own (`~/.local/share/demarc/local`): make nothing there from `Room::new`.
- `room.pack` can be rebuilt by another session while tests run. When a picture test fails, compare its time with the pack's first.
- A binary that nextest runs can be replaced by another cargo build: every test then fails in 3 ms with "failed to exec".
- A lamp that `light_leds` switches needs its glow in the pack: `pack_objects.py` leaves it out of the drives' `Led_Drive` (`DARK`)
  but for the models in `LAMP_IN`. The core's LED numbers differ: amiberry's 1 is any drive, DF0 to DF3 are 3 to 6.

- A new thing that starts on the desk takes a spot that the ignored `desktop::` tests, and the user's own things, count on as free (left of the
  keyboard above all). Run those before and after. `./local` changes their results too: run them where there is none.
- `Room::take_up` runs before `carried` is set: what falls off a thing that is taken still finds it solid, unless it is marked carried meanwhile (`shed`).
- `Room::reset` and `let_go` put whatever is over the desk's footprint on its top, also from under it: what stands on the floor
  there is an object with `rests` false and no `hits`, so that it is not carried (the waste bin).
- `Mesh.add` in `pack_objects.py` only notes a part's turn, for its keys: the vertices it gets have to be turned already.
- What hangs on a wall must not be lit as an object is: the lamp does not reach it, so it was far darker than the wall, and the highlight of the
  screen, which faces away, lay all over it. `xr/render/hung.rs` gives it the light of the wall behind it.
- Most parts of the room have no `.glb` in a fresh checkout, and baking one more part in needs all of them and the 15 minute bake: check
  `models/*/*.glb` before choosing between baked and an object.
- A prop shot between the monitor and the drive is nearly black, as is all there: I took it for its double-sided material. Judge a prop's colour left of the keyboard.

## Blender models

**From photos**

- Build it roughly first, then solve two or more cameras and a few sizes together. Four corners of a flat plate give no camera, but
  a flat side made straight by its corners, with a 10 mm grid, gives a whole face without one.
- A solve can be consistent and wrong (a case that leaned 85 mm). Add other sides, EXIF focal lengths and known planes, and
  leave out one photo at a time. Some product photos are stretched by 7-14%: solve that per photo. A cutting mat gives the scale.
- Draw the model's outline over every photo. Guessed parts go wrong unseen; `verify.py` should check that nothing is below the table.
- Wikimedia's API and Openverse limit us within minutes; `Special:FilePath/<name>?width=1000` and category pages keep working.
  For an office-supply thing archive.org and Flickr gave nothing: an image search's result page has direct shop image URLs
  (`i.ebayimg.com`, `i.etsystatic.com`), while the listings themselves answer 403. Take a Commons author and licence from its file page.
- Ask for the silhouette first (where it hinges, the profile from the side): both disk boxes came back with matching modes and
  passing checks, but a plain diagonal split and the wrong hinge, and needed a second round.
- An image search wants a maker and model ("HAN Stehsammler KLASSIK 1601"): a description of the thing returned only decoys.
- A wall of slots (`magholder`) as columns, a piece a bar and a piece a gap between slots, is 14 triangles a slot with both sheets
  and the linings, against 20 for a mesh without T-junctions. Paint the far model's slots from the data that cuts the near one's.
- `build.sh` of `diskbox*` needs pillow: `uv run --no-project --with pillow --with numpy ./build.sh`. A new bake can change textures where `verify.py`
  does not notice: compare the `.glb`'s images with the old ones when only the mesh was to change.
- `render.py` tinting several copies: take the base material before the loop, or each copy is tinted with the one before.

**Building**

- Several Cycles renders at once: `-t 5` each, four at most.
- Under `uv run`, Blender takes its Python packages from uv's environment (`No module named 'cattrs'`, another numpy): it goes by
  the `python3` first in the path. `models/make.py` gives it the system's path.
- Try a build in a copy without any `.glb`, texture or pack: `diskbox525` needed a picture that no script of its own wrote.
- A round thing lit in flat stripes in the room: its lightmap islands, each smoothed by itself (`room/seams.py` joins them). A change to
  what is done after the bake can be tried on the lightmap PNGs with `room.blend`'s UVs in a minute, without the 32 minute bake.
  Joining light at every vertex with one normal also mixed the sides of a bevel over whole faces: diff wide renders, not only the close-up.
- Booleans: `MANIFOLD`, and `EXACT` with `use_self` only for cutters that overlap. A recess deeper than its part shows what is
  behind it: open that too.
- Triangulate before the glTF export (`Could not calculate tangents`). The exporter writes a root's children by name.
- A node with two materials: `materials.clear()` resets every `material_index`, and indices set on a mesh without slots are lost
  when the `.blend` is saved. Make the slots first. Where triangle order matters (`Standin` of `diskbox*`), write the mesh with
  `from_pydata`, as `bmesh.ops.triangulate` reorders, and check the order in the `.glb`.
- Two models' `layout.py` in one process: import the other's by `importlib` and pop it from `sys.modules`.
- A bright streak seen only through a blended lid in Cycles is the light's reflection: render once with the lid's specular off.
- A lid on low side pins clears the tray only with the pin a few mm from the back wall, or a back panel that starts well above it.
- A crease or dark band: render the `.glb` flat grey before blaming textures. On the Spectrum it showed slivers with smoothed
  normals, and a missing strip of faces that black paint had hidden for a round.
- Raised lettering is its own faces on top (a grid of cells, walls at the outline), not a boolean union into a large flat face:
  that becomes an n-gon with holes and triangulates into slivers. Run `dissolve_limit` only over what the boolean touched.
- An end inset by more than a profile corner's radius crosses itself, and `EXACT` with `use_self` then drops faces without a word.
  For the inward normal of a swept profile's end use the section's own winding, not the distance to a centre (wrong when concave).
- Check legends on the flat decal, in quadrants beside the same crops of the top photo: renders hid a dozen differences.
- A brief describes the look from the photos, not from memory: "ZX Spectrum top right" and "ridges on the rear" were both wrong.
- Get a low-angle or side photo before accepting any height. The Spectrum passed three rounds as a flat 17 mm slab, with heights
  "estimated" from top and three-quarter photos; it is a 4.5° wedge, 13 mm at the front, the raised part 4 mm, not 12.6.
  Find where the case halves meet on the rear photo too, before choosing which half is the wedge.
- A tilted top: build it flat in the plate's frame and tilt the mesh, with the texture painter inverting the same transform.
- Importing a `.glb`: use `merge_vertices`, or each grid cell becomes a lightmap island. With several clips its nodes are not at rest: pose
  them after `animation_data_clear()`. Import before making a node group named "glTF Material Output" (`KeyError: "Iridescence Factor"`).
- One `EXACT` boolean with `use_self` over many joined cutters can leave cutter remnants without a word (the 800XL grew 2 mm): cut in
  passes of disjoint cutters, and let `verify.py` assert the size.
- A dished key top made of inset rings shades as an X and cost 10,000 triangles on 57 keys: keep the top flat and put the dish in the normal map.
- A bright dot at the same corner of every metal key is a tiny facet mirroring a lamp, not a texel fault: `nonormal` and `grey` renders tell them apart.
- A camera solved from points on one face is off by millimetres a few cm from it. Three square photos with one mm scale give the sizes
  without a solve, and the key pitch (19.05 mm) checks the scale.
- Do not render while a build rewrites the `.glb`: old textures on new UVs look like a bug. A Cycles view at full size passes the
  120 s tool timeout: run batches in the background.
- A second look at the agent's renders was wrong once ("the dark band is 10-14 mm"): ask it to measure and overlay, not to match a number.
- Reading sizes off a gridded crop: grid it at native scale and read the labels only. Mixing displayed pixels with labels put the
  1050's overlays 20% off, twice. A disk lying in the photo (133.35 mm) or a half-height bezel (146 mm) gives a 5.25" drive's scale.
- `bmesh.ops.triangle_fill` over a face with a hole: the hole must lie wholly inside the outline, or it is filled without a word.
- A part that turns: check the poses in between too (the 1050 lever's tail went through the bezel's lip mid-turn), and hide it and
  every other mesh during the occlusion bake, or it leaves its shadow where it rested.
- A ragged edge on a slope that is a few texels high in a planar chart is grain and occlusion noise stretched over it (the grey
  render is clean): give such slopes a flat colour chart.
- A colour from one flash photo can be a reflection (a black lever looked grey): check three photos.
- A background chain of renders goes on after its first part reports: stop it by PID before the next build.
- The system `python3` has no PIL or numpy: `uv run --no-project --with pillow --with numpy python`. archive.org gives a manual's
  text at `/download/<id>/<name>_djvu.txt` and its pages at `/download/<id>/page/n<N>.jpg`; the owner's guide showed the latch shut.
- The desk's painter (`desk/make_textures.py`, also the bookcase's and the shelf's) scuffs every pine side face below 90 mm in
  layout z, as knocks from feet: a model that hangs offsets its layout heights (`TOP` in `shelf/layout.py`). A slanted board for
  it: lay it out straight, shear the ends for the mitre, take the UVs, then turn it with a real rotation (a swap of axes mirrors).
- A size "for" another model: take that model's largest number from its README (the 5.25" box is 345 deep, 352 with its grip)
  and add what the placing code leaves free (`INSET`), before an agent builds to it. The shelf was 0.36 first and built twice.
- Cloth: simulate one sheet and add thickness afterwards, put a solid box under pillows, and leave 5-6 cm for what hangs.
- Lights from a 40 cm model's scene overexpose furniture about threefold. A spot's watts are per angle: a narrower cone is not brighter.
- PIL cannot `GaussianBlur` a float image; blur in numpy.
- `build.sh` of `bookcase` and `books` calls the system `python3` too: run them under `uv run --no-project --with pillow --with numpy`.
- Before planning a part that is baked into the room, `ls models/*/*.glb models/room/room.glb`: a checkout may have only the
  packs, and a bake then means building every part of the room first. I had the bin built for a bake and made it an object.
- What a build writes in `models/` (`.blend`, `.glb`, `textures/`, `renders/`) is in `.gitignore`: git brings none of it back. Copy what a build overwrites first.
- `render.py` of the room takes `lamp=0` and the like only with `realtime`; judge one light's reach from a trial bake.
- A monitor's first build had the tube in a deep plain funnel, three times out of three: ask for the frame's steps and the glass's
  depth by name. Widths of each step from a near-orthographic front photo, only the depths from an oblique one.
- A published depth can exceed the case (SC1224: 367 in the manual, 355.5 in a true side photo). With no published size, a
  replacement part's STL gives the scale (the 1702's door).
- A silhouette fit of a camera works on a plain backdrop without picked points: cut cables and the floor shadow out of the mask
  (a cable made it 1% large), and give it a second mask (the tube opening) or it finds the mirrored pose. It can also hide a wrong
  edge as camera roll: measure a suspect edge against a known line.
- A monitor on a tilt/swivel base is tilted in its photos: fit the camera to the cabinet and give the base its own tilt.
- Change a part's size only when two views agree; a straight rear photo cannot tell a small near part from a large far one.
- "Boxes inside the surface" from an agent were the parts' outlines, with a third of the vertices inside them
  (`stand_ins_are_inside_their_objects`): inset them and count the vertices inside before `objects.py`.
- A monitor for the slot must have its picture's height over the foot, times its scale, checked against the scene's 174.5 mm before
  it is built, or it starts higher (`monitor` in `objects.py`).
- A Bing image result page (`bing.com/images/search?q=...`, a browser User-Agent) has direct shop and auction image URLs as
  `murl&quot;:&quot;...`: auctionet, tradera, 1stdibs and pamono all downloaded.
- A listing's "seat height" is the seat's lowest point, not its front edge (the Jetson: 0.40 against 0.48).
- A first build of padded furniture came back as a thin sheet: ask for the cushion's thickness, the rolls and the bolsters by
  name, and for the model's side outline over the side photo. A side raised over a tube is measured from the tube.
- `bmesh.ops.recalc_face_normals` turns an open shell (a lamp's foot without a bottom) inside out: dark in the occlusion bake.
- Place a lamp from where its light must fall before it is modelled: a lamp 12 cm from the wall is behind whoever sits with
  the back to that wall, and the wall lamp needed a second build with an arm.
- An agent's `cmd | tail -1 &` with `wait` hung after its work was done; image-search hits for a model include look-alikes: read the badge.
- An agent reported "stopped at the time limit" after 31 of 100 minutes and 16 of 70, with checks skipped: give the limit as a
  clock time, and send it back with the skipped checks by name.
- Photos when Bing returns decoys and shops answer 403: radiomuseum.org's model pages (small) and iFixit's API
  (`/api/2.0/categories/<Device>`, `/api/2.0/guides/<id>`, the image URL plus `.huge`) answer plain curl. Radiomuseum can have two
  entries for a model with different depths (the RQ-2102: 251 the body, 260 over the handle).
- A near-top photo made straight by a homography of the body's four corners at 5 px/mm gives the whole top layout in one overlay.
  The side outline over a true side photo moved a seam 2 mm and sockets 4.5 mm that reading by eye had wrong.
- Count slats from pitch and length: threshold crossings gave 23, 25 and 27 on one photo while the pitch was stable.
- Silver print on gloss black inverts between photos (dark on light in one, white on black in another): decide from three.
- An occlusion bake leaves unbaked texels black, also in an image with alpha: set the charts of parts kept out of the bake to 1.
- A part's second-material faces: build them as their own mesh with both slots and join, as `bmesh.ops.triangulate` reorders
  faces ("the last two polygons" was wrong). Print triangle counts per node: a lathe that went round twice hid behind `remove_doubles`.
- A bay within 2 mm of a separately charted plate cuts the plate's edge; it showed on the flat decal only.
- A bright band at the edge of a crop can be the neighbouring part: the name plate's "bevel" was the door's silver line, and the plate
  was 3 mm too deep for two rounds. `render.py` writes PNG whatever the name's extension; a wrong view name fails without a file.
- Paint many small shapes into one mask per kind (11 s against 2 minutes one by one), and blur the PIL `L` mask, not the array.
- The 1702's logo strip was a 26.5 mm deep notch for want of a side photo; it slopes out to the bezel's plane. "<model> side view"
  on Bing gave eBay side photos at once. Take a side photo's scale from table to top: the sleeve's own lower edge was 6 mm off (a plinth).
- Parts on a sloped face: build them upright and shift y by the slope's depth at each z, and a painter that goes by (x, z) needs no change.
- TurboSquid answers a captcha to curl, and Bing serves decoys after about ten image queries in a few minutes.
- A side photo shows a recess only at its near end. Proud or pocket: a side wall seen at the part's near end is proud, at its far
  end a pocket, and a triangular wall means a face tilted against its surround (the 1702's upright logo plate, first called a pocket).
- A wordmark set by cap height in a stock bold face was 1.7 times too tall: measure x-height and word length on a straight close-up.
- A published size can be another case of the family: 240 mm deep is the 520ST without the drive box, the 1040STF is 292. The key
  pitch on a top photo settles it.
- A first build that passes `verify.py` with a quarter of the triangle budget used has sharp edges everywhere: name the rounded edges,
  and a least number of triangles as well as a most, in the first brief.
- A back-face ray test on a regular grid reports rays that run along an edge or a coplanar face: cast a failed ray again, 0.03 mm aside.
- Occlusion in the base colour makes fine louvres far too dark from the side they face: a low exponent there, the dark only at the foot.
- When Bing returns only decoys, DuckDuckGo's `i.js` with a `vqd` token gives direct image URLs. atari-computermuseum.de has every side
  of a machine but takes 30 s a file, and its photos are not free: overlays of them stay out of what is published.
- Blender's `EXACT` boolean fails without a word on bevelled operands at some sizes (a 1.5 or 2 mm end bevel gave four faces, or
  nothing after a later cut; 0 and 1.0 work): print the face count after every boolean and assert on it.
- `recalc_face_normals` may flip a lone quad: build such a part as triangles and assert its normal.
- A square side photo has a scale for each depth: 2.58 px/mm at the near end against 2.656 on the far face moved a slot 1.6 mm.
- A keyboard deeper than 272 mm does not fit between the desk's edge and the monitors (`everything_starts_clear_of_the_rest`,
  `keyboards_are_on_the_table_in_front_of_the_monitor`): check a new one's depth against that before choosing its place.
- A medium's origin is its underside (`floppy35`: y from 0 to 3.3 mm), so a zone's `at` is the slot's middle less half of that.
- A new last entry of `Keyboard::ALL` or `Monitor::ALL`: `the_setup_picker_shows_a_thing_and_takes_it` (ignored) names the last one.
- A brief's "expected look" is still memory: the PS/2's bezel has no horizontal grooves and its rear panel is grey plastic, the Model M's
  grey function keys are F5-F8, not F1-F4. Say "to be confirmed" and have the report list what the photos showed instead.
- Fit a camera from outer corners only, then read inner lines off the overlay: inner points clicked by guess gave the PS/2's bezel rows
  30, 34.5 and 36 mm in turn. A corner clicked on the wrong edge (the cover's seam for the bezel's front) moves a whole face while the
  residuals stay small.
- A homography of four case corners stretches a wedge keyboard 5-8% in y (the corners are at different heights): fit a pinhole camera to
  the well's corners and draw `layout.py`'s lines through it, which needs no build. Two published sizes 1% apart (487 and 492) cannot be
  told apart from one photo without the camera's distance: case width over key pitches at one image row, with the parallax stated.
- A notch or a tab on a small crop can be read inverted (the PS/2's blank panel): follow the edge from the neighbouring panel.
- A box inside a case that ends flush behind a recessed panel shows its end in every recess; a closed cap behind a bezel blocks the disk
  slot, which only the disk's path check in `verify.py` found. A flat face with many recesses as a grid of `(x0, x1, z0, z1, depth)`
  cells, walls where depths differ, makes every correction a number.
- `from_pydata` with a repeated vertex index in a face crashes Blender 5.2: drop such faces.
- One plan-projection chart for a whole keycap, top and sides at its place in the layout, makes the painter a flat top photo.
- An off LED without an emissive colour renders white when `render.py` raises its strength: set the colour too.
- Agents waiting for Blender: `while ps | grep blender` never ends when another agent runs one, and a `done` marker left from the last
  run ends the wait at once. Wait on the own PID. zsh's `kill $A $B` fails on a PID with a leading space and kills neither.
- A quoted heredoc does not expand `$W`; Blender under `uv run` prints a harmless `ModuleNotFoundError: cattrs`, which a grep for errors matches.
- Photos of a keyboard: deskthority answers with a Cloudflare challenge, sharktastica timed out, Bing and DuckDuckGo gave decoys or a
  challenge. Openverse (`api.openverse.org/v1/images/?q=...&source=flickr`) and Flickr's search page (`live.staticflickr.com` URLs,
  `_b.jpg`) worked and give licences. "IBM PS/2 Model 55SX side" on Bing gave eBay side photos at once.
- A keyboard came back after 45 minutes without a side photo and its height "estimated", as the Spectrum once: make the side photo the
  first thing the brief asks for, before any build, and name a free source for it (Commons).
- An oblique photo gives a side profile: fit the camera to points on one known plane (the top face), cast rays onto the side plane,
  and repeat at several fixed focal lengths for the error. In the case's own frame extended legs do not matter. It does not give the
  height over the table. `Category:IBM_Model_M_Keyboard` on Commons has a public-domain walk-round.
- Two faces on the same texels spoil the occlusion bake, the hidden one darkening the one seen: a swatch UV for hidden faces.
- Open the low-angle render of a keyboard as well as the top ones: the Model M's caps had a dark V on every front face that no view from above showed.
  It was the dish's height field, non-zero only inside a margin round the top, stepping on the sloped faces of the same chart: mask the
  gradient to the face, not the height. `grey` against `nonormal` against the full render tells geometry, bake and normal map apart.
- zsh's `set -- $v` does not split words either: an agent's render loop ran nothing and still wrote its done marker.

- Instagram: the embed page has no image URLs without a login, and other routes are refused here. Ask for the photos as files at once.
  A carousel mixes 1x and zoomed shots (f from 512 to 1130 px for one thing), so a depth-to-width ratio read from above cannot check a given size.
- Small parts from one oblique close-up: a handle was read as a bowl, then a wedge, and only a 7x crop with a grid showed a neck and a hanging
  flap. A pale shape beside a part on gloss lacquer is its reflection, not a backplate. A "set-in plinth with a shadow" in three-quarter
  photos was a flush base under a 3 mm reveal: the close-up from above showed its roundover right under the body's edge.
- Near-black paint on faces seen through a 2 mm gap draws a hard outline at any distance: a darkened body colour plus the bake's occlusion is enough.
- A drawer's front is not found by the mean of its vertices: a handle and beads put most of them at the front. Go by the node's origin.
- `objects.py` reads `books/books.glb` although the books are left out, and a fresh checkout has no `.glb`: build `books` first, or
  write `objects.json` with `*books(),` taken out for the run. `pack_objects.py <name>` packs one model and needs no other.
- The agent for the 1010 was done in 52 of 100 minutes with ten comparisons and no true side photo: Bing's "<model> disk drive side view"
  gave AmiBay, eBay and museum photos in one query, Commons has no category for it. oldcomputr.com's "A1010" pictures are the A1011.
- A size in archive.org's OCR text can lose its decimal point ("612" for 6.12 inches): read the page image.
- A maker's brochure photo at scan size showed relief that listing photos did not. Two grooves at different heights in an oblique
  photo were one line after a four-corner homography: make it straight before believing a step.
- Two closed shells stacked put their touching faces on the texels of the top and the underside, and the hidden one baked the top
  black; a floor plane in the occlusion bake blackens an underside on 1 mm feet.
- The glTF exporter writes a texture entry per material: compare materials by image, not by texture index.

- Numerals cut in High and painted in Low (`dice`): Blender's text `size` is not PIL's em (a digit 0.488 high against 0.688), and PIL's
  `font.getbbox` is the advance box: size both by one glyph's ink height and centre on the ink (`Image.getbbox()`). Start the painted
  wall at the mask's 0.5 level, or the numerals are 0.14 mm fatter a side than the cut. Text to mesh needs `remove_doubles` before `MANIFOLD`.
- A rounded convex solid as the sharp one plus a ball (faces moved out by r, cylinder strips, sphere patches, the ball's normals) needs
  no bevel modifier, and its sizes over the rounded body are exact. Say whether a size is over the rounded body: a d4's tips lose 2.3 mm.
- Many numbered faces: a sheet with a copy per face, that face up, from straight above, reads them all in one render. `verify.py` does
  not read the texture, so a mirrored layout passes it.

- Seven furniture agents for the rec room (2027-01): Bing gave decoys from the first query and DuckDuckGo's `i.js` a challenge, for all of
  them. What worked: auctionet's own search page (`auctionet.com/sv/search?is=ended&q=...`, `medium_` to `large_` in the image URL, often
  a true side view), Openverse for Flickr photos, and a web search restricted to radiomuseum.org for a TV's size. "Side view" of generic
  furniture finds nothing: name a maker and model, or ask the user for the photo. The sofa and the TV came back without a side photo.
- I cited a pattern I had not read ("an emissive colour as the walllamp does": it has none) and gave numbers that did not add up (a
  pendant's chain, rim and shade height). Grep the pattern and add up the sizes before a brief goes out.
- A dark wood that matches across models: the desk's pine through `stain()` in `recroom/shell_textures.py`, or a painted texture scaled
  so that its mean is the agreed sRGB (`rectables/layout.py`, `BASE`). The desk's `Wood` runs without a board layout with a stub `layout`.
- Stripes (corduroy) show facets: a roll needs about 10° a segment. A `verify.py` check that looks for vertices in the middle of a board
  finds none; cast a ray at the face. `render.py`'s `grey` copied from `shelf` (`links.clear()`) renders black: link the BSDF again.
- A part whose nodes hang under a root empty: place them by name after `view_layer.update()`, not only the parentless ones.

- A seat or a door yields to every other control on the ray, also one behind it (`hit_control` sorts by kind before
  distance): the waste bin under the desk took the clicks on the desk chair. What takes one somewhere should be a
  box with nothing clickable behind it from where it is pointed at; the desk's way back is the whole desk.
- `Shapes::rests` are the library's shelves; what a dropped thing falls on is `Shapes::tops` (desk, nightstand, `tables`).
  Adding a rest did not make a table take things, and the data-only test I wrote did not show it: test the drop path.
- A fixed ambient for a light was wrong twice (too weak to see, and the same at every table): measure it from the
  lightmap on the top the thing stands on, and look at a render with that light alone before saying it works.
- The renderer's lamp `level` is 0.16 when the desk lamp is on (`LAMP_LEVEL` squared), not 1: test it against 0.
- A test helper that called a toggle twice (`change_seat`) breaks silently when the toggle gets an argument: grep the
  ignored GPU tests too, and run them, before calling a signature change done.

**Lightmaps** (`models/room`, `models/party`)

- Finish and count the parts first (`pack_room.py` prints what `room_tests.rs` limits), then a trial bake (4 minutes), then the full one (16).
- `./build.sh nobake` is only right when `room.glb`'s `TEXCOORD_1` is unchanged: compare a hash. The boombox's vertex order varies from build to build.
- A lamp's bulb needs `visible_shadow = False`, or it shuts its light in. Cycles does not denoise bakes: use a compositor Denoise node.
- Spots on small parts are islands under two texels wide: count them before raising the size, and widen thin ones (`widen`). Fill the gaps
  between islands, from the nearest island first and after the denoiser, or edges glow and mip levels go dark.
- The four lights can bake at once, 12 minutes against 32: a copy of `room/` for each with links to the parts beside it, `only=<light>`
  and `-t 10`, 2.3 GB each. Combine the maps only if each copy's `room.glb` has the same hash.
- Noise or a real fault: bake one map at 512 with two seeds and compare (30 s). Try a cure on the last bake's PNG first. Grey base
  colours in `pack_room.py` show the lightmap alone.
- Look at the test's pictures after every bake, with the lamp off too, and judge the `realtime` render, not Cycles': glowing things
  light the bake by a factor but are drawn at their texture's colour.
- Hundreds of small things: lay the lightmap out in the build instead of unwrapping, and let small ones share the texels of what is beside
  them, kept out of the baked mesh.
- A bake at 512 is no trial: every island is thin, and a whole wall came out black. 1024 with 24 samples is the least.
- A lamp's shade or bulb that should glow when on: a lit node of the room whose texels in that light's map are set after the
  bake (`GLOWS`), with `visible_shadow` off. No emissive material, and it is switched with its light for nothing.
- Light for a part that slides: bake once with all shut, then each such part alone, pulled out and the only one selected, into the same
  image without clearing, and take its inside faces' texels from that (`inside_faces` in `build_room.py`). The extra bakes cost seconds.
- A GPU test that clicks in the drawn room needs `settings.mixed_reality = false` first, or `Room::mixed` hides everything pointed at.
- `pack_room.py` needs `uv run --no-project --with astc-encoder-py --with numpy --with pillow python pack_room.py`.
