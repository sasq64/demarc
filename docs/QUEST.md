# Meta Quest 3

## State: the 2D panel works

The Android APK runs unchanged as a floating panel. `scripts/run-android.sh`
installs it (`--quest` is the VR app, see below) with the headset attached over USB in developer mode. The manifest's
`<layout>` makes the panel 1024x640dp (1280x800 px, 200 dpi) instead of the
default 400x640dp portrait.

Tested 2026-12-19, Quest 3, Android 14, Horizon OS build 210:

| | |
|---|---|
| Database download, picker, 2x text | works |
| Touch, scrolling, arrow keys and Return, Back (all injected over adb) | works |
| C64 (VICE) | 50.1 fps, 25% of a core, render 0.8 ms |
| MS-DOS (Second Reality) | 70.1 fps, 5% of a core |
| Audio | AAudio at 44.1 kHz, 25 ms latency, no underruns once started |
| Home and back | keeps playing |
| Amiga | needs Kickstarts, through Import or copied to `files/amiga` with `run-as`; starts in the VR app |

Not tested: controllers and hands, the soft keyboard, the file picker,
`WebActivity`, long background playback, how A/V sync feels in the headset.

### Looking at it without the headset on

`adb exec-out screencap` returns both eyes, passthrough of the room included.
Run the app on a virtual display of the panel's size instead, and send input to
the id that scrcpy prints:

```sh
scrcpy --new-display=1280x800/200 --start-app=se.minnberg.demarc.dev \
    --no-audio --no-window --record=out.mkv --time-limit=30
adb shell input -d <id> tap 78 202
```

## Roadmap to full VR

The goal is a big CRT in passthrough or a dark room, with the picker beside it.

### Decisions

- **Compositor layers for the picture and the UI.** Each is rendered to an OpenXR
  swapchain and submitted as a quad or cylinder layer. The compositor samples
  them once, at display rate, so text is sharp and head motion stays smooth
  when a core drops a frame. The 3D room is a projection layer between the two,
  with a hole where the screen is.
- **The `openxr` crate and our own loop, no winit.** winit has no XR, and Bevy is
  not allowed in `crates/`. Vulkan only.
- **A `quest` Gradle flavor.** Immersive store apps must target SDK 34, the Play
  build targets 36. The flavor holds the VR intent category, head tracking
  feature, passthrough feature and the Khronos loader AAR
  (`org.khronos.openxr:openxr_loader_for_android`, 1.1.65). The phone build stays as it is.
- **The panel stays** as the fallback until M4 is done.

### M0: Vulkan spike (done 2026-12-19)

wgpu 30 runs on OpenXR's Vulkan device without a fallback: 72/72 fps, no stale
frames, and the session survives pause and resume. `player/xr/device.rs` is
what came out of it.

### M1: split the app from the window (done 2026-12-19)

`Gfx` draws into any texture view, `player/window.rs` has the winit window and
event loop, and `App` sets `redraw` rather than asking a window. Checked with
the tests and the 2D panel; not looked at on a phone, iOS or the desktop.

### M2: first demo in VR (built 2026-12-19, not yet tried with a controller)

`scripts/run-android.sh --quest` installs the VR app beside the panel, as
`se.minnberg.demarc.quest.dev`. It is the `quest` Gradle flavor and the `quest`
cargo feature.

- `player/xr.rs`: the session, the frame loop and the layers: the emulator,
  the UI, the pointer's beam and dot. `player/panel.rs` has the
  geometry, `player/xr/input.rs` touches and keys without winit.
- The trigger is a finger, on the UI as on the phone. On the emulator it is one
  too, or closes the picker when that is open. B or Y is Back.
- The emulator and UI layers are only drawn again when the app has something new; the
  compositor keeps the last image.

Seen over adb: the picker, keys, picking by touch events (injected with a
temporary hook), a C64 demo at 50.2 fps with the display at 72/72, the key bar,
Home and back with the sound going on. **To do in the headset:** the controller
ray and buttons, whether the panels sit well, a Bluetooth keyboard.

### Testing it on the desk

- `adb shell am broadcast -a com.oculus.vrpowermanager.prox_close` keeps it
  awake; `...automation_disable` gives that back to the sensor.
- `adb shell setprop debug.minimarc.headlock 1` before launch locks the panels
  to the head, so that `screencap` shows them.
- Without tracking, a "Finding position in room" dialog holds back every launch
  until it is answered with "Continue without tracking", each time anew. Tab and
  Enter (`input keyevent 61`, `66`) do that, but only once it is showing.
- A "Guiding Toast" of the system (in the log) forbids captures too, and can stay up.
- The compositor fades a new app in over some seconds: an early `screencap` is
  black. One that stays black is a system panel that forbids captures: look for
  `secure layer detected` in the log. `adb logcat -s VrApi` has the frame rate and the layer count (`LCnt`).

### The room (built 2026-12-19, only seen in screenshots)

A Commodore 1084 on a table, in a dark room that the demo lights. All but the
monitor are boxes. It is 1.3 times the real size (`MONITOR_SCALE`), which looked too
small: the screen is 35x27 cm, 0.8 m ahead and 0.22 m below the eyes; the UI
hangs to its right.

- `player/scene.rs`: the boxes (`BLOCKS`) and their light. The screen shines as
  4x3 patches. How much of each gets to every vertex, with shadows and two
  bounces, is baked at launch (0.35 s for 20k vertices); a frame's light is then
  a weighted sum on the CPU. `SCREEN_GAIN` and `CEILING` set the levels.
