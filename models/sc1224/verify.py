"""Check the exported sc1224.glb: blender -b --python-exit-code 1 -P verify.py"""

import json
import math
import os
import struct
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

PATH = os.path.join(HERE, "sc1224.glb")
data = open(PATH, "rb").read()
doc = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
mats = doc["materials"]
textured = {i for i, m in enumerate(mats) if "baseColorTexture" in m.get("pbrMetallicRoughness", {})}
prims = [p for m in doc["meshes"] for p in m["primitives"] if p.get("material") in textured]
assert prims and all({"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= set(p["attributes"]) for p in prims)
assert all("scale" not in n and "rotation" not in n for n in doc["nodes"])
assert any(m.get("emissiveFactor", [0])[0] > 0 for m in mats)

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PATH)
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
print("meshes", [(o.name, sum(len(p.vertices) - 2 for p in o.data.polygons)) for o in obs])
sizes = {i.name: tuple(i.size) for i in bpy.data.images if i.size[0]}
print("images", sizes)
assert len(sizes) == 3 and all(w == h and w & (w - 1) == 0 for w, h in sizes.values())
assert sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons) < 8000

shell = next(o for o in obs if o.name not in ("Screen", "Glass"))
pts = [shell.matrix_world @ v.co for v in shell.data.vertices]
lo, hi = ([round(1000 * f(p[i] for p in pts), 1) for i in range(3)] for f in (min, max))
print("box mm, screen centre at 0", lo, hi)
assert abs(lo[2] + L.SCREEN_Z) < .2, "stands on the table"
size = [hi[i] - lo[i] for i in range(3)]
lean = math.radians(L.LEAN)
leaning = L.HOOD[1] + (L.HOOD[2] - L.HOOD[1]) * math.cos(lean) + L.HOOD_Y * math.sin(lean)
print("size mm", size, "height when leaning %.1f" % leaning)
assert abs(size[0] - L.SIZE[0]) < 1 and abs(size[1] - L.DEPTH) < 1.5 and abs(size[2] - L.HOOD[2]) < 1 and abs(leaning - L.SIZE[2]) < 3

# Nothing covers the picture, and every ray at the glass from ahead gets to it
bvh = BVHTree.FromPolygons(pts, [tuple(p.vertices) for p in shell.data.polygons])
w, h = L.SCREEN
for i in range(-20, 21):
    for j in range(-20, 21):
        x, z = i / 20 * (w - 2), j / 20 * (h - 2)
        if abs(i) > 18 and abs(j) > 18:
            continue
        hit = bvh.ray_cast(Vector((x / 1000, -1, z / 1000)), Vector((0, 1, 0)))
        assert hit[0] is None or hit[0].y > -1e-4, (x, z, hit[0])

# Seen from outside, no face shows its back; the picture closes the opening
n = len(pts)
faces = [tuple(p.vertices) for p in shell.data.polygons] + [(n, n + 1, n + 2, n + 3)]
bvh = BVHTree.FromPolygons(pts + [Vector((x * w / 1000, 0, z * h / 1000)) for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))], faces)
bad = 0
for k in range(6):
    d = Vector(((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))[k])
    a, b = Vector((d.y, d.z, d.x)), Vector((d.z, d.x, d.y))
    for i in range(-40, 41):
        for j in range(-40, 41):
            o = Vector((0, .19, -.01)) - d + (a * i + b * j) * .0051
            hit = bvh.ray_cast(o, d)
            if hit[0] is not None and hit[1].dot(d) > .01:
                bad += 1
                if bad < 9:
                    print("back face", tuple(round(1000 * c) for c in hit[0]), tuple(d))
print("back faces", bad)
assert not bad
print("OK")
