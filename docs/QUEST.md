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

## Without a headset: the VR app in a window

```sh
cargo run --profile release-fast -p demarc-vr
```

The same room, pointer and settings as in the headset (`xr.rs`), with `xr/desktop.rs` in
place of OpenXR (`xr/headset.rs`). Mixed Reality shows grey for the real room.

| | |
|---|---|
| Click in the window, Esc | catch the mouse, let it go |
| Mouse, WASD, E and Q | look, fly, up and down; Shift is faster |
| Left button | the trigger: click, turn the desk lamp, the wall lamp or the window light off and on, slide a drawer out or in, sit down to read on the bed or back at the desk, press a key of the keyboard, or hold and look to drag, to slide the mouse, or to play the joystick |
| Right button | the grip: held, it takes a thing until it is let go; a click takes it until the next one; the wheel forward sends it to where one looks, back returns it, Shift and the wheel turn it |
| Shift and the wheel | turn the view, when nothing is held |
| The wheel, and with Shift | the picture's height and width, when the monitor is pointed at |
| The wheel | the desk lamp's light, when it is pointed at |
| Z and X | A and B of the controller: the left and the right button of the mouse, while it is held; Z is the joystick's fire, and X is Space while that is in the hand |
| Middle button | A, as Z; on the desk, a disk box or a magazine holder it opens the create dialog, and on a floppy or a tape the one that changes that |
| Z and the wheel | fire and the stick of the joystick, while it is held or played; the left button fires too while it is in the hand |
| Left button, or Shift and the wheel | turn a page of the document in the hand; the wheel alone looks for a page |
| B | Back, in the navigator |
| F | the monitor in front of you, the rest around it |
| Tab | the keyboard types, in the emulator or a text field, or flies again |

Keys that do not fly always go to the app.
The settings are not kept. The ignored test in `tests/desktop/controls.rs` runs it without a window, and saves
what it sees in `$MINIMARC_SHOTS`.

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
frames, and the session survives pause and resume. `xr/device.rs` is
what came out of it.

### M1: split the app from the window (done 2026-12-19)

`Gfx` draws into any texture view, `player/window.rs` has the winit window and
event loop, and `App` sets `redraw` rather than asking a window. Checked with
the tests and the 2D panel; not looked at on a phone, iOS or the desktop.

### M2: first demo in VR (built 2026-12-19, not yet tried with a controller)

`scripts/run-android.sh --quest` installs the VR app beside the panel, as
`se.minnberg.demarc.quest.dev`. It is the `quest` Gradle flavor and, since 2026-12-31, the crate `demarc-vr`
(`crates/demarc-vr/src`, which the paths here are in; `mini-player` has what it shares with minimarc).