- `player/xr/render.rs` and `scene.wgsl`: draws it for each eye, 4x MSAA, and
  cuts the hole with its round corners. The picture's layer is a little larger
  than the hole (`OVERSCAN`) and has the black bars of a picture that is not 4:3.
- C64 demo: 72/72 fps, GPU at 25%, render 1.3 ms.
- **Models** (`crates/minimarc/models`): `monitor.blend` is the source, and
  `blender -b monitor.blend --python export.py -- monitor.bin` writes what the app
  embeds. No textures: the material's viewport colour goes into the vertices,
  with the shadows of the nearest 2 cm, and the lettering is geometry. The
  monitor is 4.5k vertices and 5.6k triangles, in the room's one draw call.
  - A vertex costs CPU for each emulated frame, not only GPU: keep them where
    the light changes, as around the glass, and leave flat parts coarse.
  - `trace` and `blocked` only know boxes: a model needs a few `stand_in`
    blocks, not drawn and inside its surface, for its shadow and bounces.

### The glass (built 2026-12-20)

A panel 5 mm in front of the picture, blended over the hole: dirt, and a faint
shine of the room that grows at a slant.

- `models/glass.png` is how much the dirt covers: film, wipe marks, fingerprints, dust
  and scratches. `python3 glass.py glass.png` writes it; the strengths are in there.
- The dirt is lit by the room and a little by the picture (`dirt_light`, `DIRT_GLOW`).
  `REFLECTANCE` in `scene.wgsl` is the shine, which also lifts the picture's blacks.
- It shows on a dark screen and nearly goes away on a bright one. 72/72 fps, GPU at 34%
  with a C64 demo.

### Mixed reality (built 2026-12-20)

With `XR_FB_passthrough` only the monitor is drawn, in the real room; without it, or with
`adb shell setprop debug.minimarc.room 1` before launch, the dark room is.

- The grip picks the monitor up by the ray, or by hand when close. It stays upright and
  turns with the hand. While held, the stick turns it and moves it nearer or further.
  Clicking the stick puts it in front of you again. The UI panel goes along.
- `panel.rs` has `Pose` and `Grab`. `Room::place` is where the scene is; it starts at
  the head, and everything in `scene.rs` is relative to it.
- The space is STAGE, meant to stay put when the view is reset; LOCAL moves.
- `Scene::new(true)` bakes the monitor alone, in a made up light (`real_light`);
  `MIXED_GAIN` is how strongly the screen lights its frame.
- Seen in screenshots: passthrough, the monitor and picker, a C64 demo at 72/72 fps with
  the GPU at 34%, the controller's ray. **To check in the headset:** the grab, the stick,
  resetting the view.
- Not there yet: the place is forgotten at exit (needs spatial anchors), real things
  in front do not hide the monitor, and it does not snap to tables.

### Hand tracking (built 2026-12-20, not yet tried with hands)

- With `XR_EXT_hand_interaction` the hands drive the controllers' actions: a pinch is the
  trigger, a fist the grip. There is nothing for the stick or for B and Y: Back is
  in the key bar and the picker.
- A touch does not drag until it has moved `SLOP` pixels, as a pinch moves the ray.
- **To check in the headset:** that taps land, that a fist does not count as a
  pinch first, and that the ray is steady enough to carry the monitor.

### M3: make it look right

- **Refresh rate.** Meta lists 100 Hz for Quest 3: an exact 2x for 50 Hz, which no
  phone gives us. 120 for 60 fps; try 140 for 70 Hz DOS, as rates above 120 are
  optional and Quest 3 only. Pick it per core with `XR_FB_display_refresh_rate`,
  fall back to the enumerated list.
- **Pacing.** VICE runs at 50.12 fps, so at 100 Hz a frame slips about every 8 s.
  Step the core from the XR frame loop and let the audio drift control absorb 0.25%.
- **CRT shader.** Pick the swapchain size from the angle the quad covers, and fade
  the mask and scanlines where they would alias. Try the sharpening and
  supersampling of `XR_FB_composition_layer_settings`.
- Retune `VIDEO_DELAY` and `SPEAKER_LATENCY` for the headset's speakers.
- A cylinder layer for a curved screen.

Done when a C64 scroller is smooth and the raster does not shimmer.

### M4: usable as an app

- Passthrough or the dark room, as a setting.
- Resize the monitor; remember where it was.
- Text entry for the search box: the system keyboard, else Bluetooth only.
- `WebActivity`, the file picker and Import start 2D activities: check they
  open over an immersive app and that the session comes back.
- Background: an immersive app loses its session when hidden; decide whether the
  sound goes on as on the phone.

### M5: optional

- Several screens at once, as demarc's grid. The cores have CPU to spare, but
  Android loads each core in place, so two C64s would share globals.
- Real models for the keyboard, the mouse and the room.
- Horizon Store: own listing and review, the bundled C64 ROMs and GPL cores to
  clear first. Sideloading needs none of it.

### Order

M3 and M4, once M2 is confirmed with a controller. Each one ends with a check in
the headset; adb cannot judge judder, shimmer or comfort.

## Sources

- [Refresh rates](https://developers.meta.com/horizon/documentation/native/android/mobile-display-refresh-rate/)
- [Native manifest](https://developers.meta.com/horizon/documentation/native/android/mobile-native-manifest/)
- [OS and SDK versions](https://developers.meta.com/vr/documentation/android-apps/min-os-versions/)
- [Passthrough](https://developers.meta.com/horizon/documentation/native/android/mobile-passthrough)
- [Panel sizing](https://developers.meta.com/horizon/documentation/android-apps/panel-sizing)
