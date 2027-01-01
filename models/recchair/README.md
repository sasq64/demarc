# recchair

A plain chair of lacquered pine from around 1980, for the rec room: four at the
game table and one at the desk. Not the reading chair in `../chair`.

    uv run --no-project --with pillow --with numpy ./build.sh    # a minute: recchair.blend, recchair.glb
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|side|back|joint|ortho [s=0.6] [grey] [nonormal]

One node, `Chair`, never scaled, with its origin on the floor under the middle
of its footprint. The sitter looks to +Y (Blender's axes), the back is at -Y.
One material, `RecChair`, with three textures at 1024. About 1,300 triangles.

| | mm |
|---|---|
| over all | 430 wide, 453 deep, 855 high |
| seat | top at 450, 24 thick, 426 by 405, 6 proud of the front legs |
| legs | 34 across, 48 from the side; the back posts narrow to 30 from 470 up, their back face upright |
| seat frame | 65 by 20, under the seat, down to 361 |
| stretchers | 28 by 20, 150 over the floor: one a side and one across between them |
| back | three slats, 60 by 15, tops at 840, 755 and 670, bowed back 9 at the middle |

Everything above the seat is behind the posts' front faces, and the seat with
its frame is under 450, so it goes under a table's apron as far as the posts.

## How it is made

Every part is a board in `layout.py`, as in `../desk`, and the pine is the
desk's: `make_textures.py` runs the desk's painter over these boards. A board is
laid out as a straight box for its UVs and then shaped: the posts are narrowed
(`post_front`), the slats bowed (`bow`), each after the edge loops in `CUTS`.
The painter scuffs side faces below 90 mm, which here are the feet.

## Sources

The type, not one model: the proportions, the seat frame and the stretchers
from a true side photo and a front photo of a Furusnickarn chair, the ladder
back, the board seat and the narrowing posts from a pair of 1970s pine chairs.
Both are auctionet.com listings (items 5368382 and 4566025). Against the side
photo, taken as 810 high, the depth and the legs' places agree within 10 mm;
that chair is lower, has a padded seat and one wide back board, and its legs are
about 55 from the side. Neither chair has a raked back: the posts are upright.
