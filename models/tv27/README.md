# tv27: a 26" colour television

A Grundig Super Color 8236 (1981/82): a table set with a 66 cm in-line tube
(A66-540X), cable tuner and station search, in the version with the
silver-metallic front. It stands on a TV stand in the rec room.

| | |
|---|---|
| Size | 760 x 520 x 450 mm (w, h, d), as published |
| Triangles | 3,120: `TV` 2,226, `Screen` 864, `LED_Power` 30 |
| Nodes | `TV` (case, mask, controls, back) with `Screen` and `LED_Power` |
| Materials | `tv27`, `tv27_Led` (the same textures, `extras.emissive_on`), `Screen` (plain, drawn by the app) |
| Textures | 2048: base colour, normal, occlusion-roughness-metallic |

The origin is on what it stands on, under the middle of its footprint; the front
faces -Y. Nothing is scaled and nothing moves.

**The picture** is 518 x 390 mm, its middle at x -66, z 268 mm (Blender's axes,
from the origin), with corners of 20 mm radius. `Screen` is a 24 x 18 grid on the
tube's face, a sphere of 1.05 m radius: its middle is 8.5 mm behind the front of
the mask (y -216.5 mm), its corners 60 mm behind it. UVs run 0..1 over the
rectangle. The glass outside the picture, the dark band and the silver lip are
in `TV`; from the front in, at y -225: the mask's opening 596 x 464, a silver lip
4 mm wide and deep, a dark ledge to 6 mm, then the band slopes to the glass, 540 x 408.

Right of the tube: a black panel (channel window, four keys, mains button, the
lamp `LED_Power`), the speaker's slats at a pitch of 12.5 mm (in the normal map)
and a dark strip with the name. The wrap is dark walnut foil, the back a
brown-grey panel with a hood over the tube's neck. It stands on a set-in plinth, 26 mm.

## Build

    ./build.sh [workdir]                 # two minutes: bakes, textures, tv27.glb and tv27.blend
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png sofa [on] [grey] [w=960]

`build_tv27.py geo` builds the mesh and bakes, for every texel, its place, its
normal, what it is made of, the occlusion and the normal map; `make_textures.py`
paints from those, so a legend or a slot is placed in mm and needs no UVs.
Views of `render.py`: `front sofa side back rear controls top`; `sofa` is a seat
2.1 m in front with the eye 0.5 m over the set's base.

## What is known and what is guessed

Sources: radiomuseum.org, "Super Color 8236" (`grundig_super_color_8236.html`):
the size, the year, the tube, the two finishes, and two small catalogue pictures,
one from nearly straight ahead (silver front) and one in colour from a little
above. The front's layout is read off the first at 2 mm a pixel, with the
model's outline drawn over it.

- **No side or back photo was found.** The depth of the wrap (319 of the 450 mm), the hood's
  shape, the rear panel, its slots, sockets and label are guesses after sets of the kind.
- The catalogue names the finishes "brown-metallic with a silver-metallic front"
  and "... with a mocha front". The top looks grained in the picture; the walnut
  foil here is what the room asked for, not what the catalogue says.
- What is on the black panel is not readable in the pictures beyond a light mark
  at its left and a dot at its right: the window, keys and button are guesses.
- The picture's size is the tube's nominal one; the tube's radius is a guess.
