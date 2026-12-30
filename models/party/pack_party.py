#!/usr/bin/env python3
"""Write party.pack, which minimarc draws: party.glb as `../room/pack_room.py` writes a room, in the scene's
coordinates as seen from the tower, with its textures as ASTC. Needs numpy, Pillow and astc-encoder-py.

What differs from a room: each node is a surface whose indices count from its own first vertex, as there are more
than 65,536; there is one lightmap, the wash and the screens together, whose alpha is the root of the big screen's
light out of `big`; and the header has the boxes of every seat, the tower's as `shapes` and the others in `seats`."""

import os
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from PIL import Image

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]
import plan as P
from pack import Data, Glb, encode, linear, write

LIGHT_MAX = 4.0  # as in build_party.py
# The nodes in the order they are drawn, near ones first and what glows last.
NODES = ("Tower", "Tables", "Gear", "Chairs", "Structure", "Floor", "Walls", "Roof", "Glow")
# Each material's block size: 4 is a byte a texel, 8 a quarter of that.
MATERIALS = {"desk": 4, "gear": 4, "floor": 8, "brick": 8, "roof": 8, "glow": 4}
UNLIT = ("glow",)
GREY, DARK, BLACK = (0.3, 0.3, 0.3), (0.03, 0.03, 0.03), (0.02, 0.02, 0.025)

# The exits with their signs, as build_party.py has them, which are pointed at to leave: x0, x1, y0, y1, z0, z1.
EXITS = [(x - 0.15, x + 0.15, y - 1, y + 1, 0, 2.75) for x in P.HALL[:2] for y in (-19.25, 8.25)]
EXITS += [(x - 1, x + 1, P.HALL[2], P.HALL[2] + 0.15, 0, 2.75) for x in (-8.0, 8.0)]

glb = Glb(os.path.join(HERE, "party.glb"))
doc, array, image = glb.doc, glb.array, glb.image
MOVE = np.array(P.scene(0, 0, 0))

lights = {k: linear(np.asarray(Image.open(os.path.join(HERE, "textures", f"party_light_{k}.png")).convert("RGB")) / 255) for k in ("wash", "screens", "big")}
big = lights["big"] @ (0.2126, 0.7152, 0.0722)
BIG = float(np.percentile(big, 99.9))
light = np.dstack([np.minimum(lights["wash"] + lights["screens"], 1), np.sqrt(np.minimum(big / BIG, 1))])


