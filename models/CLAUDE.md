# Models

Blender models for the VR room, built by script and exported as `.glb`. Two
kinds of work happen here: changing or adding models, and drawing them in
demarc-vr (`crates/demarc-vr/src/`). Read the part that is yours, and
`docs/LEARNINGS.md` first, as always: it has entries on modelling from photos,
Blender bakes and cloth.

| Directory | What | In minimarc today |
|---|---|---|
| `c64`, `a1200`, `1084`, `a1352`, `tac2`, `boombox` | computers, monitor, mouse, joystick, cassette player | in `packs/`, the last left out for now; the `a1200`'s `zone` in `objects.py` takes a 3.5" floppy |
| `1702`, `1950`, `sc1224` | Commodore 1702 and 1950, Atari SC1224: monitors after the pattern of the `1084` | in `packs/`; alternatives in the settings' monitor slot |
| `desk`, `lamp`, `bed`, `window`, `bookcase` | the room's furniture, the window and the street | in `room.pack`; the desk's three drawers slide (`DRAWERS` in `plan.py`) |
| `nightstand` | a lacquered 1980s nightstand, 590 x 440 x 600, beside the bed's head: `Drawer_1`-`Drawer_3` slide | in `room.pack`; the trigger opens and shuts a drawer |
| `shelf` | the pine shelf on the window wall over the desk, 1.20 by 0.38, under `Poster_05` | in `room.pack`; disk boxes stand on it (`BOX_SHELF` in `plan.py`) |
| `walllamp`, `windowlight` | the lamp on the wall by the bed, the orange lamp that hangs in the window and lights the bookcase | in `room.pack`; the trigger switches them |
| `nightlight` | a mushroom night light | left out of the room |
| `chair` | a reading chair (a Jetson) | left out of the room; one sits to read on the bed's edge (`READ_SEAT` and `READ_HIT` in `room/plan.py`) |
| `books` | four books that can be moved | left out for now |
| `1541` | disk drive: `Latch` turns, `Led_Power` and `Led_Drive` glow, `Disk_Slot` and `Disk` are where a disk is | in `packs/`; its `zone` in `objects.py` takes a floppy |
| `atari1050` | Atari 1050 disk drive, with the nodes of the `1541` | in `packs/`, there with the `atari800xl`; its `zone` takes a floppy |
| `a1010` | Amiga 1010 external 3.5" drive, 155 x 203 x 70: `Button_Eject` presses, `Led_Drive` glows, `Disk_Slot` and `Disk` are where a disk is | in `packs/`, there with the `a1200`, where the 1541 stands; its `zone` takes a 3.5" floppy |
| `media` | cassette, 5.25" and 3.5" floppy, C64 cartridge: base models with `Shell` (tinted), `Label` (own material, UVs 0..1) and `Fixed` nodes | in `packs/`, made at runtime by `made.rs`; the CSDb and Retro Replay cartridges are objects, `csdb` and `retroreplay`, with their `label` in `objects.py`, and goes in the `zone` of the `c64` |
| `diskbox35`, `diskbox525` | boxes for 40 3.5" and 100 5.25" floppies: `Base` and `Lid` are tinted (`TINTED_IN` in `pack_objects.py`), `Lid` turns and is blended, `Slot_First` and `Slot_Last` are where real disks stand, `Standin` is drawn in their place when shut, a prefix of it for fewer | in `packs/`, sizes in `shelf.rs` |
| `magholder` | magazine holder for 13 A4 magazines: `Shell` (tinted, slots as holes) or `Shell_Far` (36 triangles, slots painted), `Label` on the tall end, `Standin` and `Slot_First`, `Slot_Last` as the disk boxes | in `packs/`, one for each directory of the Local folder's `Books` (`xr/library.rs`) |
| `rq2102` | Panasonic RQ-2102 cassette recorder: `Lid` turns, six `Key_*` press, `Volume`, `Handle`, `Tape_Slot` is where the `media` cassette lies; the door's pane is the blended `window` and left out of the pack | in `packs/`, there with the `spectrum`; its `zone` takes a cassette, which turns with the door (`hinge`) |
| `spectrum` | ZX Spectrum 48K, 40 `Key_*` under `Keyboard` | in `packs/` |
| `atari800xl` | Atari 800XL, 57 `Key_*` under `Keyboard` and five under `Console`, `LED_Power`, `Power_Switch` turns | in `packs/`; the settings' "Atari XL" |
| `atarist` | Atari 1040STF, British keys: 85 `Key_*` under `Keyboard` and `Key_F1`-`Key_F10` under `Function`, `LED_Power`, `LED_Floppy`, `Button_Eject` and `Drive_Flap` at the drive in its right side | in `packs/`; the settings' "Atari ST", there for Atari ST releases; its `zone` in `objects.py` takes a 3.5" floppy |
| `ps2_55sx` | IBM PS/2 Model 55 SX, 406 x 397 x 102: `Power_Switch` turns, `Button_Eject`, `LED_Power`, `LED_Disk`, `Disk_Slot` and `Disk` at the 3.5" drive in its front; the top is flat at 101 mm for a monitor | in `packs/`, there with the `modelm`; its `top` in `objects.py` is where the monitor stands, its `zone` takes a 3.5" floppy |
| `modelm` | IBM Model M (1391401, US, 101 keys): `Key_*` under `Keyboard`, each with its own tilt on the curved bed, `LED_Num`, `LED_Caps`, `LED_Scroll` | in `packs/`; the settings' "IBM PS/2" |
| `dice` | six RPG dice of a 16 mm set, `D4` to `D20`, numbers in the textures; `dice.blend` has them cut in (`High`) | not in `packs/`: `props/d4.glb` .. `d20.glb`, one die each, go in a game's box in the Local folder (`prop.rs`) |
| `trashcan` | a red sheet steel waste bin, 300 high and 270 across, one node `TrashCan` | in `packs/`, under the desk at `TRASH` in `plan.py`; not carried, its `bin` in `objects.py` is what things are thrown in (`Room::throw_away`) |
| `corkboard` | a cork notice board in a light birch frame, 800 x 500 x 16, one node `CorkBoard` | in `packs/`, on the wall behind the desk at `CORKBOARD` in `plan.py`; not carried, its `notes` in `objects.py` is the cork that post-it notes go on (`Room::add_note`), and it is lit as the wall behind it (`hung.rs`) |
| `packs` | what can be moved, one file a model, written by `pack_objects.py` | read by `pack.rs`; an asset of the APK, embedded on the desktop |
| `objects.py` | what stands in the room and is not baked: boxes, places, how each is carried | `objects.json`, embedded by `objects.rs` |
| `room` | shell, posters, and the assembled `room.glb` with lightmaps | `room.pack`, read by `room.rs` |
| `party`, `bigscreen` | another room, a demo party's hall at night, and its screen; all of the hall is made by `party/build_party.py`, lightmap layout included | `party/party.pack`, written by `party/pack_party.py` and read by `room.rs`, and `packs/bigscreen.pack`; the settings' Location chooses it, see `party/README.md` |
| `recroom` | a third room, a 1980s basement rec room of 7.6 x 5.2 m: its shell, `plan.py`, and the assembled `recroom.glb` with four grey lightmaps (`build_recroom.py`, the bake of `room/build_room.py`) | `recroom/recroom.pack`, written by `recroom/pack_recroom.py` and read by `room.rs`: the settings' Location "Rec room", through the standard room's door; see `recroom/README.md` |
| `sofa`, `rectables`, `recchair`, `gameshelf`, `tv27`, `reclamps`, `painting` | the rec room's furniture: a corduroy sofa, four walnut-stained tables in one file, a pine chair, a games shelf, a 26" Grundig television with a `Screen`, four lamps and a framed painting with its lamp, each lamp with a `*_Glow` | baked into `recroom/recroom.glb` with `desk`, `lamp` and `bookcase` |

