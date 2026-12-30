"""Shared dimensions, in mm, the texture atlas, and where each book is in the
room. A book's own frame has it lying on its back cover: X across with the
spine at -X, Y up the page, Z through it; the origin is the middle of the back
cover."""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
sys.path.insert(0, os.path.join(HERE, "..", "room"))
import atlas
import plan

SIZE = 2048
# node, cover, width, height, thickness, binding
BOOKS = (
    ("Book_Hardware", "amiga_hardware", 187.0, 240.0, 20.0, "paper"),
    ("Book_System", "amiga_system", 155.0, 212.0, 26.0, "paper"),
    ("Book_Step", "c64_step", 190.0, 238.0, 13.0, "hard"),
    ("Book_Reference", "c64_reference", 133.0, 216.0, 25.0, "paper"),
)
BOARD, OVERHANG = 2.5, 3.0  # a hardback's covers, and how far they pass the pages
BEVEL = 0.5
ON_DESK = "Book_Reference"
SPINE_IN = 0.015  # the spines stand this far inside the shelf's edge
GAP = 0.001

# mm per texel
DENSITY = {"front": 0.25, "spine": 0.25, "back": 0.4, "pages": 0.4, "flat": 2.0}

AXES = {"x": (1, 2), "y": (0, 2), "z": (0, 1)}  # the two axes a face is laid out along
MIRRORED = ("x-", "y+", "z-")  # faces whose first axis runs to the left for whoever looks at them


def pieces(book):
    """(box, {face: part of the atlas}) for each block of a book. Faces left out are not made."""
    _, _, w, h, t, binding = book
    x0, x1, y0, y1 = -w / 2, w / 2, -h / 2, h / 2
    if binding == "paper":
        return [((x0, x1, y0, y1, 0, t), {"z+": "front", "z-": "back", "x-": "spine", "x+": "fore", "y+": "head", "y-": "tail"})]
    b, o = BOARD, OVERHANG
    return [
        ((x0, x1, y0, y1, t - b, t), {"z+": "front", "z-": "inside", "x+": "cloth", "y+": "cloth", "y-": "cloth"}),
        ((x0, x1, y0, y1, 0, b), {"z-": "back", "z+": "inside", "x+": "cloth", "y+": "cloth", "y-": "cloth"}),
        ((x0, x0 + b, y0, y1, b, t - b), {"x-": "spine", "y+": "cloth", "y-": "cloth"}),
        ((x0 + b, x1 - o, y0 + o, y1 - o, b, t - b), {"x+": "fore", "y+": "head", "y-": "tail"}),
    ]


CLASS = {"front": "front", "back": "back", "spine": "spine", "fore": "pages", "head": "pages", "tail": "pages"}
FLAT = (12.0, 12.0)  # one colour all over: UVs go to its middle


def faces():
    out = {}
    for book in BOOKS:
        for box, parts in pieces(book):
            for f, part in parts.items():
                i, j = AXES[f[0]]
                size = (box[2 * i + 1] - box[2 * i], box[2 * j + 1] - box[2 * j])
                out[book[0], part] = (*size, CLASS[part]) if part in CLASS else (*FLAT, "flat")
    return out


_cache = []


def pack():
    if not _cache:
        _cache.append(atlas.pack(faces(), DENSITY, (), SIZE))
    return _cache[0]


def poses():
    """name -> (place in the room in metres, matrix rows) of each book."""
    out = {}
    (bx, by, _), _, box = plan.BOOKCASE
    y = by + box[3] - 0.018 - GAP  # inside the board at +Y
    for name, _, w, h, t, _ in BOOKS:
        w, h, t = w / 1000, h / 1000, t / 1000
        if name == ON_DESK:
            (x, yy, z), turn = plan.DESK_BOOK
            c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
            out[name] = ((x, yy, z), ((c, -s, 0), (s, c, 0), (0, 0, 1)))
            continue
        # Upright, the spine to +X and the front cover to +Y.
        y -= t
        out[name] = ((bx + box[1] - 0.008 - SPINE_IN - w / 2, y, plan.BOOK_SHELF + h / 2), ((-1, 0, 0), (0, 0, 1), (0, 1, 0)))
        y -= GAP
    return out


if __name__ == "__main__":
    rects, s = pack()
    used = sum(r.size()[0] * r.size()[1] for r in rects.values())
    print("scale %.3f, %d rects, fill %.0f%%" % (s, len(rects), 100 * used / SIZE ** 2))
    for k, v in poses().items():
        print(k, [round(c, 4) for c in v[0]])
