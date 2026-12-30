"""Check the exported shell.glb: blender -b --python-exit-code 1 -P verify_shell.py"""

import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "shell.glb"))
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
doc = json.load(open(os.path.join(HERE, "posters.json")))
x0, x1, y0, y1, z0, z1 = plan.ROOM


def tris(o):
    return sum(len(p.vertices) - 2 for p in o.data.polygons)


def world(o):
    return [o.matrix_world @ v.co for v in o.data.vertices]


def uvs(o):
    a = np.zeros(len(o.data.loops) * 2)
    o.data.uv_layers[0].data.foreach_get("uv", a)
    a = a.reshape(-1, 2)
    return np.column_stack([a[:, 0], 1 - a[:, 1]])  # as in glTF


posters = [n for n in obs if n.startswith("Poster_")]
shell = sum(tris(o) for n, o in obs.items() if n not in posters)
mats = sorted({m.name for o in obs.values() for m in o.data.materials})
print("shell triangles", shell, "posters", {n: tris(obs[n]) for n in sorted(posters)})
print("vertices", sum(len(o.data.vertices) for o in obs.values()), "materials", mats)
print("images", sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]))
assert shell <= 4000, shell
assert all(tris(obs[n]) <= 100 for n in posters)
assert len(mats) <= 5 and set(mats) == {"wallpaper", "floor", "paint", "posters"}, mats
for o in bpy.data.objects:
    assert all(abs(s - 1) < 1e-5 for s in o.scale), (o.name, tuple(o.scale))
for n in ("Walls", "Floor", "Ceiling", "Trim", "Door", "Ceiling_Lamp", "Rug"):
    assert n in obs, n

# posters: where the plan puts them, the plan's size, UVs inside their rectangle
assert sorted(posters) == [p[0] for p in plan.POSTERS]
fix = [doc["tape"]["uv"]] + [p["uv"] for p in doc["pins"]]
inside = lambda uv, r, e=1e-4: (uv[:, 0] >= r[0] - e) & (uv[:, 0] <= r[2] + e) & (uv[:, 1] >= r[1] - e) & (uv[:, 1] <= r[3] + e)
for (name, wall, c, zc, w, h, tilt), slot in zip(plan.POSTERS, doc["slots"]):
    o = obs[name]
    assert slot["node"] == name and o.data.materials[0].name == "posters"
    want = {"left": (x0, c, zc), "right": (x1, c, zc), "front": (c, y1, zc), "back": (c, y0, zc)}[wall]
    assert (o.matrix_world.translation - Vector(want)).length < 1e-4, (name, tuple(o.matrix_world.translation))
    uv = uvs(o)
    sheet = inside(uv, slot["uv"])
    assert all(sheet[i] or any(inside(uv[i:i + 1], r)[0] for r in fix) for i in range(len(uv))), name + " UVs"
    lv = np.array([o.data.vertices[l.vertex_index].co for l in o.data.loops])[sheet]
    size = lv.max(0) - lv.min(0)
    assert abs(size[0] - w) < 1e-4 and abs(size[2] - h) < 1e-4, (name, size)
    assert 0.001 <= -lv[:, 1].max() and -lv[:, 1].min() <= 0.03, (name, lv[:, 1].min(), lv[:, 1].max())
    su = np.ptp(uv[sheet], axis=0)
    assert abs(su[0] - (slot["uv"][2] - slot["uv"][0])) < 1e-4 and abs(su[1] - (slot["uv"][3] - slot["uv"][1])) < 1e-4, name
    n = o.matrix_world.to_3x3() @ Vector((0, -1, 0))
    into = {"left": (1, 0, 0), "right": (-1, 0, 0), "front": (0, -1, 0), "back": (0, 1, 0)}[wall]
    assert (n - Vector(into)).length < 1e-4, (name, tuple(n))
    up = o.matrix_world.to_3x3() @ Vector((0, 0, 1))
    assert abs(math.degrees(math.acos(min(1, up.z))) - abs(tilt)) < 0.01, (name, "tilt")

# the window is open
pts, polys = [], []
for o in obs.values():
    k = len(pts)
    pts += world(o)
    polys += [tuple(k + v for v in p.vertices) for p in o.data.polygons]
tree = BVHTree.FromPolygons(pts, polys)
mid = Vector(((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2))
wc = Vector(plan.WINDOW[0])
ww, wh = plan.WINDOW[2]
for dx in (-0.49, 0, 0.49):
    for dz in (-0.49, 0, 0.49):
        t = wc + Vector((dx * ww, 0, dz * wh))
        hit = tree.ray_cast(mid, (t - mid).normalized(), 10)
        assert hit[0] is None, ("window blocked", tuple(hit[0]))
assert tree.ray_cast(mid, (wc + Vector((0.52 * ww, 0, 0)) - mid).normalized(), 10)[0] is not None

# walls, floor and ceiling face the room; all of it is inside it
for n in ("Walls", "Floor", "Ceiling"):
    o = obs[n]
    for p in o.data.polygons:
        assert (mid - o.matrix_world @ p.center).dot(o.matrix_world.to_3x3() @ p.normal) > 0, (n, p.index)
e = 1e-4
for n, o in obs.items():
    for v in world(o):
        assert x0 - e <= v.x <= x1 + e and y0 - e <= v.y <= y1 + e and z0 - e <= v.z <= z1 + e, (n, tuple(v))
door = np.array(world(obs["Door"]))
print("door reaches", round(float(door[:, 1].min() - y0), 4), "to", round(float(door[:, 1].max() - y0), 4), "m into the room")
assert door[:, 1].max() - y0 < 0.09
trim = np.array(world(obs["Trim"]))
assert max(trim[:, 0].min() - x0, x1 - trim[:, 0].max(), y1 - trim[:, 1].max(), trim[:, 1].min() - y0) < 1e-4
print("ok")