Each directory has a README with its nodes, sizes and how to pose or press
things. `room/README.md` has the lightmap formula, `room/SHELL.md` the shell.

## Rules for every model

- **Built by script, never by hand.** `build.sh` runs `build_<name>.py` and
  `make_textures.py` and writes `<name>.blend` and `<name>.glb`. Sizes are in
  `layout.py`. A change goes into the scripts; a `.blend` edited by hand is
  lost at the next build. `models/c64` is the pattern to copy; `atlas.py` packs a
  texture atlas of faces in mm (`boombox` and `books` show how).
- Metres, real size. Blender Z up, exported Y up (the exporter's default).
- Nodes may be moved and turned, **never scaled**. Parts that move are their
  own nodes with the origin on their pivot.
- One opaque textured material per model if minimarc is to read it (see below):
  square power-of-two base colour (sRGB), normal, and occlusion-roughness-
  metallic with baked occlusion in R. Triangulate before export, or the
  exporter cannot write tangents.
- `verify.py` asserts the triangle budget, the size and whatever can break
  unseen (keys colliding, parts below the table). Run it after every build:
  `blender -b --python-exit-code 1 -P verify.py`.
- `render.py` renders the re-imported `.glb`, so what is judged is what ships.
  Look at the render; compare with a reference photo side by side.
- Headless only: `blender -b -t 5 ...`, one Cycles job at a time per agent.
  Reference photos go in the scratchpad, not the repo; name the sources in
  the README.
- Set `sys.dont_write_bytecode = True` before importing `layout.py` in Blender,
  or it leaves a `__pycache__`.

## Rebuilding: `make.py`

`./make.py` builds what has changed and what depends on it: models, shell, room with its lightmaps, party, packs and
`objects.json`. `./make.py room.pack` does one step and what it needs, `-v` shows the tools' output. It goes by the
files' content, remembered in `.make.json`, and bakes the room only when geometry or light changed, else `nobake`.

- A model that reads files outside its directory needs a line in `READS` in it (`atlas.py` and `plan.py` are found).
- After building a part by hand, `./make.py --touch <step>` records it, or it is built again.
- It does not run `verify.py` or `render.py`.

## Changing the room

`room/plan.py` is the one place that says where things are: the room's box,
each part's origin and the box it must stay in, the window's opening, the
poster slots, the seat. Room coordinates are Blender's: X right, Y to the
window wall, Z up, origin in the middle of the floor.

- **A part's look or shape:** edit its scripts, `./build.sh` and `verify.py`
  in its directory, then rebuild the room.
- **Moving or resizing a part:** change `plan.py`, then rebuild every part
  that reads it (each `verify.py` checks its box against the plan), then the
  room. The shell cuts the window's hole and hangs the posters from the plan.
- **Baked or not:** bake what never moves and is always there. What can be carried, swapped or left out is an object.
- **A new prop that stays in the room** (a shelf):
  a new directory after the pattern, an entry in `plan.py`, and a line in
  `PARTS` in `room/build_room.py`. It then gets lightmap UVs and baked light
  with the rest. Keep the whole room under the 42,000 triangles that
  `room/verify.py` allows, or raise that on purpose.
- **A new prop that the user can move** (as the C64 and the 1084): put it in
  `PROPS` in `build_room.py` instead. It shows in `room.blend` and the Cycles
  renders but is left out of `room.glb` and throws no shadow in the lightmaps.
  `books` is the example of several in one file, each node where it starts in the room.
- **Posters:** pictures go in `room/posters/`; `./build_shell.sh posters` and
  then `./build.sh nobake` in `room/`. No geometry or lightmap changes. Slots
  are `POSTERS` in `plan.py`; adding or moving one needs the full shell build.
- **A drawer:** a node `Drawer_*` under a root that is in `DRAWERS` in `plan.py`, with its origin on its front, sliding along
  `DRAWER_WAY`. `build_room.py` bakes its inside with it alone pulled out and the rest with all shut; `pack_room.py` writes its
  vertices, its way and its front's box as `shapes.drawers`, which `Renderer::slide_drawers` and `Room::hit_control` read.
- **Light:** the lights are made in `build_room.py` (`Light_Lamp`,
  `Light_Street`, `Light_Read`, `Light_Night`, `Light_Screen`), each with a grey lightmap of its
  own and its colour in `LIGHT_COLORS` in `plan.py`. A node that glows with its light goes in `GLOWS`. The lamp's and the street lantern's places
  come from `lamp/README.md` and `window/README.md`; if the lamp is posed
  differently or the lantern moved, update `BULB` and `BULB_AIM` in `plan.py`, and `LANTERN`.

Rebuilding the room, in `room/`:

    ./build.sh nobake      # seconds: room.blend and room.glb, lightmaps untouched
    python3 pack_room.py   # 15 seconds, after any of the others: room.pack, which minimarc embeds
                           # (uv run --no-project --with astc-encoder-py --with numpy --with pillow python pack_room.py)
    ./build.sh             # 32 minutes, 15 with THREADS=40 (default 12): with the four lightmaps at 2048, 256 samples
    ./build.sh size=1024 samples=24    # 8 minutes: a trial bake, noisy but shows mistakes
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 8 -P render.py -- out.png seat realtime    # as an engine draws it, seconds
    blender -b -t 8 -P render.py -- out.png seat             # Cycles with the lights, 2 minutes

`nobake` is enough when only textures changed and the part's `.glb` has its
vertices as before (the boombox's build does not always, see `docs/LEARNINGS.md`).
Anything that moves geometry or light needs the full bake, as the lightmap's UVs are laid out anew. Try with
the trial bake first. `LIGHT_MAX` is in `build_room.py` and `render.py` and in
the README's formula; change all three together.

## Drawing it in minimarc

The room is `room/room.pack`, see `docs/QUEST.md`. A material that is new in it needs a line in
`MATERIALS` in `pack_room.py`. Its header has the room's boxes, the desk and the lamp (`BLOCKS`, `BULB`, `LAMP_RODS`
and, for what things are put down on, `RESTS` in `plan.py`), which `room::SHAPES` reads: after a change there, run `pack_room.py`.

What can be moved is in `packs/`, one file a model, written from the `.glb`s by `pack_objects.py` (run it as `pack_room.py`,
with the same packages, after a model's build). `MODELS` in it has the files. What it takes from a `.glb`:

- The primitives whose material has a base colour texture; others (glass,
  the lamp's `bulb`, the 1084's screen) are skipped.
- **One set of textures per file**: base colour, normal and occlusion of the
  first textured material are used for all of it. PNG only, no KTX2.
  Normals over 2048 are halved, then everything is packed at half its size.
- `POSITION`, `NORMAL`, `TEXCOORD_0` and `TANGENT`. `TEXCOORD_1` is ignored.
- A material's `emissiveFactor` becomes the vertices' own glow.
  A node named `LED_*` is packed as it is when on (`extras.emissive_on`, if it has that), and `Renderer::light_leds` switches it.
- The metallic texture is read once per triangle, at its middle: a vertex is metal if all of its triangles are,
  and then mirrors (`shine` in `scene.wgsl`). So metal needs faces of its own,
  and what is printed on it stays metal in the texture, or it is dark in spots.
- Node names survive as `Mesh::parts`, with each node's place and turn, which
  is how keys are found (`Key_*`) and moved.
- The nodes `Shell` and `Shell_Far` take a colour at runtime: the fourth number of its normals is 1, which `scene.wgsl` reads.
- A material named `*_label` has its picture made at runtime: its textures are left out, and its nodes
  (`Label*`) are packed last, as `Mesh::label` draws from the first of them to the end.

An object's `zone` is where it takes those of another model, which snap to it when carried near (`zone.rs`); its
`lock` is how they slide in and which node is the latch. Places are in the object's own axes.
`power` is the box of a computer's switch, the same as the lock's `hit` where the eject button is that.
`switch` is the node that moves with it, off as it is in the file, and how it is turned when on.

To add an object: its `.glb` in `MODELS`, an entry in `objects.py` (run both), and its name in `FILES` in
`pack.rs`. With `blocks`, boxes inside its surface, it throws shadows and bounces light (`trace` and `blocked`
only know boxes). Without them it is lit by the screen and the lamp without shadows. `hits` is what a ray takes it by.
Those with the same `slot` are alternatives, chosen in the settings (`Monitor::id`, `Keyboard::id`).
`computers` has the keyboards it is there with, if not all.
With a `top`, a flat box, a monitor can stand on it and moves with it; the setup picker shows it with its keyboard.
What is in `LEFT_OUT` in `objects.py` is not in the room; take it out of `FILES` too, or the app still carries it.

**Coordinates.** minimarc's scene has the viewer's eyes at the origin, Y up,
the screen at -Z. A point of the room in Blender's axes (x, y, z) is in a
`.glb` (x, z, -y), and in the scene

    (x - 0.75, z - 1.17, 0.56 - y)

which puts `plan.SEAT` at the origin, the desk top at `DESK` (-0.45) and the
picture's middle at `SCREEN_CENTER` plus 1 mm in Y.

**Light.** minimarc lights each vertex by the screen, baked at launch
(`Scene::bake`), so a large face needs vertices inside it: `pack_room.py` adds
those. The room's own light is in the lightmaps, with `TEXCOORD_1`, and what can
be moved is lit by the desk lamp alone, `BULB` in `plan.py`. The lightmap has a light in each channel (`LIGHTS` in `pack_room.py`).

The room has not been on a headset.
