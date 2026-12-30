#!/usr/bin/env python3
"""Write room.pack, which minimarc draws: room.glb as one mesh in the scene's
coordinates, with vertices where the screen's light changes, and its textures
as ASTC. The occlusion is the colour's alpha, the lightmap has a light in each of
its channels (`LIGHTS`), and the normal maps are left out. Needs numpy, Pillow and astc-encoder-py.

  "ROOM", the length of the JSON, the JSON, then the data it points into."""

import os
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from PIL import Image

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]
import plan as P
from pack import Data, Glb, encode, linear, turn, write
LIGHT_MAX = 4.0  # as in build_room.py
# From the .glb's axes to minimarc's: the seat, with the desk at `DESK`.
MOVE = np.array(P.scene(0, 0, 0))
SCREEN = np.array(P.scene(*P.MONITOR[0]))
# The longest edge: a share of the distance to the screen, within limits.
EDGE, EDGE_MIN, EDGE_MAX = 0.14, 0.035, 0.3
# Below the desk's top the light changes little.
TOP, EDGE_BELOW = -0.4505, 0.2
# In the order they are drawn, near ones first and the unlit ones last, with the texture's block size:
# 4 is a byte a texel, 8 a quarter of that; wgpu takes no block that does not divide the size. The glass is left out.
MATERIALS = {"lamp": 8, "Desk": 4, "Bed": 4, "Nightstand": 8, "Bookcase": 8, "Shelf": 8, "WindowLight": 8, "WallLamp": 8, "window": 4, "paint": 8, "posters": 8, "floor": 4, "wallpaper": 4, "bulb": 8, "street": 4}
UNLIT = ("bulb", "street")
# The lightmap's red, green, blue and alpha, and what is pointed at to switch each: a box in the room.
LIGHTS = {"lamp": None, "street": None, "read": [P.WALL_LAMP[0][i // 2] + v for i, v in enumerate((-0.10, 0.10, 0.28, 0.50, -0.20, 0.06))],
          "night": [P.WINDOW_LIGHT[0][i // 2] + v for i, v in enumerate(P.WINDOW_SHADE)]}
SINGLE_SHEETS = ("window",)  # the curtains, seen from both sides

glb = Glb(os.path.join(HERE, "room.glb"))
doc, array, image = glb.doc, glb.array, glb.image


def split(vertices, triangles):
    """Halve the edges that are too long. It goes by their ends alone, so both
    sides of an edge agree."""
    vertices, done, todo, middles = list(vertices), [], [tuple(t) for t in triangles], {}
    while todo:
        t = todo.pop()
        long = []
        for i in range(3):
            a, b = vertices[t[i]][:3], vertices[t[(i + 1) % 3]][:3]
            low = EDGE_BELOW if min(a[1], b[1]) < TOP else EDGE_MIN
            limit = np.clip(EDGE * np.linalg.norm((a + b) / 2 - SCREEN), low, EDGE_MAX)
            size = np.linalg.norm(a - b)
            long.append(size if size > limit else 0)
        i = int(np.argmax(long))
        if not long[i]:
            done.append(t)
            continue
        a, b, c = t[i], t[(i + 1) % 3], t[(i + 2) % 3]
        key = (min(a, b), max(a, b))
        if key not in middles:
            middles[key] = len(vertices)
            v = (vertices[a] + vertices[b]) / 2
            v[3:6] /= np.linalg.norm(v[3:6])
            vertices.append(v)
        m = middles[key]
        todo += [(a, m, c), (m, b, c)]
    return vertices, done


parts = {name: ([], []) for name in MATERIALS}
# Each drawer: its material, its vertices there, the way out, what is pointed at and the space in it.
drawers = []
assert P.DRAWER_WAY == (0, -1, 0)  # which is +Z in a .glb
FRONT = 0.06  # a drawer's front with its handle, from the handle's tip


def inside(v, t, way, far):
    """The space in a drawer that comes out: over its floor, between its sides, from its front `far` back."""
    corners = v[np.array(t)][:, :, :3]
    cross = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    area = np.linalg.norm(cross, axis=1) / 2

    def planes(normal):
        """The large faces that way: how far along it each is, and its corners."""
        faces = {}
        for face, c, a in zip(corners, cross, area):
            if a > 0 and c @ normal / (2 * a) > 0.99:
                faces.setdefault(round(float(face[0] @ normal), 3), []).append((a, face))
        return {at: np.concatenate([face for _, face in own]) for at, own in faces.items() if sum(a for a, _ in own) > 0.03}

    x, y = np.array((1.0, 0, 0)), np.array((0, 1.0, 0))
    left, right, floor, front = (min(planes(n)) if n is not y else max(planes(n)) for n in (x, -x, y, -way))
    top = planes(x)[left][:, 1].max()
    front, back = -front * way[2], -front * way[2] - way[2] * far
    return [left, floor, min(front, back)], [-right, top, max(front, back)]


def walk(nodes, rotation, position, far=None):
    for node in (doc["nodes"][i] for i in nodes):
        far = P.DRAWERS.get(node["name"].split(".")[0], far)
        assert "scale" not in node
        r = rotation @ turn(node.get("rotation", (0, 0, 0, 1)))
        p = rotation @ np.array(node.get("translation", (0, 0, 0))) + position
        for prim in doc["meshes"][node["mesh"]]["primitives"] if "mesh" in node else ():
            name = doc["materials"][prim["material"]]["name"]
            if name not in parts:
                print("left out:", node["name"], name)
                continue
            a = prim["attributes"]
            count = doc["accessors"][a["POSITION"]]["count"]
            uv = [array(a[k]) if k in a else np.zeros((count, 2)) for k in ("TEXCOORD_0", "TEXCOORD_1")]
            v = np.hstack([array(a["POSITION"]) @ r.T + p + MOVE, array(a["NORMAL"]) @ r.T, *uv]).astype(np.float64)
            t = array(prim["indices"]).reshape(-1, 3)
            v, t = (list(v), [tuple(x) for x in t]) if name in UNLIT else split(v, t)
            vertices, triangles = parts[name]
            first = len(vertices)
            if far and node["name"].startswith("Drawer_"):
                at, way = np.array(v)[:, :3], r @ np.array((0, 0, 1.0))
                along = at @ way
                front = (p + MOVE) @ way  # its origin is on its front, the box behind
                assert along.min() < front - 0.2 and along.max() < front + FRONT, node["name"]
                face = at[along > along.max() - FRONT]
                drawers.append((name, first, len(v), way * far, face.min(0), face.max(0), inside(np.array(v), t, way, far)))
            vertices += v
            triangles += [tuple(first + i for i in x) for x in t]
        walk(node.get("children", ()), r, p, far)


walk(doc["scenes"][0]["nodes"], np.eye(3), np.zeros(3))


def picture(name):
    m = next(m for m in doc["materials"] if m["name"] == name)
    if name == "bulb":
        color = np.ones((8, 8, 3)) * m["emissiveFactor"]
    else:
        color = linear(image(m["pbrMetallicRoughness"]["baseColorTexture"]) / 255)
    size = len(color)
    open_ = np.ones((size, size))
    if "occlusionTexture" in m:
        ao = image(m["occlusionTexture"])[..., 0] / 255
        open_ = np.repeat(np.repeat(ao, size // len(ao), 0), size // len(ao), 1)
    return name, MATERIALS[name], np.dstack([color, open_])


lights = [linear(np.asarray(Image.open(os.path.join(HERE, "textures", f"room_light_{k}.png")).convert("L")) / 255) for k in LIGHTS]
# The alpha is not sRGB: its root, for the dark end.
maps = [("light", 4, np.dstack(lights[:3] + [np.sqrt(lights[3])]))]
jobs = [picture(name) for name in MATERIALS] + maps
with ThreadPoolExecutor(8) as pool:
    encoded = list(pool.map(encode, jobs))

data, textures = Data(), {}
add = data.add
vertices, normals, indices, surfaces, starts = b"", b"", [], [], {}
first = 0
for name, (v, t) in parts.items():
    v = np.array(v)
    print(f"{name}: {len(v)} vertices, {len(t)} triangles")
    uv1 = np.round(np.clip(v[:, 8:], 0, 1) * 65535).astype("<u2")
    vertices += np.hstack([np.ascontiguousarray(v[:, [0, 1, 2, 6, 7]], "<f4").view("<u2"), uv1]).tobytes()
    normals += v[:, 3:6].astype("<f4").tobytes()
    surfaces.append({"texture": name, "vertices": [first, first + len(v)], "indices": [len(indices), len(indices) + 3 * len(t)],
                     "lit": name not in UNLIT, "both_sides": name in SINGLE_SHEETS})
    indices += [first + i for x in t for i in x]
    starts[name] = first
    first += len(v)
assert first < 65536


def reading():
    """Where one reads: the bed's box, the eyes of who sits there and the turn of the view, and the desk's box,
    which is pointed at to get back."""
    desk = [P.DESK[0][i // 2] + v for i, v in enumerate(P.DESK[2])]
    return {"hit": P.scene_box(*P.READ_HIT), "eyes": P.scene(*P.READ_SEAT), "turn": P.READ_TURN, "desk": P.scene_box(*desk)}


def shapes():
    """The room as `scene.rs` has it: boxes, and the lamp."""
    lamp = lambda p: P.scene(*(a + b for a, b in zip(P.LAMP[0], p)))
    foot = [P.LAMP[0][i // 2] + v for i, v in enumerate(P.LAMP_FOOT)]

    def bulb(origin, at, aim, angle, blend, watts, color, size):
        x, y, z = aim
        # A lamp's watts over the sphere, and pi for a surface.
        at_a_metre = watts / (4 * np.pi ** 2)
        return {"at": P.scene(*(a + b for a, b in zip(origin, at))), "aim": [x, z, -y], "angle": angle / 2, "blend": blend,
                "light": [round(at_a_metre * c, 4) for c in color], "size": size}

    return {
        "room": {**P.scene_box(*P.ROOM), "color": P.WALLS, "cell": 0.15},
        "blocks": [{**P.scene_box(*box), "color": color, "cell": cell} for box, color, cell in P.BLOCKS],
        "rests": [P.scene_box(*box, box[-1]) for box in P.RESTS],
        "box_shelf": P.scene_box(*P.BOX_SHELF, P.BOX_SHELF[-1]),
        "nightstand": P.scene_box(*P.NIGHTSTAND_TOP),
        "bulb": bulb(P.LAMP[0], P.BULB, P.BULB_AIM, P.BULB_ANGLE, P.BULB_BLEND, P.BULB_WATTS, P.BULB_COLOR, P.BULB_SIZE),
        "wall_bulb": bulb(P.WALL_LAMP[0], P.READ_BULB, P.READ_AIM, P.READ_ANGLE, P.READ_BLEND, P.READ_WATTS, P.READ_COLOR, P.READ_SIZE),
        "lamp": [{"from": lamp(a), "to": lamp(b), "radius": r} for a, b, r in P.LAMP_RODS],
        "lamp_foot": P.scene_box(*foot),
        "reading": reading(),
        "doors": [P.scene_box(*P.DOOR[:2], P.ROOM[2], P.ROOM[2] + 0.1, 0, P.DOOR[2])],
        "drawers": [{"vertices": [starts[name] + a, starts[name] + a + n], "slide": [round(x, 5) for x in slide],
                     "hit": {"min": [round(x, 5) for x in low], "max": [round(x, 5) for x in high]},
                     "inside": {end: [round(float(x), 5) for x in at] for end, at in zip(("min", "max"), space)}}
                    for name, a, n, slide, low, high, space in drawers],
        "lights": [{"color": P.LIGHT_COLORS[name], **({"brightness": round(P.NIGHT_WATTS / (4 * np.pi ** 2), 4)} if name == "night" else {}),
                    **({"hit": P.scene_box(*box)} if box else {})} for name, box in LIGHTS.items()],
    }


head = {"light_max": LIGHT_MAX, "shapes": shapes(), "surfaces": surfaces, "vertices": add(vertices), "normals": add(normals),
        "indices": add(np.array(indices, "<u2").tobytes())}
for name, info, b in encoded:
    textures[name] = data.add_texture(info, b)
head["textures"] = textures
write(os.path.join(HERE, "room.pack"), b"ROOM", head, data)
print("drawers", len(drawers))
print(f"{first} vertices, {len(indices) // 3} triangles, {len(data.bytes) / 1e6:.1f} MB, textures "
      f"{sum(len(b) for _, _, b in encoded) / 1e6:.1f}")
for name, _, img in jobs[:-len(maps)]:  # for the colours of `scene.rs`
    print(name, "mean", np.round(img[..., :3].mean((0, 1)), 3))
