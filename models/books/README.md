# Four computer books for realtime VR

- Amiga Hardware Reference Manual, revised and updated (Addison-Wesley, 1989)
- Amiga System Programmer's Guide (Abacus, 1988)
- Step-by-Step Programming Commodore 64, omnibus edition (Dorling Kindersley, 1984)
- Commodore 64 Programmer's Reference Guide (Commodore, 1982)

`books.glb` has all four with one set of PNG textures; `books.blend` is the source scene.

| | |
|---|---|
| Triangles | 292: 44 a paperback, 160 the hardback |
| Meshes / materials | 4 / 1 opaque |
| Textures | 2048 base color and occlusion-roughness-metallic, a flat 16 normal |
| Texel size | front covers and spines 0.26 mm |
| Units | metres, real size |

## Nodes

`Book_Hardware`, `Book_System`, `Book_Step` and `Book_Reference`, each where it
starts in the room (`layout.poses()`, from `../room/plan.py`): the first three
upright on the bookcase's fourth shelf, spines to the room, and the last on
the desk. They can be moved, so they are among `PROPS` in
`../room/build_room.py` and not in `room.glb`; minimarc has them from `../packs/books.pack`.

A book's own frame has it lying on its back cover: X across with the spine at
-X, Y up the page, Z through it, and the origin in the middle of the back
cover. In glTF that is Y through it and -Z up the page.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png fronts|backs|spines|pile

Sizes are in `layout.py`. The front covers are the scans in `covers/`, cut to
the book's shape; the spines, the backs and the paper are drawn by
`make_textures.py`, as no scan has them: the titles are right, the lettering
and the blurbs are not. The first printing of the Reference Guide was spiral
bound; here it is glued.

## References

The cover pages of the scans at archive.org:
`commodore-amiga-hardware-reference-manual-2nd`,
`abacus-amiga-system-programmers-guide`,
`commodore-64-step-by-step-programming-c64-book-1-and-2-omnibus-edition` and
`Commodore_64_Programmers_Reference_Guide_1983_Commodore`.
`renders/scan_comparison.jpg` has them over the model.
