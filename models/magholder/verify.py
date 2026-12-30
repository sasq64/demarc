"""Check the exported magholder.glb: blender -b --python-exit-code 1 -P verify.py"""

import json
import os
import struct
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

PATH = os.path.join(HERE, "magholder.glb")
MESHES = ["Label", "Shell", "Shell_Far", "Standin"]
BUDGET = {"Shell": 4000, "Shell_Far": 80, "Label": 2, "Standin": L.K * L.CAPACITY}

# The file itself: nodes, materials, and the stand-in's triangles in the order they are drawn
raw = open(PATH, "rb").read()
n = struct.unpack_from("<I", raw, 12)[0]
doc, blob = json.loads(raw[20:20 + n]), raw[28 + n:]


def array(i):
    acc = doc["accessors"][i]
    view = doc["bufferViews"][acc["bufferView"]]
    kind = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[acc["componentType"]]
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
    assert "byteStride" not in view
    at = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    return np.frombuffer(blob, kind, acc["count"] * width, at).reshape(-1, width)


blender = lambda p: np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1) * 1000  # glTF's axes and metres to Blender's and mm
nodes = {k["name"]: k for k in doc["nodes"]}
mats = {m["name"]: m for m in doc["materials"]}
assert sorted(mats) == ["magholder", "magholder_label"], sorted(mats)
plain, paper = mats["magholder"], mats["magholder_label"]
for m in (plain, paper):
    assert m.get("alphaMode", "OPAQUE") == "OPAQUE" and "baseColorTexture" in m["pbrMetallicRoughness"] and not m.get("doubleSided")