- `app.rs`: `VrApp`, a `Player` (which plays, and has the UI, as in the phone's `App`) and what VR has besides.
  `xr/session.rs` has what the headset and the desktop's window share.
- `xr/interact.rs`: what the hands do (`VrApp::point`, over `Room::pick`), and `xr/controls.rs` what they carry. `xr/room.rs`: the things, and in `xr/room/`
  what is pointed at (`hit.rs`), where things lie (`place.rs`), what is kept (`save.rs`) and the documents (`books.rs`).
- `xr.rs`: the session, the frame loop and the layers: the emulator,
  the UI, the pointer's beam and dot. `panel.rs` has the
  geometry, `xr/input.rs` touches and keys without winit.
- The trigger is a finger, on the UI and on the emulator. B or Y is Back.
- **An icon in place of the dot shows what can be done where the beam ends** (`xr/icons.rs`, 2026-12-30, only tried in the desktop window's tests): go to the
  other seat or through a door, open or close a drawer or a disk box, eject a disk, turn a light on or off, go through the disks of a box or the
  magazines of a holder, size the picture (the stick), change the
  monitor (the trigger beside the picture, or anywhere on it when that is off) or the keyboard (beside the keys), slide the mouse, play the joystick. There is none while one goes through a box, to read the labels.
- **The trigger on the room's door goes to the rec room, and on the stair there or an exit of the party back to the room** (`Room::hit_control`, `doors` in the packs,
  2026-12-30, the rec room 2027-01-01, only tried in the desktop window's tests). It changes the settings' Location, so it is kept. The party is reached by the settings.
- **The grip takes a thing, and letting go of it lets go of that** (`Press`, 2026-12-28, only tried in the desktop window's tests). A click, shorter than
  `AIM_DELAY`, takes it for good: then the end of the next press lets it go. The joystick and documents (`Room::uses_stick`) always stay in the hand: a later
  click drops them. A controller that goes idle leaves what it has where it is, until it is back.
- **The stick forward sends what is held to where the hand points** (`Reach`), on the desk, in an open drive or in the bookcase; back returns it,
  to the side turns it. Pointing nowhere useful it is back in the hand meanwhile. The phone, the terminal's window, the big screens
  and the monitor in Mixed Reality slide closer or away instead (`Room::slides`).
  On a stack, in a drive, a holder or the bookcase it stays until one points 4 cm beside that (`STICKY`, `Room::target`), or 1 cm for another of them.
- **Beside the desk a ghost shows where it goes when it is let go** (`Renderer::ghosts`): where the hand points, else where it was taken
  (`Room::home_goal`). The hand's stick turns it. Not for the joystick and documents, and there is none for a floppy that would be destroyed.
  **To check in the headset:** that 0.3 s tells a click from a hold, that the stick is not pushed by accident, and that the ghost does not disturb.
- **The stick of a hand that holds nothing turns the view**, 30 degrees for each push (`Controls::turn_view`, `VIEW_TURN`), but not in Mixed
  Reality. The headset gets a new reference space, turned around the head (`Spaces::turn`); resetting the view undoes that.
  **To check in the headset:** that it turns on the spot, and that no frame is seen from the old place.
- **The stick of the hand that points at the monitor sizes the picture** (`VrApp::size_picture`, 2026-12-29, only tried in the desktop window's
  tests): to the side its width, forward and back its height, 0.6 to 2 times what fits (`Gfx::stretch`). Larger crops it, smaller has black
  borders. Each monitor and big screen has its own, in `<data>/picture_sizes.json`. The push has to begin on the monitor, and until the stick is
  back that hand does not turn the view. The height goes in steps of two lines, for the scanlines to stay on whole pixels; a picture of more
  than 288 lines with its borders has them on parts of pixels.
  **To check in the headset:** the speed (`SIZE_SPEED`), and the scanlines of a picture with borders.
- The emulator and UI layers are only drawn again when the app has something new; the
  compositor keeps the last image.

Seen over adb: the picker, keys, picking by touch events (injected with a
temporary hook), a C64 demo at 50.2 fps with the display at 72/72, the key bar,
Home and back with the sound going on. **To do in the headset:** the controller
ray and buttons, whether the panels sit well, a Bluetooth keyboard.

### Testing it on the desk

- `adb shell am broadcast -a com.oculus.vrpowermanager.prox_close` keeps it
  awake; `...automation_disable` gives that back to the sensor.
- Outside its boundary the headset goes to passthrough and throws the app out (`FocusPlaceholderActivity` in the log).
- `adb shell setprop debug.minimarc.headlock 1` before launch locks the panels
  to the head, so that `screencap` shows them.
  `debug.minimarc.near 30` with it puts the screen 30 cm away.
- Without tracking, a "Finding position in room" dialog holds back every launch
  until it is answered with "Continue without tracking", each time anew. Tab and
  Enter (`input keyevent 61`, `66`) do that, but only once it is showing.
- A "Guiding Toast" of the system (in the log) forbids captures too, and can stay up.
  It does when the headset lies outside its boundary.
- The compositor fades a new app in over some seconds: an early `screencap` is
  black. One that stays black is a system panel that forbids captures: look for
  `secure layer detected` in the log. `adb logcat -s VrApi` has the frame rate and the layer count (`LCnt`).

### The room (built 2026-12-24, only seen in screenshots of the desktop build)

A boy's room of the 80s at night: `models/room`, with the desk, lamp, bed and window of their own directories. Without
Mixed Reality only. It took the place of a table of boxes in an empty room. The monitor and the C64 have their real
size: 1.3 times that was too large next to real things. The screen is 27x20 cm, 0.8 m ahead and 0.28 m below the eyes.

- **`models/room/room.pack`** is what the app has (an asset of the APK, mapped by `startup::pack`; embedded on the desktop), written from `room.glb` by `pack_room.py`: one mesh, already in the
  scene's coordinates, and ASTC textures. `room.rs` reads it; a GPU without ASTC gets them decoded.
- **What keeps it light:**
  - Textures: 36 MB with their smaller copies, where `room.glb`'s are about 300 uncompressed. Deflated in the pack, 20 MB, and inflated when the room is loaded.
  - Two texture lookups a pixel. The normal maps are left out, as the lightmap has the shape's light in it, and the
    lightmap has one light in each channel, without its colour: the desk lamp, the street, the wall lamp and the night
    light (`LIGHTS` in `pack_room.py`, `Shapes::lights`, `Uniforms::lamps`). A light that is off is a 0 there. The alpha is the root of its light.
  - 60k triangles, 49k vertices, 14 draws an eye. `pack_room.py` splits long edges near the screen.
    `room_tests.rs` has limits for these.
  - The screen's light on it is added up in the vertex shader (`room_vertex`), as it is on the objects
    (`object_vertex`), so it costs the CPU nothing for an emulated frame.
  - What bounces onto it is evened out along the mesh (`Room::smooth`), or the few rays show as blotches on the walls.
  - It gets fewer rays than the rest (`ROOM_POINTS`, `ROOM_RAY_STEP`): the bake takes about 40% longer with it.
- **Light:** the lightmap, plus the screen's light. How much of each part of the screen gets to every vertex, with shadows
  and two bounces, is baked at launch. The things that can be moved are lit by the same lamp (`lamp` in `scene/light.rs`, as
  `build_room.py` has it), and their shadow takes from the lightmap (`Scene::lamp_left`): in a texture on the desk's top, by the vertex elsewhere.
- **The desk's shadows** (`Scene::bake_desk`, 2026-12-30, not tried in the headset) are baked in a thread of their own, before the rest. With Fine Shadows
  in the settings only the edges get more rays (`EDGE_POINTS`): 0.10 s on 3 threads of the desktop, 0.04 s without, 0.84 s for the rest.
- What can be moved also mirrors a little (`shine` in `scene.wgsl`): 4% of the light around it, up to 20% at a
  slant, and a highlight of the lamp (as far as its light gets there, `Shade::highlight`) and of the screen. Without it black plastic is a hole. One roughness for all:
  the packs have none. The lamp's own light is capped there (`LAMP_CAP`), or what lies under it turns grey.
  Metal has no colour of its own and mirrors in its texture's, brightest towards the light (`METAL_ROOM`). Which
  vertices are metal comes from the model's metallic texture (`pack_objects.py`, the fourth number of the glow).
- `room::SHAPES` are its boxes, for shadows and bounces, and where things fall, from `models/room/plan.py` by
  way of the pack's header.
- **What is not baked into it** is in `models/objects.json`, which `models/objects.py` writes (`objects.rs`): the
  boxes, where each starts and how it is carried. `Room::things` in `xr/room.rs` has them in that order, and code that wants a
  particular one asks for its `Role`.
  - Its model is `models/packs/<model>.pack`, which `models/pack_objects.py` writes from the `.glb` and `pack.rs` reads:
    ASTC 4x4 textures with all their levels, deflated. They have half the size of the `.glb`'s:
    on the headset there was no difference to see, and the APK is 134 MB smaller. A set of 2048 is 7 MB on the GPU.
  - Each is drawn by the matrix of its pose (`Shown` in `xr/render/shown.rs`; one uniform buffer an eye, a slot of `STRIDE` for each).
  - One with `blocks` is a body of the `Scene`: it throws shadows, and its light is baked again once it lies still. One
    without is lit when it or the monitor moves (`scene::light_alone`), without bounces, and all of it as
    much in the shadow of the bodies and the furniture as `Scene::shade` has it.
  - **Let go over the desk it falls** (`Room::let_go`, `drop.rs`), flat and with its box's underside on the desk.
    Only boxes count, and none may stand in another: it goes to the nearest free spot. Boxes, documents, floppies and tapes stack, centred
    (`Room::restack`), from the lowest up: disk boxes and games' boxes of any size, documents of any size, 5.25" floppies, 3.5" ones and tapes. The mouse or
    joystick can be on boxes and documents, with nothing on it, and a game's box that stands on its narrow side on other boxes. What goes on what, and how, is in one
    table, `Layer::rule` in `stacking.rs`, also for a monitor on a desktop and the props. A box opens only with nothing on it, and takes nothing while it is open. One that does not fit as it is turned lies along the stack. Things may stick out 5 cm over the
    edge (`OVERHANG`), not into a wall. Anywhere else a thing goes back to where it was taken. In mixed reality the desk has no end, and the monitor stays where it is let go.
  - **Floppies and the joystick come into the hand** (`Hold::Hand`, `Controls::carried`, 2026-12-26, only tried in the desktop
    window's tests): where the grip pose is, turned as the aim pose (`Grab::in_hand`). The rest stays at a distance.
    - Let go over the desk a floppy falls. Before it has arrived in the hand it goes back to where it was taken, and 30 cm
      under the desk's top (`THROWN`), pointing nowhere useful, it is destroyed.
    - **The grip pressed again for 0.3 seconds aims the joystick or a document** (`Room::target`), as their stick is in use: a ghost shows where it lands,
      and letting go of the grip puts it there; aimed at nothing it stays in the hand. The joystick does not play meanwhile.
    - Either stick turns what is aimed or sent out, the other hand's while that has nothing.
    - The other hand does all it does otherwise, but not with the joystick (`Controls::carried` has one for each hand), also take a second
      thing. Its grip takes the thing out of the first hand, pointed at or
      within 8 cm (`Room::takes`, `Controls::pass_to`). Only bringing the monitor back with a click of the stick waits until both are empty.
    - **To check in the headset:** how it lies in the hand (`DISK`, `JOYSTICK` in `hands.rs`), and that a floppy is not destroyed by a hand in the lap.
  - **The grip takes the first thing that the ray hits**, and only when there is none the one it passes by less than 3 cm (`GRIP_MARGIN`,
    `Room::nearest`): with that around everything, things covered those behind them.
  - In the bookcase things get a quarter of the room's own light (`SHELVED` in `scene/light.rs`), or they shine against the dark shelves.
  - **What the grip would take glows** (`Renderer::pointed`, `w` of `Uniforms::tint`), or the latch alone when the
    trigger would work that (`Renderer::latch`).
- `xr/render.rs` and `scene.wgsl`: draws it for each eye, 4x MSAA, and
  cuts the hole with its round corners. The picture's layer is a little larger
  than the hole (`OVERSCAN`) and has the black bars of a picture that is not 4:3.
- **The trigger on the desk lamp turns it off and on** (`Room::lamp`, `scene::hit_lamp`), until the next start. The stick
  dims it or makes it brighter meanwhile (`Room::lamp_level`). Off, there is the
  street's light and the screen's. Nothing is baked anew: its channel of the lightmap is left out, and the lamp's light on the objects is left out by the shader.
- **The trigger on the wall lamp or the window light's shade switches that** (`Room::lights`, `Room::hit_control`, the boxes of `LIGHTS`). The wall lamp
  starts off. The street's light has no switch. What can be moved gets the window light
  (`scene::from_window`) in the fourth part of its vertices' `ambient`: baked with bounces if it throws shadows, else with `WINDOW_AROUND` for those.
  How bright it is comes from `NIGHT_WATTS` in `models/room/plan.py` with the pack, so change that only with a new bake of the room.
  **To check in the headset:** that they are easy to hit from the seat, and whether the alpha's light bands.
- **The trigger on a drawer's front slides it out, and back in** (`Room::drawers`, `Room::hit_control`, `Renderer::slide_drawers`): three in the
  desk and three in the nightstand by the bed, `shapes.drawers` of `room.pack`. A drawer is a range of the room's vertices, written anew as it
  moves. Its inside has the lightmap of when it alone is out, its front that of when shut; the screen's light on it stays as when shut, and
  it throws no shadow when out. **To check in the headset:** hitting the fronts from the seat and from the bed.
  - **Things go into one that is all the way out** as onto the desk (`Room::ground`, `Thing::drawer`, `Drawer::inside`): let go over it or aimed
    into it, beside each other or stacked, if they are not higher than its sides (the TAC-2 is too high for the desk's top drawer). They slide
    with it, and are not drawn or hit while it is shut. Their place is saved as with it shut, and drawers start shut. In Mixed Reality they stay
    hidden, but the keyboard and the mouse come back to the desk. The mouse does not slide in one.
    **To check in the headset:** reaching the bottom drawer, and how dark things are in there.
- **The nightstand's top takes things as the desk does** (`scene::tops`, `Shapes::nightstand`), and A makes a box or a holder there too.
- **What moves is lit by the nearest of the desk lamp and the wall lamp** (`scene::Lamp`, `Shapes::wall_bulb`), never by both. The wall lamp
  only counts while it is on: else the desk lamp's faint light off the walls is all there is by the nightstand, as before. What has blocks (keyboard,
  drive, monitor) is baked anew when its lamp changes. Things throw no shadow on the nightstand from the wall lamp, as its lightmap has none of them.
  **To check in the headset:** what is carried changes lamp halfway, which should not show.
- **The trigger on the bed seats one on its edge to read** (`Room::hit_control`, `Room::change_seat`, `READ_HIT` in `plan.py`; the chair
  that stood there is left out since 2026-12-27), with the wall lamp on, and the
  trigger on the desk from there takes one back. The space moves, as for the stick's turn (`Controls::seat`, `Spaces::set_turned`), so what is in
  the hand comes along and the rest stays. A view reset puts one back in the seat one is in (`Room::seat`); Mixed Reality or another setup leaves it. Not in the hall.
  **To check in the headset:** the height of the eyes there (`READ_SEAT` and `READ_TURN` in `plan.py`), and that the desk is easy to hit from there, and the bed from the desk.
- **The grip carries the monitor**, as the keyboard: upright, alone.
  Its `Thing::pose` is where the scene would be for it to start where it is. The picture's layer, the sound and the screen's light go
  with it; the light and the shadows once it lies still (`Scene::bake` with `scene::Placed`). Clicking the stick puts it back, and
  so does a restart or switching Mixed Reality.
- **The posters** are the pictures (jpg, png, gif, bmp, tga, tiff) in the Local folder's `Wall`, read when the room is loaded
  (`posters.rs`). The APK has none; `just vr-sync-local` copies those of `local/Wall`.
  - Each goes to the free slot of `models/room/posters.json` nearest its shape, then nearest the desk, and is cropped to it.
    Wide pictures get the wide slots first, then the rest choose by file name.
    There are ten; one without a picture is blank paper, and a picture without one is left out with a warning in the log.
  - They are converted to ASTC 4x4, 1024 squared (1.4 MB each), by an encoder of our own (`posters::block`), and kept in the
    release cache under `posters`, by what is in the file. Each picture is one more draw an eye.
- **A bookcase and a cassette player** (2026-12-24, only seen in pictures from the test): `models/bookcase` between
  the window and the bed, where a poster was, is part of `room.pack`. `models/boombox` on the desk beside the monitor is an
  object since 2026-12-25, but left out for now (`LEFT_OUT` in `models/objects.py`), as it does not fit on the desk.
- **A TAC-2** (2026-12-25, only seen in pictures from the test): `models/tac2` on the desk right of the mouse, in the
  hand with the grip. Not in Mixed Reality.
  - **Held, the controller's stick is its stick, and A (X) or the trigger its fire button** (`Controls::joystick`, `VrApp::set_pad`):
    eight ways, past half a push (`STICK_PUSH`), to the core's first joypad (`JOYSTICK_PORT`). The stick does not turn or push it then.
    B (Y) is Space, and not Back.
  - **The other hand goes to its stick** if it has nothing (`Controls::on_stick`, `hands::Grip::Stick`), and leans with that. Its controller
    plays the same way, and does not point meanwhile; its grip takes the joystick over when it is near. It is free while the joystick is aimed.
  - **The trigger held on it plays it where it lies** (`Controls::plays`): the stick is its stick, and A its fire button. The hand goes to
    it meanwhile, with a finger on the button (`hands::Grip::Buttons`).
  - **A gamepad** (`gamepad.rs`), paired with the headset, is the core's first joypad too, all of its buttons by their place on a RetroPad:
    the bottom one is fire. What the others do is up to the core. Its left stick is the d-pad. It does nothing in the UI.
    Used, it puts the joystick in the hands (`Controls::hold_gamepad`), where the headset sees them (`Hand::bare`) as they hold no controller. A controller's grip lets go of it.
  - **In a hand it has the picture not held back** (`Player::live`), so that is ahead of the sound. The core still works on the next frame while one shows.
  - The stick leans and both buttons go down (`Renderer::move_joystick`). Tracked hands have neither.
  - **To check in the headset:** how the hand on the stick looks (`ON_STICK` in `hands.rs`), that the first joypad is the port demos read (2 on a C64, the joystick's on an Amiga).
- **Four books can be carried** (left out for now, `LEFT_OUT` in `objects.py`) with the grip: three in the bookcase and one on the desk (`models/books/books.glb`, one node
  a book, each where it starts). They turn every way with the hand and
  stay where they are let go; near something to rest on a book does so on its lowest corner (`Object::foot`). Where they were left is kept in `book<n>.json`. Not in Mixed Reality.
  **To check in the headset:** that a book is easy to take out of the shelf and to lay flat.
- Left out: the window's glass, and moving the lamp. The phone, the mouse and the books throw no shadow.
- The ignored test `the_drawn_room_from_all_sides` saves pictures of it in `$MINIMARC_SHOTS`.
- **To check in the headset:** the frame rate and the GPU's share, how long loading takes, the size of the room
  around a real seat, whether the dark walls band, more so with the lamp off, and that the lamp is easy to hit.
- **The 1084** is `models/1084/1084.glb` in the repo's root, textured since 2026-12-23 (only
  seen in the desktop window). It was `crates/demarc-vr/models/monitor.bin`, without textures, before.
  - Vertices cost time in the bake: keep them where the light changes, as around the glass, and leave flat parts coarse.
  - `trace` and `blocked` only know boxes: a model needs a few `blocks`, not drawn and inside its surface, for its
    shadow and bounces.

### More monitors, with textures (built 2026-12-20)

The settings page chooses between the Commodore 1084, a "Color Display CM-14" and a
"Color Television CT-17" (`settings::Monitor`).

- `models/crt.glb` and `tv.glb`, as Blender exports them, are what their packs are made of. Only meshes with a
  texture are taken, so its own glass is left out. Nodes may be moved and turned, but not scaled.
  The origin is the middle of the screen, which has to be 272x204 mm. `SCREEN_SIZE`, for all monitors, is a little more,
  so that the frame covers the picture's edge. The 1084 is 4 mm behind the picture (`back` in `objects.py`), as its tube
  bulges: its black rim showed around the picture.
  The television's is 345x260 mm, so it is drawn at 79% (in `objects.py`), which puts its foot right too.
- The Commodore 1702 and 1950 and the Atari SC1224 (`models/1702`, `1950`, `sc1224`, built 2026-12-27) are drawn at
  the scale that makes their picture 275 mm wide (1, 1.03 and 1.22). Their picture is then higher over the foot than
  the scene's 174.5 mm, so `monitor` in `objects.py` starts them that much higher (28, 43 and 8 mm) and the picture
  goes with them. Not seen in the app or on the headset yet.
- Colour with the occlusion as alpha is 2048 squared, the normals half that. They are loaded when the
  monitor is chosen, and only those of what is in the scene are kept.
- The light is per vertex, as for the rest; the normal map only shades it (`FROM` in `scene.wgsl`).
  Emission works (the LED), roughness and metalness are not used.
- Another one needs a `Monitor`, and an entry in `models/objects.py`.
- On the headset loading the textures took 0.43 s (uncompressed, before the packs) and the bake 0.15 s, and the display stands still for both.
  In the picker at 72/72 fps the GPU is at 39% with the CM-14 and 44% with the television, 38% with the 1084.
- **To check in the headset:** how they look, the switch in the settings, and a demo at 100 Hz.

### The party (built 2026-12-25, only seen in screenshots of the desktop renderer)

The settings' Location (`settings::Location`) is the room, or a seat in the hall of `models/party`: on the tower or
on the floor. Mixed reality is always the room.

- `room::shapes(location)` gives the boxes of a seat, and `Xr::shapes` has those of where the app is; `room::Room::new` opens its
  pack. `Xr::update_scene` follows the setting, and the renderer loads the other `Interior`.
- The hall is lit by its lightmap alone (`Shapes::is_hall`, `Room::by_map`): the picture's light is the map's alpha
  times its mean colour. What stands on the table has the screen's light per vertex as in the room, and
  `Shapes::sky` in place of the lamp's.
- The screen is the object `bigscreen` in the monitor's slot (`objects::chosen_at`), with a `scale` in its start,
  so the picture, its hole and the speakers are those of a monitor 43.6 times the size.
- `the_party_from_its_seats` in `tests/desktop/rendering.rs` (ignored) saves pictures of it to `MINIMARC_SHOTS`.
- **To check in the headset:** all of it: the frame rate with 69k triangles, the loading time, the picture's size,
  the sound's level, and that the APK, 31 MB larger, still installs.

### The rec room (built 2027-01-01, only seen in screenshots of the desktop renderer)

`Location::RecRoom`, the basement of `models/recroom`, through the room's door; its stair leads back.

- The desk is the room's, at the same place from the seat (`Location::has_desk`): what stands on it, its drawers, the
  lamp, the bin and the corkboard are there.
- **The bookcase by the desk is the bedroom's** (2027-01-02, only seen in a test's picture): `Thing::shelf` is always a place on the
  bedroom's shelves, and `Room::shelf_place` has it in the room one is in. Places are saved in both rooms, in the same files.
- What is on the nightstand, or on the shelf over the desk, stays in the bedroom (`Room::is_elsewhere`). What is left on a table of the
  rec room goes to the desk, or back to the bookcase, when one leaves; its files are in `Desk`.
- `Shapes::sits` are more seats, the sofa and the chairs at the table (`Control::Seat`, `Room::sit`); none
  has a lamp to read by (`Room::reads`). A seat yields to any other control on the ray.
- `Shapes::tv` shows the monitor's picture: a second emulator layer (`Room::screens`) behind a hole of its own in the
  room (`tv_slot` in `Renderer::draw`), at `Television::pose`.
- Lights: `Room::lamp` is the desk lamp; of `Room::lights` the first is the television's, which has the picture's
  mean colour (`Light::picture`) and no switch, then the floor lamp in the corner, clicked itself, and the rest by the wall switch. `Light::at` is
  where the last is for what is on the desk. A light's `ambient` has, for each of `Shapes::tops`, what its lightmap has on
  that top times `AMBIENT` in the plan: what moves about has that of the nearest top (`Shapes::nearest_top`) when the
  light is on, flat and with nothing to bake (`around` in `Renderer::draw`), and the desk lamp's light by the same share.
  A pack with these has no window light and no second bulb.
- Things are put down on the game table, the coffee table and the end table (`Shapes::tables`, in `Shapes::tops`).
- `the_rec_room_from_its_seats` (`tests/desktop/rendering.rs`) and `the_rec_room_has_seats_a_switch_and_a_television`
  (`tests/desktop/setup.rs`), both ignored, save pictures of it to `MINIMARC_SHOTS`.
- **To check in the headset:** all of it: the frame rate with 66k triangles, two layers with the picture, the APK 25 MB larger.

### The C64 (built 2026-12-23, only seen in the desktop window)

In front of the monitor, at its scale, in the dark room and in mixed reality. `models/c64/c64.glb` in the repo's
root is what its pack is made of.

- **Its keys can be pressed** with the trigger, one for each hand, so that shift, Ctrl and RUN/STOP with RESTORE
  work. A key stays down until the trigger is let go. SHIFT LOCK latches, in the core and halfway down.
  The one pointed at is lit up alone (`Renderer::pointed_part`); beside the keys the whole keyboard is.
- `keys::c64_key` has the libretro key of each, as VICE's positional keymap wants it, found by pressing them in the
  core and reading $CB. Other machines get the same ones, so there some of the legends are wrong.
- Keys move for typing and the key bar too: `VrApp::move_keys` goes by what the core has down (`InputState::keys_down`).
- `pack.rs` keeps the nodes apart (`Mesh::parts`), `scene::Key` has each key's vertices and its box for the ray, and
  `Renderer::move_keys` rewrites the positions of those that move. Their light stays as it was baked.
- The legends blurred at a slant: the models' textures have 4x anisotropic filtering (`ANISOTROPY`) and a mip bias
  (`SHARPEN` in `scene.wgsl`). A stronger bias would shimmer as the head moves.
- They were still blurred from where one sits, though sharp up close: the eyes were drawn at the size the runtime
  recommends, 1680x1760, which is coarser than the display. Now 1.3 times that, 2184x2288 (Resolution
  in the settings); `adb shell setprop debug.minimarc.eye 1.5` goes before the setting. In the picker at 72 Hz the app's GPU time
  went from 2.05 to 2.8 ms, and the GPU from 31% to 36%. Not yet seen in the headset.
- On the headset the bake took 0.63 s with it in the dark room (36k vertices), and its textures 0.50 s,
  uncompressed. Mixed reality has them as well.
- **To check in the headset:** that the keys are easy to hit, with a finger too, that the legends can be read, and what
  it costs in mixed reality.

### The Amiga 1200, and moving the keyboard (built 2026-12-23, only seen in the desktop window)

The setup picker chooses between the C64, an Amiga 1200, `models/a1200/a1200.glb` in the repo's root, a ZX Spectrum,
`models/spectrum/spectrum.glb`, an Atari XL, an Atari ST, `models/atarist/atarist.glb`, and an IBM PS/2, `models/ps2_55sx` with the keyboard
`models/modelm` (`settings::Keyboard`). It does not follow the machine that runs.

- **The setup picker** (2026-12-27, only seen in a test's screenshots) opens with Change setup in the settings, or with Change
  monitor for the monitors, further away, their screens off. It takes
  the place of the room, real or drawn: `Ui::setup` is what it shows, `Room::void` (`xr/void.rs`) where that is.
  They have their real sizes there, and go around flat on a box, seen as if leaning over a desk, under lights of their own
  (`void_vertex` and `stand_vertex` in `scene.wgsl`, `Renderer::draw_void`).
  Its buttons are the top of the UI's target, on a panel of their own. OK sets the keyboard or the monitor, Back leaves it. A demo plays on.
- `the_setup_picker_shows_a_thing_and_takes_it` in `tests/desktop/setup.rs` (ignored) saves pictures of it to `MINIMARC_SHOTS`.

- **A monitor stands on a desktop** (built 2026-12-29, only seen in the desktop window): any object with a `top` in `objects.py`
  is one. `Thing::on` is the desktop, and the monitor's place comes from that one's, so they move together. It starts there, unless
  it was put elsewhere, and lands there when let go over it. In mixed reality, where nothing falls, it snaps on from `TOP_REACH`,
  and the scene's place follows (`Room::follow_desktop`).
- `keys::a1200_key` has the key of each for amiberry. The keypad's two brackets do nothing: amiberry has them on F14 and
  F15, which its libretro keyboard callback does not pass on. The caps lock's LED does not light up.
- **The grip carries it alone**, in the dark room too, upright, and it falls as the mouse does. Once anything is
  carried, nothing goes along with the monitor. Its `Thing::pose` is where the scene would be for the keyboard to start
  where it is; `None` until something is moved. Its place is kept in `<data>/keyboard.json`, in mixed reality.
- Carrying it costs nothing. Its light and its
  shadow stay behind until it lies still: then `Scene::bake` runs again on half of the cores, in a thread
  (`Model::place`).
- Another one needs a `Keyboard`, an entry in `models/objects.py` and its keys (`scene::keys`).
- `computers` in `models/objects.py` is which of them a thing comes with: the 1541 with the C64, the mouse with the C64 and
  the Amiga. What is in a drive that is not there is not there either, and is back with it.
- **To check in the headset:** whether the display misses frames while it bakes, and how long that takes.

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

With `XR_FB_passthrough` only the monitor and the keyboard are drawn, in the real room; without it, or with
the Mixed Reality setting off, the dark room is.

- The grip picks the monitor up by the ray, or by hand when close. It stays upright and
  turns with the hand. While held, the stick turns it and moves it nearer or further.
  Clicking the stick puts it in front of you again.
- `panel.rs` has `Pose` and `Grab`. `Room::place` is where the scene is; it starts at
  the head, and everything in `scene.rs` is relative to it.
- The space is STAGE, meant to stay put when the view is reset; LOCAL moves.
- `Scene::new(true)` bakes those alone, in a made up light (`real_light`);
  `MIXED_GAIN` is how strongly the screen lights its frame.
- Seen in screenshots: passthrough, the monitor and picker, a C64 demo at 72/72 fps with
  the GPU at 34%, the controller's ray. **To check in the headset:** the grab, the stick,
  resetting the view.
- Not there yet: real things in front do not hide the monitor, and it does not snap to tables.

### The phone (built 2026-12-23, only seen in the desktop window)

The UI is on the screen of a phone, as large as a large iPhone (78x163 mm), which
starts in the desk's top drawer (`drawer` in `objects.py`, `Room::start_drawer`, 2027-01-01), and left of the keyboard in mixed
reality and the hall, which have no drawers. It took
the place of a tablet, whose model (`models/tablet.blend`) is no longer used.

- `models/phone.blend`, written to `phone.bin` by `export.py` as the first 1084 was: no textures, the material's viewport colour goes into the vertices. The origin is the middle of the
  screen, which has to be `PHONE_SCREEN`. `pack_objects.py` lays it on its back: the screen faces +Y (`SCREEN_UP`). The glass has an opening there: it would flicker against the hole.
- The text has the same size on the desktop as in the headset (`UI_POINT`).
- The grip takes it into the hand as it does a floppy, and it falls when it is let go (2027-01-01, only tried in the desktop window's tests).
- Clicking the stick puts it back where it starts. Its place is kept in `<data>/phone.json`.
- In a shut drawer its hole is closed and nothing touches its screen, but the layer stays (`Room::screens`). Tracked hands do not grip, nor
  open a drawer: with them alone it cannot be taken out.
- The UI's layer is under the room, seen through a hole, as the picture is, so that the monitor can hide it.
  `Room::screens` has the two in order.
- Its light is worked out when it moves (`scene::light_alone`), without bounces, and with one shade for all of it (`Scene::shade`).
- **The UI stays in the navigator** (`Ui::one_page`): there is no emulator page to scroll to, and a picked demo
  leaves the list as it is. Below it is always
  one row of the key bar: disk, stop, reset, pause, warp, previous, next and back a folder. The keys of its other
  row are on the C64; the mouse buttons and the input lock of an Amiga or ST are nowhere.
- The keyboard goes to what was clicked last, the monitor or the phone (`Ui::emulator_keys`). Escape gives it back to
  the phone; there Escape and Back go back a folder.
- A drag on the monitor no longer plays the next release: that is in the key bar.
- **To check in the headset:** the size of the text and of the key bar, how it sits in the hand, what carrying it
  and the picker always being drawn cost.

### The mouse (built 2026-12-23, only seen in the desktop window)

An Amiga's tank mouse, `models/a1352/a1352.glb` in the repo's root, starts on the table to the right of the keyboard.

- **The trigger slides it** on the level it is at, and the emulator's mouse with it (`VrApp::slide_mouse`), whatever the
  machine. It goes as far as the hand would carry it, not to where the ray meets the table: that point runs away when
  the ray is flat. In the dark room it stops at the table's edge. `MOUSE_COUNTS` is its speed.
- **The stick moves the pointer too** while the trigger slides it, but not the mouse on the table (`MOUSE_STICK_COUNTS`, 2026-12-30).
- **The hand goes to it** while it slides, and back after (`hands::Grip::Mouse`, 2026-12-27), and there is no beam then. The
  fingers are bent for their tips to be on the buttons and the sides, whatever their lengths (`hands::curl`).
  `a_hand_goes_to_the_mouse_and_back` in `tests/desktop/controls.rs` saves pictures of it. Only seen with `Mesh::plain`.
- **A and B are its buttons**, left and right, on the controller that slides or carries it; X and Y on the left one. B and Y
  are not Back then (`Controls::has_mouse`). Tracked hands have no buttons.
- **The grip carries it** as it does the monitor, upright, and in the dark room too. It does not go through the drawn
  table (`scene::keep_above`), and falls when it is let go.
- It goes along with the monitor until anything is carried (`Thing::pose`). Clicking the stick puts it back. Its place is
  kept in `<data>/mouse.json`, in mixed reality.
- It is lit as the phone is, when it moves.
- **To check in the headset:** the speed, how steady it is, and what sliding it costs.

### The 1541, and drop zones (built 2026-12-25, only seen in a test's screenshots)

`models/1541` stands right of the monitor, behind the mouse, and is carried upright with the grip. Not in Mixed Reality.

- **A drop zone** (`zone.rs`, `zone` in `models/objects.py`) is where an object takes those of another model:
  carried within `reach` of it, the thing snaps to the zone's place and turn (`Room::drop_zone`). Let go there it stays. Any object can have one.
- **With a `lock`** it then slides in and the latch, a node of the model, turns shut (`Slot`). In there it goes along
  with its owner (`Thing::inside`) and cannot be gripped. The trigger on the latch (`Control::Latch`) opens it and
  slides the thing back out to where it snapped, to be taken; it falls when its owner is carried away. An empty latch just turns, and a shut one takes nothing.
- The drive takes a made 5.25" floppy, label last. Its red light is off (`DARK` in `pack_objects.py`).
- **The A1200 takes a 3.5" floppy** in its own drive, from the right, shutter first. Its latch is the
  eject button (`Button_Eject`), which does not turn; the box is the corner of the case around it, also from above.
- **The Amiga 1010** (`models/a1010`, 2026-12-31, only seen in a test's screenshot) stands where the 1541 does, with the A1200, and takes a 3.5" floppy
  as that does. It is DF1: (`unit` of the zone): shut on a floppy it starts nothing, but the running release and those started later have that disk
  in their second drive until it is ejected (`Player::second`, amiberry's own `amiberry_set_floppy`). Its light is off.
- **A floppy has two sides** (`flip` of the zone, how thick the disk is): it snaps with the face up that is nearest
  to up as it is held (`Zone::flipped`), and goes in so.
- **Shut on a floppy, the release on it starts** (`VrApp::insert_disk`) with the disk image that is on the side up
  (`Medium::image`, `Player::side`), if it has that many. When it is the release that is running, only the disk is
  changed. Opening the latch stops nothing.
- Not done: the red light, tracked hands (they do not grip), keeping what is in it.
- **To check in the headset:** that `reach` (6 cm, from the floppy's middle) is right, that the latch and the
  A1200's small eject button are easy to hit, how turning a floppy over feels, and that a release of two disks
  starts from its back.

### The Local folder (places since 2026-12-30)

A place in the room is a directory, and putting a thing somewhere moves its files there (`places.rs`):

    layout.toml                       how books and magazines look, by patterns (see Documents)
    BookCase/x.pdf                    books on the shelves
    BookCase/<holder>/                a magazine holder, with a `container.toml` and its magazines
    BookCase/<group>/<holder>/        the same, next to the others of its group; also games, and boxes in Shelf
    BookCase/<game>/                  the box of a game, if its `container.toml` has a `type` (see Game boxes)
    Shelf/<box>/                      a disk box, with a `container.toml` and its floppies
    Desk/, Desk/Drawer1..3/           what lies there: floppies, PDFs and comics. Drawer1 is the top one
    NightStand/, NightStand/Drawer1..3/
    Wall/                             the posters

- **The directory says where a thing is, and the saved place where on it.** Without a saved place, or with one that is on another place, it gets a free
  spot (`Room::settle`). When there is none it is on the desk, with a warning in the log, and its file stays.
- **What is about a file moves with it** (`places::move_to`): all with its basename that are neither documents nor disk images. When another document or
  image of that basename stays, it gets a copy. When the name is taken, the second `x.pdf` is `x (2).pdf`.
- The directory of a holder or a box stays where it is when that is carried; only its place in the room is saved.
- At the party and in Mixed Reality no file moves from one of these places to another.
- A floppy put in a drive gets its files where the drive stands, unless it is from a box.
- `scripts/migrate-local.py` makes this of a folder with `Books` and `Disks`, from before. `sync-local.sh` deletes nothing on the headset: remove those two
  there by hand, and note that a file that was moved in VR gets a second copy at its old place.

### Made media (built 2026-12-25, only seen in a test's screenshot)

`made.rs` makes a cassette, a floppy or a cartridge of `models/media` while the app runs:
`Made::new(kind, color, font, lines)` gives the colour of the plastic and the label's picture, the text drawn with
`ab_glyph`, and `Made::object` the thing itself. `Renderer::add` draws it: the model's own textures, `Uniforms::tint`
on its `Shell`, and the label's indices with the picture.

**Create** in the picker's long-press menu (in VR only) downloads the release at once (`Floppies::create`) and puts its
floppies on the desk, each size in a stack of its own (`Kind::stack`): a file for each in `Local/Desk` (`disks::save`), with a `.toml` that has the
release, `id` and which `disk` of how many `disks` it is. `made::comes_on` has what a system's come on: 3.5" for the Amiga, Atari ST and MS-DOS, a
cassette for the Spectrum, else 5.25"; a C64 one has two images, as a `.dd64`. A release without disk images, or with files that its override changes or picks, is one
floppy with the whole download. They are there with every computer. Nothing takes a cassette yet, nor a floppy of the Atari XL's.
Those of a release share colours and handwriting (one of `models/media/fonts` that has all of its letters, `hand`), and have their number on the
label. Create once more puts them back where they started, and makes those that were destroyed. Destroying one that Create made deletes its files; the
user's own are there again at the next start. At most 320 things are made, floppies, holders, boxes and documents together (`SPARE`). Not done: a clear
cassette, its window. The `disks/` directory of before 2026-12-28, with a directory for each release, is no longer read.

**Import** in the picker (Android only) puts what is picked in `Local/.import`, and `import.rs` makes floppies of the disk images there and in
archives, on the desk like those of Create. Title, group and number come from the file name: "Project-X (Team 17) A", "Cadaver (1990)(Image
Works)(Disk 1 of 2)", "game_1b". A last letter or digit without brackets before it is a disk only if there are others like it. Importing a disk again
brings it back, and one of the same game joins that. Files without disk images go to the Local folder, as on the phone.

**A floppy** (`disks.rs`) is a disk image with all files of its basename, and nothing groups floppies:

    game.adf                            also .dms, .d64, .dd64, .g64, .st, .msa, .stx, .atr and .dsk: the type says which system it is for
    eod.dd64                            both sides of a C64 floppy: two D64 images of the same size, one after the other
    game.jpg                            its label, also .png; a white margin is cut off and the rest fills the label
    game.toml                           `[release]` with `title`, `group`, `platforms`..., and `[floppy]` with how it looks, all optional

- **The label counts each side of a C64 floppy as a disk** (`Disk::numbers`), as demos do when they ask for one: "#1+2", "#3+4", and "#5" for a
  last one with one side. The files are numbered by floppy.
- `release_io::c64::prepare` splits a `.dd64` for VICE, so demarc plays one too. `disks::index` is which disk of the emulator a side is.
- **The disks of a game find each other by name** when one is put in a drive (`disks::game_images`), wherever they are: `game1` and `game2`, or
  `(Disk 1 of 2)`, alike but for the number. The emulator gets copies of them all (the `disks` meta), so that putting in another one of them changes the
  disk; any other floppy starts its own release. So "Turrican1" and "Turrican2" are taken for one game, but "Turrican" and "Turrican 2" are not.

### The bookcase (built 2026-12-28, only seen in pictures from the test)

The Local folder's `BookCase` directory fills the bookcase (`documents/library.rs` for the holders and the looks, `shelf.rs` for the places,
`xr/library.rs` for the things). The PDFs right in it stand on the shelves, spine out, after the holders, and each directory in it is a magazine
holder (`models/magholder`), which is there without any too.

A comic, `.cbz` or `.cbr`, goes wherever a `.pdf` does.

- **A `container.toml` in its directory** says how a holder looks:

  ```toml
  label = "Zzap! 1986"      # the directory's name without
  text_direction = "down"   # from top to bottom, the default; "across" has each word on a line
  color = "#a02020"         # one of `made::PLASTICS` without
  ```
- **A directory with only directories in it is a group** (`library::directories`): those are holders, side by side where the group's name comes. Groups can be
  in groups. When its last holder goes in the bin the group is deleted.
- **Holders** are placed by name from the left, on the fourth shelf, then those below and the top one last, eight a shelf: 40 of them. What gets no place is left out, with a warning in the log.
- **Books** go on the top shelf first, then on those below, and boxes, of games or for disks, on the lowest first, then on those above.
- **The grip takes a holder** into the hand. It can stand on the desk, where it is at the next start too; let go elsewhere, or aimed at the
  bookcase, it goes to its own place there, which is kept free.
- **In the bookcase it is `Shell_Far` with stand-ins** for its magazines. Its PDFs are opened when it is first taken, with covers of 512 pixels,
  each in place of a stand-in when it is ready. Taken out, a magazine gets sharp covers from its `Reader`.
- **In the hand and on the desk its low end is to the right**, and the covers face the user: the first magazine is the nearest, with its spine
  at the tall end, not at the low one as `models/magholder/README.md` has it (`shelf::stand`).
- **The stick goes through a holder** that is pointed at, as through a disk box, also while the trigger is held on a magazine. The one it gets to comes
  up by half its height (`Room::raise`), and goes down when the hand points outside the holder (`Room::points_in`). The grip takes it. A notch of the
  desktop window's wheel is one magazine (`Hand::notches`).
- **The grip takes a magazine out** of a holder on the desk or in the other hand, pointed at over the holder's side. It goes in when it is let go over a
  holder, or aimed at one, also in the bookcase. They stand by file name, 2 before 10, and close up. A holder takes any
  number: when they are thicker than its 71 mm together, all get thinner by the same part, and one that is taken out has its own thickness again.
- **What is let go shuts and folds first**, where it was let go, and then goes into the holder, to its shelf or onto the desk (`Paper::is_closing`).
- **The file moves when its thing is let go**: to the holder's directory, to `BookCase` or to the place where it lies. Let go anywhere else the thing goes
  back and nothing moves.
- In the rec room too. Not in Mixed Reality and not at the party, where the bookcase is not. What is on the desk is there.
- The ignored test `a_magazine_goes_from_its_holder...` saves pictures in `$MINIMARC_SHOTS`. It moves files in `$MINIMARC_LOCAL`: give it a copy.
- **To check in the headset:** how the holder lies in the hand (`HOLDER_*` in `hands.rs`), whether a magazine of 5 mm is easy to point at, how
  long a holder of 400 MB takes to open, and the frame time while one is carried.

### Dialogs (built 2027-01-01, only seen in pictures from the tests)

What is asked in the room is not on the phone: a black panel in the air, turned to the eyes as it opens. Create and Change are over the
spot or the thing, "Empty Trash?" is over the bin. The phone keeps the picker, all of the settings and Connect.

- `pages/dialog.rs` and `pages/create.rs` have what is in them (`VrPages::in_room`; one at a time), drawn with an egui context of its own. `xr/dialog.rs`
  has the panel: a layer behind a hole in the scene, as the terminal's window (`Renderer::panes`), as high as what is in it.
- It looks as large from any distance. Rays from the eyes to all over it find what would hide it, as the desk does over the bin, and it then
  comes closer and gets as much smaller (`Room::place_dialog`). It does not follow the head afterwards.
- The trigger or a fingertip presses it. B, Escape, No and Cancel close it. A click in a field brings the system's keyboard, and the keys are
  the field's until the phone or the monitor is clicked (`VrPages::is_typing`).
- **To check in the headset:** the size of the text, that B closes it, the system's keyboard, and a fingertip on it.

### Making and changing boxes and holders (built 2026-12-29, only seen in pictures from the test)

**A (X) with the beam on a free place of the desk opens the create dialog** there (`pages/create.rs`, `Room::create`; see *Dialogs*): what to make, a box for 3.5"
or 5.25" floppies or a magazine holder, its colour, the label's type (blank, or ruled with a bar down its left side or along its top), the
label's colour, its text, for a holder its direction, and its font (`library::FONTS`: the UI's, or one of `made::HANDS`). **On a box or a holder**, or a magazine in one, the same dialog
has what that is, with What greyed out. Not while the mouse or the joystick is in the hand, and not in Mixed Reality or at the party.

- Create makes a directory named after the text in `Local/Shelf` or `Local/BookCase` (`library::create`) with a `container.toml`, and the thing
  stands on the desk, at the free place nearest to where the beam was. It needs a free place on the shelves too, where it goes back to.
- Change rewrites the `container.toml` (`library::write`; its comments are lost) and gives the thing a new colour and label
  (`Renderer::restyle`). The directory keeps its name.
- **On a floppy or a tape** (2026-12-31), also one in an open box, the dialog changes that: its colour, but a 5.25" one is always black, and its
  label, with a line for each. What differs from before goes in `[floppy]` of its `.toml` (`disks::restyle`): `color`, `label`, `label_type`,
  `label_color` and `font`. The other disks of its game stay as they are. A label that was changed goes before a picture. This works in Mixed Reality and at the party too.
- `container.toml` has `label`, `color`, `label_type` ("blank", "vertical", "horizontal"), `label_color`, `font`, for a holder `text_direction` ("down", "across"), and for a box `size`, "3.5" or
  "5.25", which goes before what is in it.
- A box has a colour now: `Base` and `Lid` are tinted in its pack (`TINTED_IN` in `pack_objects.py`); without one it is the model's own.
- The ignored test `a_on_the_desk_makes_a_box...` saves pictures in `$MINIMARC_SHOTS`.
- **To check in the headset:** that A is not pressed by accident, and typing the text.

### Disk boxes (built 2026-12-28, only seen in pictures from the test)

Boxes for 3.5" floppies (`models/diskbox35`) and 5.25" ones (`models/diskbox525`) stand on the shelf over the desk (`models/shelf`, `BOX_SHELF` in `plan.py`, `shelf::on_wall`), ten from
the left with their fronts to the room, and the rest in the bookcase after the magazine holders. They work as the holders do, and a box is aimed
at the shelf it stands on to go back (`shelf::target`). The shelf is 0.38 deep, for a box of 5.25" floppies; books and holders do not go there. `disks.rs` has the files,
`shelf.rs` the slots and what a ray hits, `DiskBox` in `xr/library.rs` the rest:

    Local/Shelf/<box>/                  a box, also without anything in it
    Local/Shelf/<box>/game.adf          its floppies, with their other files

- `container.toml` in a box's directory gives the `label` and the rest that the create dialog writes. Without a colour it is the model's own.
- They are there with every computer. A box is for 40 3.5" floppies or 100 5.25" ones (`shelf::BoxModel`): the size that most in its directory
  have, 3.5" when it is empty. Those of the other size are left out, with a warning in the log.
- **The trigger opens a box** that is on the desk or in the other hand, and on the open lid shuts it. It shuts by itself on its way to its shelf. Nothing
  in a shut box can be pointed at.
- **The trigger on a floppy goes to that one**: all before it lean forward. While it is held the stick goes on from there, up to the back
  (`BROWSE_SPEED`), and the grip takes the floppy that is shown. Let go, the box stays open at that place.
- **The stick does that without the trigger too** on an open box that is pointed at (`Controls::cycles`). The grip then takes the
  floppy that is shown until the hand points outside the box (`Room::points_in`, with `CYCLE_TURN` around where it last was pushed).
- **A floppy that is added goes in the gap**, before the one that is shown (`Room::move_to_gap`), and one that goes back by itself to its own
  place. At the next start they are by name again.
- Let go on the desk a floppy's files go to `Local/Desk`, and over an open box to that. Let go in the air, or out of a drive, it goes back to its box.
- **A floppy's files do not move while it runs**, as one of its game's disks, or is in a drive, as the emulator has its files by their paths (`Room::moves`). It is done
  after that. If the app is killed first, they are where they were at the next start.
- The floppies are made when the box is first taken; until all are there the model's stand-ins are drawn. Of the things whose light is old only `LIT_AT_ONCE` are lit
  again in a frame: all 37 cost 6 ms on the desktop.
- The lid is `Lid_Clear` in the pack, drawn last with `smoke_fragment`.
- The ignored test `a_box_of_c64_disks...` does so for the 5.25" one, and `a_disk_box_is_opened...` saves pictures in `$MINIMARC_SHOTS` and prints the time of a frame with a box in the hand.
- **To check in the headset:** how the box lies in the hand, the stick's speed, whether the label can be read on the shelf, the frame time with a full
  box in the hand, and that its floppies take a few frames to be lit anew does not show.

### The notice board (built 2027-01-01, only seen in pictures from the test)

A cork board in a frame of light birch (`models/corkboard`) on the wall behind the desk, under the shelf and between its brackets.
It is an object that is not carried, as the waste bin, and there in the drawn room only. It starts with two notes that the trigger works (`note::Click`, `Control::Note`): "Settings" opens a dialog with the settings
(`pages/settings.rs`: the phone's rows without Hide AI, Autoplay, Location, Change monitor, Change setup, Connect and Update databases; drag to scroll), and "Import" the file
picker, as in the phone's list. In the desktop window Import only says that it needs the headset.

- **`Room::add_note(xr, text, click)`** puts a yellow post-it on it at any time, at the first free of 28 places from the upper left
  (`note::place`), each a little askew. The text is wrapped and as large as fits (`note::picture`); too much of it, or a full board, is an error.
  `Room::remove` takes one away. They are not kept for the next start.
- **It is drawn as the wall is** (`xr/render/hung.rs`): each vertex has the place in the lightmap, and the screen's light, of the
  wall's triangle behind it, so that lamps and shadows are the wall's. That leaves out relief and highlights, which is why
  the frame's relief is painted in its texture. A note cannot be made to glow yet when pointed at.
- **To check in the headset:** whether the notes can be read from the seat, that Import opens the file picker, and that the settings dialog stays
  before the eyes when Mixed Reality is changed in it.

### Game boxes (built 2027-01-01, only seen in pictures from the test)

A directory in `Local/BookCase` whose `container.toml` has a `type` is the box of a game, which stands on the lowest shelf with room. `documents/art.rs` reads it and
makes its art, `game_box.rs` has its shape, how it opens and where things lie in it, `prop.rs` the 3D models and `xr/game_boxes.rs` the rest:

```toml
type = "book"             # "simple": a flap at its top; "lid": one that comes off; "book": a cover
size = [180, 230, 35]     # its width, height and depth in mm, each from 10 to 600. Required
margins = [20, 20, 20, 20]  # for a lid or a cover: from its left, top, right and bottom to where things lie, in mm. 0 without
color = "#808080"         # the cardboard: its inside, and a front without art
contents = ["manual.pdf", "zork.d64", "coin.glb"]   # only these; without, all there is

[front]
image = "front.jpg"       # a picture in the directory
[back]
pdf = "manual.pdf"        # or a page of a document in it
page = 24                 # from 1, and 1 without
rect = [0, 0, 1, 0.5]     # for both, the part to cut out: left, top, width and height, of 1
[left]                    # or the keys of a book's `[spine]`
text = "ZORK I"
```

- The sides are `front`, `back`, `left`, `right`, `top`, `bottom` and `inside`, of the lid or the cover. One that is left out is as a book's spine: the colour of the
  front at its edge, or for `inside` the cardboard's. The left side is to the room on the shelf. A picture is stretched to its side.
  With a `bg_color` it keeps its shape instead, in the middle on that colour, which shows through where it is transparent, and on the left and right it goes from the top
  down as a text does. All around a box with a lid both are read with the front up.
- What is in it: documents, disk images and props, `.glb` files in metres, of at most 0.5 m and 65,535 corners of triangles. Only their base colour is used.
  A document that is only there for the art is kept out with `contents`.
- **The trigger opens and shuts it** on the desk or in the other hand, also when it is on something in it. It shuts on its way to the shelf. A lid goes under the tray, and a cover, which is the front without the spine, slopes
  from the top of the spine to the table at the left, or is only past upright when something lies there or the box is on others.
- **What is in it is its own for good** (`Thing::home`): its files never move. It can lie on the desk or be in a drive. Let go elsewhere it goes back, also far under the
  desk, and at the next start it is in the box. Nothing else goes in.
- Each thing has its own slot, the largest lowest or furthest back. What is too large is smaller while it is in the box, and documents that are too thick together are thinner.
- The contents are read when it is first taken from the shelf, and it does not open before that is done.
- The ignored tests in `tests/desktop/game_boxes.rs` save pictures in `$MINIMARC_SHOTS`.
- **To check in the headset:** how it lies in the hand, how fast it opens, whether small props are easy to point at, and the frame time with an open box.

### Documents (built 2026-12-27, only seen in pictures from the test)

Every `.pdf` in `Desk`, `NightStand` or a drawer is a thing there (`documents.rs`, `book.rs`), and those in the bookcase are the same once taken: a box with
the first page on it, 0.1 mm thick for each sheet, 0.08 for a magazine's. The pages are not changed, and nothing destroys the files: let go beside the desk
a document goes back to where it was taken.

- **The grip takes it, and the next click lets it go**, as the joystick, and closes it. It shows its cover until a page is turned, or opens where
  it was left since the app started. The other hand's trigger on the right or the left page turns to the next
  or the one before. The hand that has it does that too: its trigger is the next one, its stick to the side either.
  **That stick up or down looks for a page**, up for a later one: a plate over the document has its number, which goes faster the further the stick is
  pushed (`LEAF_SPEED`). Let go, the document opens there at once when the pages are rendered (`Book::jump`).
  Aiming works as with the joystick.
  In the desktop window it is in the middle of the view, as far away as all of it open fits (`Controls::view`, `Book::fit`), until it is aimed.
- **A comic** (`documents/comic.rs`) is a zip or a rar, whatever its extension says, with a picture for each page, by name. Its page is 26 cm high, as
  the pictures do not say, and has the shape of the first one; a picture of another shape is in the middle of a white page. A page of a solid rar is slow, as all before it is unpacked.
- **A magazine** has an edge in place of a spine, and no covers: one with fewer than 100 pages (`MAGAZINE_PAGES`), or with the word
  "magazine" in the PDF's keywords, subject or title. "book" in the keywords makes it a book.
  What is in a holder is one whatever the PDF says, and `magazine = true` or `false` in `layout.toml` goes before all of that. One of 100 pages
  or more needs that to be one outside its holder too.
- **`layout.toml` in the Local folder says how they look** (`library::Looks`), by the names of the files, wherever those are. A pattern is for the whole
  name, in upper or lower case, with `*` for any text and `?` for any letter. All sections for a name count, a later one over an earlier one, key by key.
  All but the pattern is optional (`documents::Look`), and a file whose sections have an error gets none of them, with a warning in the log. A `.toml` beside a PDF, of the same basename, says the same for that one
  without a pattern or a section name (`[cover]`), and goes over all of them:

  ```toml
  [dmz]                     # any name
  pattern = "dmz*pdf"       # or a list
  layout = "Datormagazin"
  magazine = true
  insert_page = 1           # a white page after that many of the file's, for the inside of a cover that it lacks. "1,2" is two of them
  height = 178              # of a page, in mm, from 150 to 300 (450 folded). That of the PDF's page without
  [dmz.cover]               # the outside of the first and the last page
  thickness = 0.25          # of a sheet, in mm. A book's covers come on top of its sheets, 1.2 without; a magazine's are two of them
  glossy = 0.4              # 0 (matte) to 1. 0.3 without, below it the ink gets greyer and the paper duller, to newsprint at 0
  [dmz.pages]
  thickness = 0.08
  glossy = 0.1
  [dmz.spine]               # of a book. Without this it has the colours of the front's edge
  bg_color = "#009bd9"      # the average of that edge without
  text = "The title"        # from the top down. A list of them goes from one end to the other, with the space between
  text_color = "#ffffff"    # black or white without
  text_size = 0.5           # of the spine's width, at most. 0.8 without
  font = "title.ttf"        # seen from the Local folder. The app's own without
  # Or, in place of a text, [x, y, width, height] of parts of the front, from 0 to 1. They go side by side along the
  # spine, as high as it is thick, or smaller for all to fit in its length.
  front_rects = [[0.1, 0.1, 0.8, 0.1]]
  # Or rows of them, under each other. A row is as high as its highest part is on the front, next to the other rows.
  front_rows = [[[0.1, 0.1, 0.4, 0.1], [0.1, 0.2, 0.4, 0.1]], [[0.1, 0.3, 0.4, 0.05]]]
  ```
- **The Datormagazin layout** is a magazine folded once across the middle (`book::Fold`). Closed it shows the front half of its first
  page, with the back half behind; the first turn unfolds it, turns it a quarter and opens it, as a magazine twice as large.
  Let go while it is open it shuts onto its cover, and the upper half folds up and over the lower one (`Book::is_on_cover`).
  The PDF has that first page sideways: pages wider than high are turned to the left (the spine is at the cover's top: in 1990/05
  the cover's address label shows through page 2).
  `layout = "Flat"` is for one that is not folded, where an earlier section says Datormagazin.
- `Book` has three parts, whose vertices are made anew on the CPU while it moves: the pages before and those after, with 6 segments
  each, and the leaf that is turned, with 18. `Book::at` is how many leaves are turned, with the turn itself as its fraction.
- `hayro` renders the pages, 1448 pixels high, in a thread for each open document (`Reader`): what is seen and the turns next to it, about 8, of
  8 MB each and not compressed. One is uploaded in a frame. They go when it is closed. A turn begins when the pages it shows are there (`Book::next`).
- One in the hand gets some light of its own (`READING` in `xr/render/shown.rs`), or it is too dim to read away from the lamp. With the lamp off it is dark. Where one sits to read it is lit by the wall lamp
  instead, in that one's colour (`READING_BY_WALL`, `Renderer::seated`).
- Documents stack on each other and on boxes. They count among the 192 of `SPARE`.
- The ignored tests `a_book_opens...`, `a_magazine_...` and `a_leaflet_...` in `tests/desktop/books.rs` save pictures in `$MINIMARC_SHOTS`, of the PDFs in `$MINIMARC_LOCAL` if that is set.
- **To check in the headset:** how it lies in the hand (`BOOK_TILT` in `hands.rs`), whether the text is sharp enough, and whether a page's upload
  drops a frame. `posters::block` could make them ASTC then.

### The CSDb cartridge (built 2026-12-31, only seen in pictures from the test)

`csdb` in `objects.py` lies on the desk with the C64, whose `zone` is the expansion port. In there it runs the BBS of `crates/bbs` on the monitor (`cartridge.rs`).

- **It goes in from the front**: within 12 cm of a place over the rear of the case it snaps there, and let go it slides down and back into the port,
  through the case. The trigger on the rear of the case ejects it. It comes out at the next start, or when another computer is chosen.
- The BBS has the monitor while no release, picture or terminal does. It keeps its place, and is back when a release is stopped.
- DOWNLOAD makes the floppies that Create does (`VrApp::serve_cartridge`), START plays the release. It has the CSDb of the picker, as `load.rs` leaves it.
- `the_cartridge_starts_the_bbs_and_comes_out_again` in `tests/desktop/cartridge.rs` (ignored) saves pictures in `$MINIMARC_SHOTS`.
- **To check in the headset:** the reach, whether the eject box is in the way of the top row of keys, and whether the text can be read.

### Starting a computer without a release (built 2026-12-31, only seen in pictures from the test)

`power` in `objects.py` is the box of a computer's switch, and the trigger there turns it on (`Player::boot`, `load/boot.rs`) or turns off what runs.

- With a drive of its own (A1200, ST, PS/2) it is the eject button, while there is no disk in it. The C64, the XL and the Spectrum have a box at the switch
  or the power socket. None of them moves.
- `Player::booted`: a disk only goes in the drive (`Player::first`, `RetroCoreDirect::insert_disk`). Off, or with a release running, it starts its release.
- **The A1200** has a 100 MB hard drive, `HardDrives/Amiga.hdf` in the Local folder, made by `release-io/src/hard_drive.rs`. Without an `S` directory on it the
  Amiga waits for a disk, and is started again when one goes in, as `Player::waits` says. Workbench 3.0 was installed on it with its own installer, and boots from it.
- **The C64** starts in BASIC, or in the Retro Replay (`retroreplay` in `objects.py`) that lies beside the CSDb cartridge. Changing it restarts the machine.
  A floppy with a program or an archive is made into a `.d64` for a C64 that is on, in a temp dir, so what the C64 saves there or on a `.dd64` is lost.
- **The others:** the XL starts in BASIC, the Spectrum as a 48K, the PS/2 in DOSBox's menu. The ST needs a minute to give up on an empty drive, as a real one.
- The floppies are written to, also by a Workbench installer that is stopped half way.
- `tests/desktop/power.rs` (ignored) saves pictures in `$MINIMARC_SHOTS`.
- **To check in the headset:** whether the switches are easy to hit, above all the ST's, which is under the edge of its case.

### The terminal (built 2026-12-28, only seen in pictures from the test)

Connect, in the settings on the phone, opens an ssh shell in a window or on the monitor (`ssh.rs`, `terminal.rs`, `pages/ssh.rs`).
On the monitor it takes the demo's place: starting a demo or stop closes it. Disconnect and the end of the shell close either.

- **The window** (`xr/floating.rs`) is 80 cm wide, with 100x30 characters, and a demo plays on beside it. It is a layer of its own, seen through a
  hole in the scene as the phone's is. It starts over the monitor. The grip takes it as the rest; it turns to the head, and the stick
  moves it closer or away. Clicking the stick brings it back. Its place is in `<data>/window.json`.
  The stick scrolls it while it is pointed at; the trigger pulled up it opens the system's keyboard, and down it closes that.
- **With the window open no typed key gets to the emulator**: they are the window's, or the phone's after a click on that. The keyboard in the room
  still plays the emulator, or types in the window when none runs (`VrApp::terminal_room_key`).

- `russh` runs in a thread of its own; `alacritty_terminal` has the screen, which is drawn on the CPU and goes the way of a `Picture`, CRT filter
  included. The font is JetBrains Mono's Nerd Font (`crates/demarc-vr/fonts`), the "Mono" one, whose icons are one cell wide. On the monitor 50x25 characters (`MONITOR`): 80 would have 6 of the headset's pixels each from 80 cm. The border is for the monitor's frame.
- **The app's own key**, the known hosts and the last target are in `<data>/ssh`, `~/.config/demarc/ssh` on the desktop. The key is tried first,
  then the password, which is not kept. An unknown host's fingerprint has to be trusted, and one whose key has changed is refused.
- The keyboard is the terminal's after a click on the monitor, Escape too; a click on the phone takes it back. Shift with Page Up and Down
  scrolls. The keyboard in the room types as a US one, whatever is printed on its keys.
- `a_terminal_on_the_monitor` and `a_terminal_in_a_window_beside_a_demo` in `tests/desktop/terminal.rs` (ignored) need a server in `$MINIMARC_SSH`: an `sshd -D -f` of one's own on 127.0.0.1 will do.
- **To check in the headset:** whether it can be read, Ctrl, AltGr and dead keys on a Bluetooth keyboard, the system's keyboard in the two fields, and
  what happens to the connection when the headset is taken off,
  where the window starts, and what its layer costs.

### 3D audio (built 2026-12-23, not yet heard)

The left and the right channel come out of two speakers beside the screen (`SPEAKER` in `xr/sound.rs`), each heard
from where it is, and fainter from further off: as loud as without it at 0.8 m (`FULL`), at most twice that, and 3 dB less
for twice as far (`FADE`; the 6 dB of open air was too much). A limiter takes the peaks.
A setting, on.

- The `hrtf` crate convolves each with the responses of a measured head, `crates/demarc-vr/models/IRC_1002_C.bin`:
  listener 1002 of IRCAM's Listen database, from mrDIMAS/hrir_sphere_builder. It wants the way from the head to
  the source, with x to the right and -z ahead, as `Pose` has it.
- It runs in the audio callback (`AudioSink::set_filter`), after the ring, so a turn of the head is only as late as
  the output is. `Sound::update` hands it the speakers once a display frame.
- A block is 512 frames, what AAudio's callback asks for, so nothing is added to the latency there. On the desktop
  one takes 0.18 ms.
- Nothing is in the way of the sound, and one's own room does not answer.
- The party's hall does (`xr/reverb.rs`, built 2026-12-28, not yet heard): four echoes and a tail of 2.2 s, added to
  the block after the HRTF. The direct sound is turned down there (`IN_HALL`). All of it was made 6 dB louder on 2026-12-30.
  `TAIL`, `ECHOES` and `FADE` are what to tune by ear.
- **To check in the headset:** that left and right are not swapped, that it stays put when the head turns, the
  level against the picker's silence, and what a block costs (it is in the audio thread, not in `perf:`).

### Hand tracking (built 2026-12-20, not yet tried with hands)

- A setting, off: the system switches to the hands by itself when the controllers lie still.
  `HandPath::bare` is such a hand, ignored when the setting is off. The log says `hand 0 tracked: true` (0 is right).
- The headset also takes a controller held still for a few seconds for one put down, and has no setting for the time. With the setting
  off `follow_detached` keeps it going, as `/user/detached_controller_meta` (2026-12-28). With it on the hands still take over.
- **A hand only touches**, with the tip of its index finger (`poke_ext` of `XR_EXT_hand_interaction`): it taps and
  swipes the phone, and presses the keyboard's keys, one for each hand (`VrApp::touch_things`). There is no ray, pinch or fist,
  so it cannot move anything, nor turn the lamp off or slide the mouse.
- The tip has to go through the surface from the front, and lets go when it is `LIFT` off it or past the edge. It may go
  in as deep as it likes, as nothing stops it.
- **A tap is not a swipe** until the finger has gone 8 mm along the glass, and as much again as it is in (`TIP_SLOP`, `SLANT`):
  nothing stops it, so it drifts. A tap is where the glass was crossed, and is over once the finger comes 8 mm back
  (`RETREAT`): egui wants a click done in 0.4 s. A swipe starts without a jump.
- **The hands are drawn with controllers too** (2026-12-26, whatever the setting): `XR_EXT_hand_tracking_data_source` bends them by
  what the fingers touch, as if there was no controller (`XR_EXT_hand_joints_motion_range`). Without that `hands::idle` does by the
  trigger and the grip, and without a mesh `Mesh::plain` is drawn, as in the desktop window.
  - Around a floppy or the joystick they are bent by `hands::Grip`, from the lengths of the headset's bones, and get there in
    `GRIP_TIME` (`Controls::move_hands`). `a_hand_closes_around_what_is_in_it` in `tests/desktop/controls.rs` saves pictures of it.
  - Looked at with the Quest 3's own mesh in that test. **To check in the headset:** the joints around a controller.
- **The hands are drawn** (`xr/hands.rs`), see-through with a bright outline: the phone covers the real ones in mixed reality,
  and the dark room has none. The shape is the headset's (`XR_FB_hand_tracking_mesh`), bent by the joints of `XR_EXT_hand_tracking`.
  They are in the scene, so what they reach through hides them. A dot shows each index fingertip, on the glass while it touches.
- **To check in the headset:** that taps land, that a swipe scrolls well, and that `LIFT` is right.

### M3: make it look right (built 2026-12-20, not yet seen in the headset)

- **Refresh rate** (`pace.rs`): the fastest multiple of the core's rate up to 120 Hz:
  100 for 50 fps, 120 for 60. Nothing fits 70 Hz DOS, which gets 72 (`NEAR`), with a frame shown twice about
  two times a second: 140 is not offered, and at 144 the GPU falls behind with the picture close. With nothing running
  the last rate stays, as a change can blank the display for a moment. 96 and 100 Hz are only offered to an app that says OpenXR 1.0.63 and has `quest3` in
  `com.oculus.supportedDevices`.
- **Pacing.** When the rate fits within 0.6%, `Pace` steps the core every n-th display frame
  and the audio drift control takes the rest; else the clock does, as on the phone. A C64
  demo at 100 Hz: each step two display frames after the last, in the predicted times.
  The step is done after `xrEndFrame`, for the next frame: done before it, every other frame took
  longer, and 3-6 frames a second were stale in the headset. Now about 1.3 on the desk (`Stale` in
  VrApi's log), and `max gap` is 21 ms where it was 35. `uneven` in the `perf:` lines counts frames
  of the core that were skipped or repeated: none.
  `Device::hurry` sets the thread's priority and the performance levels.
- **Black frame insertion** (a setting, off): every other display frame is black, when the display's rate is an even
  multiple of the core's and at least about 100 Hz. So not for 70 Hz DOS: unmatched, it flickers. `Pace::lit` alternates by the frames handed in, not by the core or the clock, and
  the core only steps for a lit one: when it is short of a frame, or has one too many, a whole pair is repeated or
  skipped. It halves the brightness. The others have a black screen, but the
  glass's dirt and shine are in all of them, so the contrast goes down too.
- **Tears** are seen as diagonal rectangles, as the panels are mounted askew: the compositor's tiles, late, from the
  frame before. Black frames make them plain. `Tear` in VrApi's log counts them, and it was 30 a second with a layer
  that came and went with the black frames and too fine a level drawn; with neither it is under 1.
- **Brighter picture**, always with the black frames' setting, is twice the light from the CRT shader, `GAIN` in `xr/crt.wgsl`.
  Bright lines have no room for that, so there the scanlines and phosphors fade instead of clipping.
  Without the CRT filter it does nothing: white is already as bright as it gets.
  The display's own brightness is not for an app to set: Horizon OS ignores a window's `screenBrightness`.
- **The picture** (`xr/crt.rs`, `xr/crt.wgsl`) is a 3072x2304 swapchain with 5 mip levels, each drawn by
  a shader of its own, not shrunk from the one before: RGB slots on the finest, weak RGB stripes on
  the next, then only scanlines, then an even brightness. The compositor blends between them, so
  the phosphors come out from about 60 cm and are plain at 30.
  - All levels have the same mean brightness (`phosphor`), or it would change with the distance.
  - Only as much of it is used as gives 8 pixels to a frame line (`Crt::size`), so that the third level
    has exactly 2, and can keep the scanlines. At 1.4 m the display has one pixel to a line and they are gone.
  - Levels finer than the eye can see are not drawn (`Panel::halvings`): at 80 cm it is 724x544.
    One level more than that made the compositor tear.
  - The beam is worked out once, at half the finest size (`Crt::beam`), and the two finest levels add the phosphors.
    Done for all pixels of both, it took too long up close: a tear and 3 stale frames a second at 15 cm, now none.
  - To tune: `TRIAD` (6 pixels, 0.75 mm), `STRIPES` and `WHITE` in the shader.
- The UI's layer asks for supersampling, which costs nothing that can be measured.
- `DELAYS` (`app.rs`) has values for the headset, worked out from the
  ring's fill and AAudio's latency, not by ear.
- No cylinder layer: OpenXR only shows its inside, and a tube bulges the other way.

| C64 demo | | GPU |
|---|---|---|
| 100 Hz, 80 cm | no stale frames to speak of | 73% at 456 MHz |
| 100 Hz, 15 cm | same | 80% at 640 MHz |
| 120 Hz, 15 cm | same | 90-93% at 640 MHz |
| 144 Hz, 30 cm | drops to 72 at times | 94% at 640 MHz |

Measured 2026-12-23, head locked on the desk (`headlock`), mixed reality, 1084 and A1200, a C64 demo at 100 Hz:

| | |
|---|---|
| Display frame, main thread | 1.2 ms, of which `Renderer::draw` 0.85 for both eyes |
| Emulated frame, main thread | UI 0.7 ms, the picture 0.4, the light 0.7 (was 1.1) |
| GPU, 60 cm | app 3.1 ms of 10, 54% at 456 MHz |
| GPU, 15 cm | app 3.4 ms, 69% at 456 MHz |
| Picker, 72 Hz | app 2.2 ms, 33% |

- The light is the sum of `add_up` (0.55 ms, with `Vec3A`) and its upload. It is skipped when the screen shows
  what it did, as in the picker, where it ran 50 times a second.
- One command buffer and submit for both eyes saved 0.07 ms, and was left out.
- Nothing is short: no stale frames, and the GPU is two levels below its top clock. The app's own share of the GPU is
  about a third; the rest is the compositor's, with passthrough.

Measured 2026-12-25, head locked, the dark room, 1084 and C64, a C64 demo at 100 Hz with black frames. The app's
GPU time, of 10 ms:

| From the screen | before | after |
|---|---|---|
| 80 cm | 5.7 ms at 492 MHz | 4.7 ms at 545 MHz |
| 30 cm | 8.6 ms at 640 MHz, 94%, 10 stale frames a second | 6.6 ms at 599 MHz, 81%, none |
| 15 cm | 7.0 ms at 640 MHz | 6.1 ms at 545 MHz |

- A stale frame shows a black one twice, or a lit one: that is the flicker when leaning in.
- 30 cm is the worst: the keyboard fills the lower half of both eyes, and nearer the screen hides it.
- It was `shine` in `scene.wgsl`: the C64 alone took about 3.8 ms, most of it there. It added up the 12 patches
  for every pixel (now `Uniforms::picture`), had four `pow` and worked out metal for plastic too.
- What the rest cost there before, by leaving it out, and at least, as the GPU was full: the room 1.3 ms, the
  monitor 0.8, the picture and the UI 0.7 together, the glass nothing. One sample instead of four saved 1.4 ms,
  eyes at the recommended size (`debug.minimarc.eye 1.0`) about 2.6.
- The CPU is at 16-23% of a core for the main thread.

Measured 2026-12-30, plugged in, head locked, the dark room, 1084 and A1200, 30 cm:

| | Display | GPU |
|---|---|---|
| Second Reality, before | 120 Hz | 85% at 640 MHz, so about 100% at the 545 MHz of the battery |
| Second Reality | 72 Hz | 71% at 492 MHz |
| We Were @ (Atari ST, 50 fps) | 100 Hz | 79% at 545 MHz |

Measured 2026-12-27 by leaving things out, head locked, the dark room, the picker at 72 Hz, GPU held at 545 MHz. The app's GPU time:

| | 30 cm | 80 cm |
|---|---|---|
| All, by monitor and keyboard | 5.7-6.8 ms | 4.6-5.2 ms |
| C64, A1200, Atari XL, Spectrum, drawn alone | 4.0, 3.8, 2.9, 2.5 | 1.6, 1.9, 1.35, 1.3 |
| The monitors, drawn alone | 1.9-2.3 | 1.2-1.5 |
| Nothing (in each of those too) | 1.0 | 1.1 |

- It goes by the pixels a thing covers. With the 1084 and the C64 at 30 cm, of 6.6 ms: things 3.3, of which 2.4 is what
  `object_fragment` costs over `plain_fragment`, the room 1.8, all vertices (about 100k triangles) 0.4.
- Textures at half size saved 0.2 ms at 30 cm, about the noise, and 42% of the memory bandwidth. Anisotropy 1 saved nothing.
  A 4096 colour and a 2048 normal map were 28 MB on the GPU, whatever the pack's size; the app had 513 MB of GL memory. Since then the packs have half that size.
- `Renderer::load_textures` also loads things that are not `there`, such as the 1050 beside a C64.
- Two versions of the shader for things (2026-12-28, 1702 and C64, else as above). `App` of VrApi, and what `ovrgpuprofiler` has for a pixel, the compositor's too:

| | 30 cm | instructions a pixel | 80 cm |
|---|---|---|---|
| Before | 7.3 ms | 129 | 5.6-5.8 ms |
| `object_fragment`, looks the same | 6.1 ms | 87 | 5.7 ms |
| `cheap_fragment` | 4.8 ms | 43 | 5.2 ms |

  - The light's directions are turned to the normal map's axes per vertex, metal and paper have pipelines of their own, and the
    tone curve and the dither share a root. Half precision (`half` in `scene.wgsl`) is 0.24 ms of it.
  - The cheap one has no normal map and no highlights. It is on for a Quest 2 (`is_cheap`, by the GPU's name), or with
    the Shader setting; `debug.minimarc.cheap 1` (0 for off) and `MINIMARC_CHEAP=1` on the desktop go before that. Not tried on a Quest 2.
- Pages inside a document have `page_fragment`, without highlights, as has all of one in a holder or the bookcase. The outside of
  the others has highlights (`paper_fragment`). Neither reads the normal map, which is flat for paper. What is in a hand is
  drawn first. The time these save is not measured.
- The settings have the eyes' resolution, MSAA, the shader and the refresh rate, all changed while running (`Renderer::update_quality`).
  The resolution's row shows the GPU's time and clock (`XR_META_performance_metrics`). The clock follows the load, so only
  times at the same clock compare: `setprop debug.oculus.gpuLevel 4` before launch holds it.
- Not measured: textures at 80 cm, mixed reality, a running demo, the eyes' size.

**To check in the headset:** that a scroller is smooth and the raster does not shimmer, how
the phosphors look when leaning in, that the mip levels blend (no visible step), lip sync.

### M4: usable as an app (built 2026-12-20, partly checked on the headset)

- **Mixed Reality** (a setting, on) chooses between the real room and the dark one, while running:
  `Room::update_mixed` bakes the other scene, and pauses the passthrough layer for the dark room.
- **Room Brightness** (a setting, 100%) scales the room's light on the casing, the dirt and the shine in
  mixed reality (`Renderer::set_light`). The picture stays as it is. Measuring the light with a
  passthrough camera was tried and dropped: it follows what the head is turned to, not the room. The Quest has
  no light sensor for apps, and its runtime no light estimation that we found.
- **The place is remembered** in `<data>/monitor.json`, saved when it is let go
  or brought back with the stick. It is in STAGE coordinates, so a boundary drawn anew moves it. More than
  5 m from the head it is ignored, and clicking the stick always brings it back. Spatial anchors
  (`XR_FB_spatial_entity`) are the way if STAGE turns out not to last.
- **Text entry:** a tap on the search box opens the system keyboard (`oculus.software.overlay_keyboard` in
  the manifest). `KeyboardView` is the text field it needs, and passes what is typed to `Input::typed`
  over JNI. Sent as key events of the window, as the phone's keyboard does it, nothing arrived, probably because the keyboard
  has the focus, and Android drops keys for a window without it.
  Meta documents this for Unity only. If it does not work, draw a keyboard in egui.
- **`WebActivity`** starts in a task of its own with the `2D` category, which is how Meta has a
  panel over an immersive app. The file picker and Import still start as on the phone.
  Once the picker closes the headset shows the last panel, like the browser, so `MiniActivity.comeToFront` starts the app again.
- **Hidden, the demo stands still** and is silent: without a session the core is not stepped, the audio
  stream is closed and there is no `PlaybackService` (`R.bool.immersive`). The phone and the 2D panel play on.
- The settings page scrolls: it had more rows than fit.

Seen over adb, with injected touches: both rooms and switching between them both ways, the settings page
scrolling, and the keyboard opening with `KeyboardView` as its target (the session goes to `VISIBLE`).

**To check in the headset:**

- that the web page opens as a panel, its Run and Open buttons work, and the app has the focus after it;
- that the file picker and Import open at all, and that the result comes back. If not, start them from a
  small activity in a task of its own, as for `WebActivity`;
- that taking the headset off and the Meta button's Home stop the sound, and that it comes back in sync;
- that the place survives a restart of the app and of the headset;
- switching Mixed Reality while a demo runs.

### M5: optional

- Several screens at once, as demarc's grid. The cores have CPU to spare, but
  Android loads each core in place, so two C64s would share globals.
- Horizon Store: own listing and review, the bundled C64 ROMs and GPL cores to
  clear first. Sideloading needs none of it.

### Order

M2 to M4 are to be confirmed in the headset before M5. Each one ends with a check in
the headset; adb cannot judge judder, shimmer or comfort.

## Sources

- [Refresh rates](https://developers.meta.com/horizon/documentation/native/android/mobile-display-refresh-rate/)
- [Native manifest](https://developers.meta.com/horizon/documentation/native/android/mobile-native-manifest/)
- [OS and SDK versions](https://developers.meta.com/vr/documentation/android-apps/min-os-versions/)
- [Passthrough](https://developers.meta.com/horizon/documentation/native/android/mobile-passthrough)
- [Hybrid apps](https://developers.meta.com/horizon/documentation/spatial-sdk/hybrid-apps-overview)
- [Keyboard overlay](https://developers.meta.com/horizon/documentation/native/android/mobile-keyboard-overlay/) (archived)
- [Panel sizing](https://developers.meta.com/horizon/documentation/android-apps/panel-sizing)
