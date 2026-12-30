"""Shared dimensions, in mm, and the texture atlas. X right, Y back, Z up; the
origin is on the table under the middle. The front is -Y."""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 2048
W, D, H = 480.0, 110.0, 150.0
FOOT = 4.0
HW, HD = W / 2, D / 2
SPEAKER = (168.0, 76.0)  # |x| and z of each speaker's middle
# A speaker's profile from its middle outwards: radius, and how far it stands out of the front.
CONE = ((0, 3.0), (30, 3.6), (54, 4.5), (56, 6.5), (60, 6.5), (63, 4.0), (63, 0))
CONE_SEG = 40
PANEL = (-114.0, 114.0)  # the black middle of the front
DOORS = ((-109.0, -3.0), (3.0, 109.0))  # x of each cassette door
DOOR_Z, DOOR_OUT = (18.0, 84.0), 3.0
DIAL_Z = (98.0, 134.0)
KEYS = [(g + 2 + i * 15.6, g + 2 + i * 15.6 + 13.6) for g in (-102.0, 6.0) for i in range(6)]  # x of each
KEY_Y, KEY_UP = (-52.0, -36.0), 6.0
KNOB = (17.0, 9.0, 24, 30.0, 104.0)  # radius, how far out of the right side, segments, y, z
HANDLE = (204.0, 30.0, 40.0, 12.0, 9.0)  # |x| of the uprights, y, how high over the top, width, depth
# The aerial: its foot on the top, the way it points, and each tube's radius and length.
AERIAL = ((212.0, 44.0), (-math.sin(math.radians(34)), 0.0, math.cos(math.radians(34))),
          ((3.0, 165.0), (2.3, 155.0), (1.6, 145.0)))
AERIAL_SEG = 8

# mm per texel
DENSITY = {"hi": 0.2, "mid": 0.3, "lo": 0.6, "flat": 2.0}
FLAT = (12.0, 12.0)  # one colour all over: UVs go to its middle
FLATS = ("black", "chrome", "key", "rec", "red")

AXES = {"x": (1, 2), "y": (0, 2), "z": (0, 1)}  # the two axes a face is laid out along
MIRRORED = ("x-", "y+", "z-")  # faces whose first axis runs to the left for whoever looks at them

# name, box, bevel, {face: part of the atlas}. Faces left out are not made.
BLOCKS = [("Body", (-HW, HW, -HD, HD, FOOT, H), 5.0,
           {"y-": "front", "y+": "back", "z+": "top", "z-": "under", "x-": "left", "x+": "right"})]
for i, (x0, x1) in enumerate(DOORS):
    BLOCKS.append((f"Door_{i + 1}", (x0, x1, -HD - DOOR_OUT, -HD, *DOOR_Z), 1.0,
                   {"y-": f"door_{i + 1}", "x-": "black", "x+": "black", "z-": "black", "z+": "black"}))
for i, (x0, x1) in enumerate(KEYS):
    c = "rec" if i == 11 else "key"
    BLOCKS.append((f"Key_{i + 1}", (x0, x1, *KEY_Y, H, H + KEY_UP), 1.0, {"z+": c, "x-": c, "x+": c, "y-": c, "y+": c}))
hx, hy, hz, hw, hd = HANDLE
side = {f: "black" for f in ("x-", "x+", "y-", "y+")}
for n, s in (("L", -1), ("R", 1)):
    BLOCKS.append((f"Handle_{n}", (s * hx - hw / 2, s * hx + hw / 2, hy - hd / 2, hy + hd / 2, H, H + hz), 2.0, side))
BLOCKS.append(("Handle_Bar", (-hx - hw / 2, hx + hw / 2, hy - hd / 2, hy + hd / 2, H + hz, H + hz + hw), 3.0,
               {f: "black" for f in ("x-", "x+", "y-", "y+", "z-", "z+")}))
for n, sx, sy in (("1", -1, -1), ("2", 1, -1), ("3", -1, 1), ("4", 1, 1)):
    x, y = sx * (HW - 30), sy * (HD - 16)
    BLOCKS.append((f"Foot_{n}", (x - 12, x + 12, y - 7, y + 7, 0, FOOT), 0.8, side))


def cone_arc():
    """Length along the speaker's profile up to each point."""
    s = [0.0]
    for (r0, h0), (r1, h1) in zip(CONE, CONE[1:]):
        s.append(s[-1] + math.hypot(r1 - r0, h1 - h0))
    return s


def faces():
    out = {}
    for _, box, _, parts in BLOCKS:
        for f, part in parts.items():
            if part not in FLATS:
                i, j = AXES[f[0]]
                c = "hi" if part in ("front", "top") or part.startswith("door") else "lo" if part == "under" else "mid"
                out[part] = (box[2 * i + 1] - box[2 * i], box[2 * j + 1] - box[2 * j], c)
    for f in FLATS:
        out[f] = (*FLAT, "flat")
    r = cone_arc()[-1]
    out["speaker"] = (2 * r + 2, 2 * r + 2, "hi")  # both speakers
    out["knob"] = (2 * KNOB[0] + 2 * KNOB[1] + 2, 2 * KNOB[0] + 2 * KNOB[1] + 2, "mid")
    return out


_cache = []


def pack():
    if not _cache:
        _cache.append(atlas.pack(faces(), DENSITY, (), SIZE))
    return _cache[0]


if __name__ == "__main__":
    rects, s = pack()
    used = sum(r.size()[0] * r.size()[1] for r in rects.values())
    print("scale %.3f, %d rects, fill %.0f%%" % (s, len(rects), 100 * used / SIZE ** 2))
    for k, r in rects.items():
        print(k, r.size(), round(r.mpp, 3))
