# The room's shell and posters

`shell.glb` (PNG textures) and `shell.blend`: walls with wallpaper, pine floor,
ceiling, skirting and ceiling moulding, a closed oak veneer door with white
casing, a light
switch, three sockets, a paper globe lamp, a rag rug and ten posters.
Positions come from `plan.py`, other sizes from `shell_layout.py`.

| | |
|---|---|
| Triangles | shell 2,226 (walls 630, floor 240, ceiling 240, trim 634, door 122, lamp 272, rug 88); posters 80-96 each, 956 in all |
| Vertices | about 3,100 |
| Materials | `wallpaper`, `floor`, `paint`, `posters` |
| Textures | wallpaper and floor: tiling 1024 base colour + normal; paint: 2048 base colour, normal, occlusion-roughness-metallic; posters: 4096 base colour |
| Light grid | walls, floor and ceiling in 0.3 m cells (0.4 m beside the window and door), the door 0.37 x 0.33 m, the rug 0.35 x 0.28 m |

## Nodes

    Shell
    ├── Walls           wallpaper; holes for the window and the door
    ├── Floor
    ├── Ceiling
    ├── Trim            skirting, moulding, door casing, frame, sill, hinges, switch, sockets
    ├── Door            origin on the hinge axis; turn about Y (glTF) by 0 to -90 degrees to open
    ├── Ceiling_Lamp    origin where the cord meets the ceiling
    ├── Rug             origin at its middle on the floor, turned 4 degrees
    └── Poster_01 .. Poster_11, without 04 (the bookcase is there)

The window wall has only the bare hole of `plan.WINDOW`. Behind the door is a
dark panel in the plane of the wall, and the door leaf is 15 mm thick, so that
nothing leaves the room's box.

A poster's node sits at its slot's middle on the wall. Its X is the sheet's
width, Z (glTF Y) its height, and -Y (glTF +Z) points into the room. A positive
tilt in `plan.POSTERS` turns it anticlockwise as seen from the room. Pins and
tape are part of each poster's mesh.

## Textures

- Wallpaper: one 53 cm length per repeat, with the seam in the normal map.
  UVs run round the room in metres / 0.53.
- Floor: eight 12 cm pine boards, 0.96 x 1.92 m per repeat, boards along Y
  (glTF Z).
- Paint atlas: regions in `shell_layout.REGIONS`. The ceiling repeats a 0.6 m
  tile, skirting, moulding and casing repeat a strip. Occlusion is baked for
  the door, sockets, switch, lamp and rug, and painted for the strips.
- Posters: `posters.py` gives each slot a share of the atlas in proportion to
  its size (1633 px per metre), with a 16 px gutter. `posters.json` has each
  slot's node, wall, centre, size, tilt, UV rectangle and picture, and the
  places of the tape and the four pin heads. To swap a poster at run time, draw
  into its `px` rectangle.

## Rebuilding

    ./build_shell.sh                # all of it, about a minute
    ./build_shell.sh posters        # after changing posters/ only
    blender -b --python-exit-code 1 -P verify_shell.py
    blender -b -t 5 -P render_shell.py -- renders/shell_ seat,door,bed

`python3 posters.py <dir>` reads the pictures from another directory.

## References

Wikimedia Commons: "Väv, Trasmatta.jpg" and "Väv, Trasmatta varpeffekt rak
mönsterrapport.jpg" (rag rugs on lacquered pine boards), "Schuko plug and
socket annotated.png", "Steckdose in Wandmontage.jpg", "Dörrhandtag---Ystad-2015.jpg",
"Sveaplans gymn door.jpg" (veneer door, lever handle), "70's wallpaper.jpg"
(palette and the nested diamond), "Linoleum 003.jpg" and "Geometric linoleum
flooring.jpg" (not chosen); Flickr: "Typiskt pojkrum".
