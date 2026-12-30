"""Check the exported a1352.glb: blender -b --python-exit-code 1 -P verify.py"""

import json
import math
import os
import struct
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

PATH = os.path.join(HERE, "a1352.glb")
data = open(PATH, "rb").read()
doc = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
assert len(doc["materials"]) == 1
prims = [p for m in doc["meshes"] for p in m["primitives"]]
assert len(prims) == 3 and all({"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= set(p["attributes"]) for p in prims)
assert all("scale" not in n and "rotation" not in n for n in doc["nodes"])
nodes = {n["name"]: n for n in doc["nodes"]}
assert set(nodes) == {"Amiga_1352", "Mouse_Body", "Button_Left", "Button_Right"}
assert nodes["Button_Left"]["translation"][0] < 0 < nodes["Button_Right"]["translation"][0]
clips = {}
for a in doc["animations"]:
    assert [c["target"]["path"] for c in a["channels"]] == ["rotation"]
    clips[a["name"]] = doc["nodes"][a["channels"][0]["target"]["node"]]["name"]
    acc = doc["accessors"][a["samplers"][0]["input"]]
    print("clip", a["name"], "seconds", acc["min"], acc["max"])
assert clips == {"Click_Left": "Button_Left", "Click_Right": "Button_Right"}
print("vertices", sum(doc["accessors"][p["attributes"]["POSITION"]]["count"] for p in prims))

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PATH)
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
buttons = [obs["Button_Left"], obs["Button_Right"]]
# What the clips do to them, before they are taken off
for o in buttons:
    act = o.animation_data.action or o.animation_data.nla_tracks[0].strips[0].action
    o.animation_data.action = act
    if act.slots:
        o.animation_data.action_slot = act.slots[0]
    a, b = act.frame_range
    seen = []
    for f in (a, (a + b) / 2, b):
        bpy.context.scene.frame_set(int(f), subframe=f % 1)
        seen.append(o.matrix_world.to_euler().x)
    print(o.name, "degrees", [round(math.degrees(v), 2) for v in seen])
    assert abs(seen[0]) < 1e-5 and abs(seen[2]) < 1e-5 and abs(seen[1] + L.PRESS) < 1e-3
    o.animation_data_clear()
    o.rotation_mode = "XYZ"
    o.rotation_euler = (0, 0, 0)
bpy.context.view_layer.update()

tris = {n: sum(len(p.vertices) - 2 for p in o.data.polygons) for n, o in obs.items()}
sizes = {i.name: tuple(i.size) for i in bpy.data.images if i.size[0]}
print("triangles", tris, "images", sizes)
assert sum(tris.values()) < 8000
assert len(sizes) == 3 and all(w == h and w & (w - 1) == 0 for w, h in sizes.values())

body = obs["Mouse_Body"]
pts = [body.matrix_world @ v.co for v in body.data.vertices]
faces = [tuple(p.vertices) for p in body.data.polygons]
lo, hi = ([round(1000 * f(p[i] for p in pts), 2) for i in range(3)] for f in (min, max))
print("box mm", lo, hi)
assert abs(lo[2]) < .05, "stands on the table"

# The buttons touch neither the case nor each other, all the way down
case = BVHTree.FromPolygons(pts, faces)
reach = []
for o in buttons:
    for k in range(9):
        m = o.matrix_world @ Matrix.Rotation(-L.PRESS * k / 8, 4, "X")
        q = [m @ v.co for v in o.data.vertices]
        t = BVHTree.FromPolygons(q, [tuple(p.vertices) for p in o.data.polygons])
        hit = t.overlap(case)
        assert not hit, (o.name, k, len(hit), pts[faces[hit[0][1]][0]] * 1000)
    reach.append(1000 * max((o.matrix_world @ v.co - m @ v.co).length for v in o.data.vertices))
print("the buttons move up to mm", [round(v, 2) for v in reach])

# Seen from outside, no face shows its back
allp, allf = [], []
for o in obs.values():
    n = len(allp)
    allp += [o.matrix_world @ v.co for v in o.data.vertices]
    allf += [tuple(n + i for i in p.vertices) for p in o.data.polygons]
bvh = BVHTree.FromPolygons(allp, allf)
bad = shot = 0
for x in range(-2, 3):
    for y in range(-2, 3):
        for z in range(-2, 3):
            if max(abs(x), abs(y), abs(z)) != 2:
                continue
            d = Vector((x, y, z)).normalized()
            a = d.orthogonal().normalized()
            b = d.cross(a)
            for i in range(-40, 41):
                for j in range(-40, 41):
                    p = Vector((0, 0, .015)) - d * .3 + (a * i + b * j) * .00173
                    hit = bvh.ray_cast(p, d)
                    shot += hit[0] is not None
                    if hit[0] is not None and hit[1].dot(d) > .02:
                        bad += 1
                        if bad < 9:
                            print("back face", [round(1000 * c, 1) for c in hit[0]], tuple(d))
print("rays that hit", shot, "back faces", bad)
assert not bad
print("OK")
