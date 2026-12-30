"""Check room.glb and room.blend: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
import numpy as np
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan as P

UNLIT = {"glass", "street", "bulb"}
N = 1024


def world(o):
    return [o.matrix_world @ v.co for v in o.data.vertices]


def tree(obs):
    pts, polys = [], []
    for o in obs:
        n = len(pts)
        pts += world(o)
        polys += [tuple(n + v for v in p.vertices) for p in o.data.polygons]
    return BVHTree.FromPolygons(pts, polys)


# The props stand on the desk and touch nothing else.
bpy.ops.wm.open_mainfile(filepath=os.path.join(HERE, "room.blend"))
bpy.context.view_layer.update()
props = [o for o in bpy.data.collections["Props"].all_objects if o.type == "MESH"]
low = min(p.z for o in props for p in world(o))
print("props' lowest point above the desk, mm:", round(1000 * (low - P.DESK_TOP[2]), 2))
assert abs(low - P.DESK_TOP[2]) < 0.002
others = [o for o in bpy.data.collections["Room"].all_objects if o.type == "MESH" and o.name.split(".")[0] not in ("Floor",)]
hits = {o.name for o in others if tree([o]).overlap(tree(props))}
print("touching the props:", hits)
assert hits <= {"Desk_Body", "Bookcase"}, hits

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "room.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
mats = lambda o: {s.material.name.split(".")[0] for s in o.material_slots if s.material}
lit = [o for o in obs if not mats(o) <= UNLIT]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
print("meshes", len(obs), "triangles", tris, "materials", sorted({m for o in obs for m in mats(o)}))
assert tris < 42000
assert all(max(abs(s - 1) for s in o.scale) < 1e-5 for o in bpy.data.objects), "scaled nodes"

x0, x1, y0, y1, z0, z1 = P.ROOM
E = 0.002
for o in lit:
    if o.name.startswith(("Window", "Curtain", "Sill", "Radiator")):
        continue
    for p in world(o):
        assert x0 - E <= p.x <= x1 + E and y0 - E <= p.y <= y1 + E and z0 - E <= p.z <= z1 + E, (o.name, tuple(p))

count = np.zeros((N, N), np.int32)
for o in lit:
    assert len(o.data.uv_layers) == 2, (o.name, len(o.data.uv_layers))
    uv = np.empty(len(o.data.loops) * 2, np.float32)
    o.data.uv_layers[1].data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    assert uv.min() >= -1e-4 and uv.max() <= 1 + 1e-4, o.name
    o.data.calc_loop_triangles()
    for t in o.data.loop_triangles:
        a, b, c = (uv[i] * N for i in t.loops)
        lo = np.floor(np.minimum(np.minimum(a, b), c)).astype(int).clip(0, N - 1)
        hi = np.ceil(np.maximum(np.maximum(a, b), c)).astype(int).clip(1, N)
        if (hi - lo).min() <= 0:
            continue
        xs, ys = np.meshgrid(np.arange(lo[0], hi[0]) + 0.5, np.arange(lo[1], hi[1]) + 0.5)
        d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
        if abs(d) < 1e-9:
            continue
        u = ((b[1] - c[1]) * (xs - c[0]) + (c[0] - b[0]) * (ys - c[1])) / d
        v = ((c[1] - a[1]) * (xs - c[0]) + (a[0] - c[0]) * (ys - c[1])) / d
        inside = (u > 0) & (v > 0) & (u + v < 1)
        count[lo[1]:hi[1], lo[0]:hi[0]] += inside
used, twice = (count > 0).mean(), (count > 1).sum() / max(1, (count > 0).sum())
print(f"lightmap: {used:.0%} used, {twice:.2%} of that covered twice")
assert twice < 0.01