assert "normalTexture" in plain and "occlusionTexture" in plain and "metallicRoughnessTexture" in plain["pbrMetallicRoughness"]
assert all("scale" not in k for k in doc["nodes"])
root = nodes["MagHolder"]
assert sorted(doc["nodes"][i]["name"] for i in root["children"]) == sorted(MESHES + ["Slot_First", "Slot_Last"])
assert [doc["nodes"][i]["name"] for i in doc["scenes"][0]["nodes"]] == ["MagHolder"]
assert all("translation" not in nodes[k] and "rotation" not in nodes[k] for k in MESHES + ["MagHolder"])
prims = lambda name: doc["meshes"][nodes[name]["mesh"]]["primitives"]
used = lambda name: [doc["materials"][p["material"]]["name"] for p in prims(name)]
assert all(used(k) == ["magholder_label" if k == "Label" else "magholder"] for k in MESHES)
assert all("TANGENT" in p["attributes"] and "TEXCOORD_0" in p["attributes"] for k in MESHES for p in prims(k))
count = {k: doc["accessors"][prims(k)[0]["indices"]]["count"] // 3 for k in MESHES}
print("triangles", count)
assert all(count[k] <= BUDGET[k] for k in MESHES) and count["Standin"] == BUDGET["Standin"] and count["Label"] == 2
for k in MESHES:
    uv = array(prims(k)[0]["attributes"]["TEXCOORD_0"])
    assert uv.min() >= 0 and uv.max() <= 1, k

# The stand-in: magazine i is triangles K * i to K * (i + 1), where a real one is, and inside the holder
(prim,) = prims("Standin")
index, position = array(prim["indices"]).ravel(), blender(array(prim["attributes"]["POSITION"]).astype(float))
assert len(index) == 3 * L.K * L.CAPACITY
hx, hy, t = L.MAG[0] / 2, L.MAG[1] / 2, L.MAG[2]
axes = np.array([L.MAG_X, L.MAG_Y, L.MAG_Z])
for i in range(L.CAPACITY):
    p = position[index[3 * L.K * i:3 * L.K * (i + 1)]]
    own = (p - np.array(L.slot(i))) @ axes.T
    lo, hi = own.min(0), own.max(0)
    assert np.abs(lo - (-hx, -hy, 0)).max() < .01 and np.abs(hi - (hx, hy, t)).max() < .01, f"stand-in {i} is not where magazine {i} is: {lo} {hi}"
    lo, hi = p.min(0), p.max(0)
    assert lo[0] > -L.HW + L.T and hi[0] < L.HW - L.T and lo[1] > -L.HD + L.T and hi[1] < L.HD - L.T and lo[2] > L.T and hi[2] < L.H, \
        f"magazine {i} is not inside the holder: {lo} {hi}"
    if i:
        assert hi[0] <= before + 1e-6, f"magazines {i - 1} and {i} cut each other"
    before = lo[0]

# The label: UVs fill the square, u to the reader's right and v up, on the tall end over the finger hole
(prim,) = prims("Label")
p, uv = blender(array(prim["attributes"]["POSITION"]).astype(float)), array(prim["attributes"]["TEXCOORD_0"])
uv = np.stack([uv[:, 0], 1 - uv[:, 1]], 1)  # glTF's v is down
x0, x1, z0, z1 = L.LABEL
assert np.abs(p[:, 1] + L.HD + L.LIFT).max() < 1e-3
assert np.abs(uv[:, 0] - (p[:, 0] - x0) / (x1 - x0)).max() < 1e-5 and np.abs(uv[:, 1] - (p[:, 2] - z0) / (z1 - z0)).max() < 1e-5
assert uv.min() == 0 and uv.max() == 1
assert np.allclose(blender(array(prim["attributes"]["NORMAL"]).astype(float)) / 1000, (0, -1, 0), atol=1e-5)
assert -L.HW < x0 < x1 < L.HW and L.HOLE[1] + L.HOLE[2] < z0 < z1 < L.H

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PATH)
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
assert sorted(obs) == MESHES
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
images = sorted(tuple(i.size) for i in bpy.data.images if i.size[0])
print("images", {i.name: tuple(i.size) for i in bpy.data.images if i.size[0]})
assert images == sorted([(L.SIZE,) * 2, (L.SIZE // 2,) * 2, (L.SIZE // 2,) * 2, (256, 768)]) and L.SIZE <= 1024, images
mm = lambda o: [o.matrix_world @ v.co * 1000 for v in o.data.vertices]
span = lambda pts: [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
for k in ("Shell", "Shell_Far"):
    box = span(mm(obs[k]))
    print(k, "box", [round(v, 2) for v in box])
    assert max(abs(a - b) for a, b in zip(box, (-L.HW, L.HW, -L.HD, L.HD, 0, L.H))) < 1e-2, f"{k} is not its size, or not on the table"

# The slots are what layout.py says
for name, i in (("Slot_First", 0), ("Slot_Last", L.CAPACITY - 1)):
    m = bpy.data.objects[name].matrix_world
    assert (m.translation * 1000 - Vector(L.slot(i))).length < 1e-2
    for k, axis in enumerate((L.MAG_X, L.MAG_Y, L.MAG_Z)):
        assert (m.to_3x3().col[k] - Vector(axis)).length < 1e-5
assert L.MAG_Y[2] == 1 and L.MAG_X[1] == -1, "upright, the spine to the low end"


def tree(o):
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bm.transform(o.matrix_world)
    bm.normal_update()
    t = BVHTree.FromBMesh(bm)
    return t, bm


shell, shell_bm = tree(obs["Shell"])
far, far_bm = tree(obs["Shell_Far"])


def through(t, at, way, reach=20.0):
    """What a ray from `reach` mm outside a wall hits within the wall: the normal's share against the ray, or None."""
    at, way = Vector(at) / 1000, Vector(way)
    hit = t.ray_cast(at - way * reach / 1000, way, (reach + L.T + 1) / 1000)
    return None if hit[0] is None else -hit[1].dot(way)


def out(t, at, way):
    """The same from 10 mm inside the wall, outwards."""
    return through(t, Vector(at) + Vector(way) * L.T, -Vector(way), 10.0)


# The far shell has the same outline: its corners lie on the near one, and it is shut where that has holes.
for v in far_bm.verts:
    assert shell.find_nearest(v.co)[3] < 1e-5, f"the far shell's corner {tuple(v.co * 1000)} is off the near one"
walls = [(L.side_panel(), lambda u, v, s=s: (s * L.HW, u - L.HD, v), (-s, 0, 0)) for s in (-1, 1)]
walls.append((L.low_panel(), lambda u, v: (u - L.HW, L.HD, v), (0, -1, 0)))
holes = 0
for (solids, slots, _), at, way in walls:
    for u0, u1, v0, tl, tr in slots:
        mid = at((u0 + u1) / 2, (v0 + min(tl, tr)) / 2)
        assert through(shell, mid, way) is None, f"the slot at {mid} is shut"
        assert (through(far, mid, way) or 0) > .99, f"the far shell is open at {mid}"
        assert out(shell, mid, way) is None and (out(far, mid, way) or 0) > .99
        holes += 1
    for poly in solids:
        mid = at(sum(c[0] for c in poly) / len(poly), sum(c[1] for c in poly) / len(poly))
        assert (through(shell, mid, way) or 0) > .99, f"no wall, or one that looks the wrong way, at {mid}"
        if mid[2] > L.T + 1:
            assert (out(shell, mid, way) or 0) > .99, f"no inner face at {mid}"
assert holes == 2 * len(L.side_panel()[1]) + len(L.low_panel()[1]) and holes > 150
hole = (L.HOLE[0], -L.HD, L.HOLE[1])
assert through(shell, hole, (0, 1, 0)) is None and (through(far, hole, (0, 1, 0)) or 0) > .99, "the finger hole"
assert (through(shell, (L.HOLE[0], -L.HD, L.HOLE[1] + L.HOLE[2] + 2), (0, 1, 0)) or 0) > .99
for t, name in ((shell, "Shell"), (far, "Shell_Far")):  # the floor from above and below, the open top
    assert (through(t, (0, 0, 0), (0, 0, 1)) or 0) > .99 and (through(t, (0, 0, L.T), (0, 0, -1)) or 0) > .99, name
    assert t.ray_cast(Vector((0, 0, .5)), Vector((0, 0, -1)), .4)[0] is None, f"{name} has a lid"

# The far shell's slots are paint: dark in a slot, plastic beside it
img = next(i for i in bpy.data.images if "basecolor" in i.name)
px = np.array(img.pixels[:]).reshape(L.SIZE, L.SIZE, 4)[..., :3]
at = lambda chart, p, q: px[int(L.pack()[0][chart].uv(p, q)[1] * L.SIZE), int(L.pack()[0][chart].uv(p, q)[0] * L.SIZE)]
for chart, (solids, slots, _) in (("side", L.side_panel()), ("low", L.low_panel())):
    for u0, u1, v0, tl, tr in slots:
        assert at(chart, (u0 + u1) / 2, (v0 + min(tl, tr)) / 2).max() < .2, f"{chart}: no slot painted at {u0}, {v0}"
    assert at(chart, 3, 3).min() > .7 and at(chart, 3, L.ROW0 + L.ROW_H + L.BAND / 2).min() > .7
assert at("tall", L.HOLE[0] + L.HW, L.HOLE[1]).max() < .2 and at("tall", L.HW, 200).min() > .7
g = px[int(L.pack()[0]["plastic"].uv(8, 8)[1] * L.SIZE), int(L.pack()[0]["plastic"].uv(8, 8)[0] * L.SIZE)]
assert abs(g - L.SHELL_GREY).max() < .01, "the plastic is not the grey that the tint counts on"

print("slots (glTF): translation, rotation xyzw")
for k in ("Slot_First", "Slot_Last"):
    print(" ", k, [round(v, 5) for v in nodes[k]["translation"]], [round(v, 5) for v in nodes[k]["rotation"]])
print("holes", holes, "ok")