def picture(name):
    m = next(m for m in doc["materials"] if m["name"] == name)
    color = linear(image(m["pbrMetallicRoughness"]["baseColorTexture"]) / 255)
    size, open_ = len(color), np.ones(color.shape[:2])
    if "occlusionTexture" in m:
        ao = image(m["occlusionTexture"])[..., 0] / 255
        open_ = np.repeat(np.repeat(ao, size // len(ao), 0), size // len(ao), 1)
    return name, MATERIALS[name], np.dstack([color, open_])


with ThreadPoolExecutor(8) as pool:
    encoded = list(pool.map(encode, [picture(name) for name in MATERIALS] + [("light", 4, light)]))

vertices, normals, indices, surfaces, tops = b"", b"", [], [], {}
first = 0
for name in NODES:
    node = next(n for n in doc["nodes"] if n.get("name") == name)
    assert not {"rotation", "scale", "translation"} & set(node)
    (prim,) = doc["meshes"][node["mesh"]]["primitives"]
    material = doc["materials"][prim["material"]]["name"]
    a = prim["attributes"]
    v = np.hstack([array(a["POSITION"]) + MOVE, array(a["NORMAL"]), array(a["TEXCOORD_0"]), array(a["TEXCOORD_1"])])[array(prim["indices"]).ravel()]
    tops[name] = v
    # The exporter gives every corner a vertex of its own.
    v, t = np.unique(np.round(v, 5), axis=0, return_inverse=True)
    assert len(v) < 65536, name
    print(f"{name}: {len(v)} vertices, {len(t) // 3} triangles")
    uv1 = np.round(np.clip(v[:, 8:], 0, 1) * 65535).astype("<u2")
    vertices += np.hstack([np.ascontiguousarray(v[:, [0, 1, 2, 6, 7]], "<f4").view("<u2"), uv1]).tobytes()
    normals += v[:, 3:6].astype("<f4").tobytes()
    surfaces.append({"texture": material, "vertices": [first, first + len(v)], "base": first, "indices": [len(indices), len(indices) + len(t)],
                     "lit": material not in UNLIT, "both_sides": False})
    indices += list(t.ravel())
    first += len(v)


def sky(node, box):
    """The light on a table's top, which what stands there gets from above."""
    v = tops[node]
    on = (v[:, 4] > 0.99) & (np.abs(v[:, 1] - box["max"][1]) < 1e-3)
    on &= (v[:, 0] > box["min"][0] - 1e-3) & (v[:, 0] < box["max"][0] + 1e-3) & (v[:, 2] > box["min"][2] - 1e-3) & (v[:, 2] < box["max"][2] + 1e-3)
    uv = v[on][:, 8:] * len(light)
    assert len(uv), node
    (u0, v0), (u1, v1) = np.floor(uv.min(0)).astype(int), np.ceil(uv.max(0)).astype(int)
    return [round(float(c) * LIGHT_MAX, 4) for c in light[v0:v1, u0:u1, :3].mean((0, 1))]


def shapes(seat, node, desk, blocks, rests):
    scene = lambda x, y, z: P.scene(x, y, z, seat)
    box = lambda x0, x1, y0, y1, z0, z1: {"min": scene(x0, y1, z0), "max": scene(x1, y0, z1)}
    top = box(*desk[:4], desk[4] - 0.028, desk[4])
    return {
        "room": {**box(*P.HALL[:5], P.RIDGE), "color": BLACK, "cell": 2.0},
        "blocks": [{**top, "color": GREY, "cell": 0.035}] + [{**box(*b), "color": DARK, "cell": 0.3} for b in blocks],
        "doors": [box(*b) for b in EXITS],
        "rests": [box(*b, b[-1]) for b in rests],
        # No lamp: this one is dark, and where the roof's light is for a highlight.
        "bulb": {"at": scene(seat[0], seat[1] + 4, P.CHORD), "aim": [0, -1, 0], "angle": 60, "blend": 0.3, "light": [0, 0, 0], "size": 0.03},
        "lamp": [], "lamp_foot": {"min": [0, -100, 0], "max": [0, -100, 0]},
        "at": [round(a - b, 6) for a, b in zip(scene(0, 0, 0), MOVE)],
        "sky": sky(node, {"min": P.scene(desk[0], desk[3], desk[4]), "max": P.scene(desk[1], desk[2], desk[4])}),
        "big": round(BIG * LIGHT_MAX, 5),
    }


tx0, tx1, ty0, ty1, deck = P.TOWER
fx, fy, fz = P.FLOOR_SEAT
floor_desk = (fx - P.TABLE[0] / 2, fx + P.TABLE[0] / 2, fy + 0.48, fy + 0.48 + P.TABLE[1], P.TABLE[2])
data, textures = Data(), {}
add = data.add
head = {"light_max": LIGHT_MAX,
        "shapes": shapes(P.SEAT, "Tower", P.DESK, [(tx0, tx1, ty0, ty1, 0, deck)], [(tx0, tx1, ty0, ty1, deck)]),
        "seats": [shapes(P.FLOOR_SEAT, "Tables", floor_desk, [], [])],
        "surfaces": surfaces, "vertices": add(vertices), "normals": add(normals), "indices": add(np.array(indices, "<u2").tobytes())}
for name, info, b in encoded:
    textures[name] = data.add_texture(info, b)
head["textures"] = textures
write(os.path.join(HERE, "party.pack"), b"ROOM", head, data)
print(f"{first} vertices, {len(indices) // 3} triangles, {len(data.bytes) / 1e6:.1f} MB")
for seat in [head["shapes"]] + head["seats"]:
    print("at", seat["at"], "sky", seat["sky"], "big", seat["big"], "desk", seat["blocks"][0]["min"], seat["blocks"][0]["max"])
