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
| Amiga | needs Kickstarts through Import; not tested |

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
  until it is answered with "Continue without tracking", each time anew.
- The compositor fades a new app in over some seconds: an early `screencap` is
  black. `adb logcat -s VrApi` has the frame rate and the layer count (`LCnt`).

### The room (built 2026-12-19, only seen in screenshots)

A monitor on a computer on a table, all boxes, in a dark room that the demo
lights. The screen is 0.6x0.45 m, 0.95 m ahead; the UI hangs to its right.

- `player/scene.rs`: the boxes (`BLOCKS`) and their light. The screen shines as
  4x3 patches. How much of each gets to every vertex, with shadows and two
  bounces, is baked at launch (0.35 s for 20k vertices); a frame's light is then
  a weighted sum on the CPU. `SCREEN_GAIN` and `CEILING` set the levels.
- `player/xr/render.rs` and `scene.wgsl`: draws it for each eye, 4x MSAA, and
  cuts the hole with its round corners.
- C64 demo: 72/72 fps, GPU at 25%, render 1.3 ms.
- **Real models:** light is per vertex and apart from the surface's colour, so a
  mesh can have textures. `direct` takes any point and normal. `trace` and
  `blocked` only know boxes: give a model a few as stand-ins for its shadow.
  Large triangles need more vertices, or a lightmap.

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

- Passthrough (`XR_FB_passthrough`) or black, as a setting.
- Grab, move and resize the screen; remember where it was.
- Hand tracking: pinch as the trigger.
- Text entry for the search box: the system keyboard, else Bluetooth only.
- `WebActivity`, the file picker and Import start 2D activities: check they
  open over an immersive app and that the session comes back.
- Background: an immersive app loses its session when hidden; decide whether the
  sound goes on as on the phone.

### M5: optional

- Several screens at once, as demarc's grid. The cores have CPU to spare, but
  Android loads each core in place, so two C64s would share globals.
- Real models for the computer, the monitor and the room.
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
