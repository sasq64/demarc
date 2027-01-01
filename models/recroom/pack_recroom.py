#!/usr/bin/env python3
"""Write recroom.pack, which minimarc draws, as ../room/pack_room.py writes room.pack: recroom.glb as one mesh in the scene's
coordinates, with vertices where the screen's light changes, and its textures
as ASTC. The occlusion is the colour's alpha, the lightmap has a light in each of
its channels (`plan.CHANNELS`), and the normal maps are left out. Needs numpy, Pillow and astc-encoder-py.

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
from importlib.machinery import SourceFileLoader

R = SourceFileLoader("room_plan", os.path.join(os.path.dirname(HERE), "room", "plan.py")).load_module()  # the desk lamp
from pack import Data, Glb, encode, linear, turn, write
LIGHT_MAX = 4.0  # as in build_recroom.py
# From the .glb's axes to minimarc's: the seat, with the desk at `DESK`.
MOVE = np.array(P.scene(0, 0, 0))
SCREEN = np.array(P.scene(*P.MONITOR))
# The longest edge: a share of the distance to the screen, within limits.
EDGE, EDGE_MIN, EDGE_MAX = 0.14, 0.035, 0.5
# Below the desk's top the light changes little.
TOP, EDGE_BELOW = -0.4505, 0.3
# In the order they are drawn, near ones first and the unlit ones last, with the texture's block size:
# 4 is a byte a texel, 8 a quarter of that; wgpu takes no block that does not divide the size. The glass is left out.
MATERIALS = {"lamp": 8, "Desk": 4, "RecChair": 8, "Bookcase": 8, "Sofa": 8, "RecTables": 8, "tv27": 8, "tv27_Led": 8, "RecLamps": 8,
             "GameShelf": 8, "Painting": 4, "wood": 8, "ceiling": 8, "carpet": 8, "panel": 8, "bulb": 8}
UNLIT = ("bulb",)
SINGLE_SHEETS = ()

glb = Glb(os.path.join(HERE, "recroom.glb"))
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


lights = [linear(np.asarray(Image.open(os.path.join(HERE, "textures", f"recroom_light_{k}.png")).convert("L")) / 255) for k in P.CHANNELS]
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


def on_top(box):
    """The light of each map on the top of `box`, as the room has it."""
    low, high = (np.array(P.scene_box(*box)[end]) for end in ("min", "max"))
    v = np.vstack([np.array(v) for name, (v, _) in parts.items() if name not in UNLIT])
    at = v[:, :3]
    own = (at[:, 0] > low[0]) & (at[:, 0] < high[0]) & (at[:, 2] > low[2]) & (at[:, 2] < high[2])
    own &= (np.abs(at[:, 1] - high[1]) < 0.005) & (v[:, 4] > 0.9)
    assert own.sum() >= 4, box
    size = len(lights[0])
    x, y = (np.clip((v[own, k] * size).astype(int), 0, size - 1) for k in (8, 9))
    return [float(light[y, x].mean()) * LIGHT_MAX for light in lights]


# For each light, what is on the desk and on each of the tables.
tops = [on_top(box) for box in (P.BLOCKS[0][0], *P.TABLES)]
ambient = {name: [round(top[i] * P.AMBIENT, 4) for top in tops] for i, name in enumerate(P.CHANNELS)}
print("ambient", ambient)


def shapes():
    """The room as `scene.rs` has it: boxes, and the lamps."""
    origin = P.DESK_LAMP[0]
    lamp = lambda p: P.scene(*(a + b for a, b in zip(origin, p)))

    def bulb(origin, at, aim, angle, blend, watts, color, size):
        x, y, z = aim
        # A lamp's watts over the sphere, and pi for a surface.
        at_a_metre = watts / (4 * np.pi ** 2)
        return {"at": P.scene(*(a + b for a, b in zip(origin, at))), "aim": [x, z, -y], "angle": angle / 2, "blend": blend,
                "light": [round(at_a_metre * c, 4) for c in color], "size": size}

    def light(name, box):
        own = {"color": P.LIGHT_COLORS[name]}
        if box:
            own["hit"] = P.scene_box(*box)
        own["ambient"] = ambient[name]
        if name == "tv":
            own["picture"] = P.TV_GAIN
        if name == "room":
            at, watts = P.ROOM_LIGHT
            own |= {"at": P.scene(*at), "brightness": round(watts / (4 * np.pi ** 2), 4)}
        return own

    middle, width, height = P.TV_PICTURE
    return {
        "room": {**P.scene_box(*P.ROOM), "color": P.WALLS, "cell": 0.3},
        "blocks": [{**P.scene_box(*box), "color": color, "cell": cell} for box, color, cell in P.BLOCKS],
        "rests": [P.scene_box(*box, box[-1]) for box in P.RESTS],
        "bulb": bulb(origin, R.BULB, R.BULB_AIM, R.BULB_ANGLE, R.BULB_BLEND, R.BULB_WATTS, P.LIGHT_COLORS["lamp"], R.BULB_SIZE),
        "lamp": [{"from": lamp(a), "to": lamp(b), "radius": r} for a, b, r in R.LAMP_RODS],
        "lamp_foot": P.scene_box(*P.around(origin, R.LAMP_FOOT)),
        "sits": [{"hit": P.scene_box(*hit), "eyes": P.scene(*eyes), "turn": turn, "desk": P.scene_box(*P.DESK_HIT), "lamp": lit}
                 for hit, eyes, turn, lit in P.SITS],
        "doors": [P.scene_box(*P.STAIR_HIT)],
        "tables": [P.scene_box(*box) for box in P.TABLES],
        "tv": {"middle": P.scene(*middle), "size": [width, height], "turn": 90},
        "drawers": [{"vertices": [starts[name] + a, starts[name] + a + n], "slide": [round(x, 5) for x in slide],
                     "hit": {"min": [round(x, 5) for x in low], "max": [round(x, 5) for x in high]},
                     "inside": {end: [round(float(x), 5) for x in at] for end, at in zip(("min", "max"), space)}}
                    for name, a, n, slide, low, high, space in drawers],
        "lights": [light(name, box) for name, box in P.CHANNELS.items()],
    }


head = {"light_max": LIGHT_MAX, "shapes": shapes(), "surfaces": surfaces, "vertices": add(vertices), "normals": add(normals),
        "indices": add(np.array(indices, "<u2").tobytes())}
for name, info, b in encoded:
    textures[name] = data.add_texture(info, b)
head["textures"] = textures
write(os.path.join(HERE, "recroom.pack"), b"ROOM", head, data)
print("drawers", len(drawers))
print(f"{first} vertices, {len(indices) // 3} triangles, {len(data.bytes) / 1e6:.1f} MB, textures "
      f"{sum(len(b) for _, _, b in encoded) / 1e6:.1f}")
for name, _, img in jobs[:-len(maps)]:  # for the colours of `scene.rs`
    print(name, "mean", np.round(img[..., :3].mean((0, 1)), 3))
