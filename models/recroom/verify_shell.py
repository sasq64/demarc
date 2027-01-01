"""Check the exported shell.glb: blender -b --python-exit-code 1 -P verify_shell.py"""

import math
import os
import random
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan as P
import shell_layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "shell.glb"))
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
x0, x1, y0, y1, z0, z1 = P.ROOM
e = 1e-4


def tris(o):
    return sum(len(p.vertices) - 2 for p in o.data.polygons)


def world(o):
    return [o.matrix_world @ v.co for v in o.data.vertices]


count = {n: tris(o) for n, o in sorted(obs.items())}
total = sum(count.values())
mats = sorted({m.name for o in obs.values() for m in o.data.materials})
print("triangles", total, count)
print("materials", mats)
print("images", sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]))
assert 6000 <= total <= 14000, total
assert len(mats) <= 5 and set(mats) == {"carpet", "panel", "ceiling", "wood"}, mats
for o in bpy.data.objects:
    assert all(abs(s - 1) < 1e-5 for s in o.scale), (o.name, tuple(o.scale))
doors = ["Cupboard_Door_%d" % (i + 1) for i in range(P.CUPBOARD[2])]
for n in ["Floor", "Walls", "Ceiling", "Shaft", "Door", "Stair", "Rail", "Trim"] + doors:
    assert n in obs, n
assert obs["Door"].parent == obs["Shaft"]

# everything is in the room's box, or in the shaft over the stair
for n, o in obs.items():
    for v in world(o):
        assert x0 - e <= v.x <= x1 + e and y0 - e <= v.y <= y1 + e and v.z >= z0 - e, (n, tuple(v))
        if v.z > z1 + e:
            assert n in ("Shaft", "Door", "Stair", "Rail"), (n, tuple(v))
            assert v.z <= P.SHAFT_TOP + e and v.x >= P.STAIR_WALL_X - e and v.y <= P.STAIR_Y[1] + e, (n, tuple(v))
for n in ["Stair", "Rail"] + doors:
    out = 0.035 if n in doors else 0.001  # a door's knob
    for v in world(obs[n]):
        assert P.STAIR_X0 - 0.11 <= v.x and P.STAIR_Y[0] - e <= v.y <= P.STAIR_Y[1] + out, (n, tuple(v))
st = world(obs["Stair"])
assert abs(max(v.z for v in st if abs(v.y - y0) < e) - (z1 + P.SLAB)) < 1e-3, "the stair reaches the floor above"
treads = sorted({round(v.z, 4) for v in st if abs(v.y - y0) < e and v.z > 0.01 and abs((v.z / P.RISE) - round(v.z / P.RISE)) < 1e-3})
assert len(treads) == P.RISERS, treads

# walls, floor and ceiling face the room, and have vertices for the light
mid = Vector(((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2))
for n in ("Walls", "Floor", "Ceiling"):
    o = obs[n]
    for p in o.data.polygons:
        assert (mid - p.center).dot(p.normal) > 0, (n, p.index)
for n in ("Walls", "Floor", "Ceiling", "Shaft", "Stair"):
    o = obs[n]
    far = 0
    for p in o.data.polygons:
        if o.data.materials[p.material_index].name != "wood":
            c = [o.data.vertices[i].co for i in p.vertices]
            far = max(far, max((c[i] - c[i - 1]).length for i in range(len(c))))
    assert far < 0.62, (n, far)

# a cupboard door's origin is on its hinge: the low, west edge, at its back
for (a, b), n in zip(L.doors(), doors):
    o = obs[n]
    t = o.matrix_world.translation
    v = world(o)
    assert abs(t.x - a) < e and abs(t.x - min(q.x for q in v)) < 1e-3, (n, tuple(t))
    assert abs(t.y - min(q.y for q in v)) < 1e-3 and abs(t.z - min(q.z for q in v)) < 1e-3, (n, tuple(t))
    assert abs(max(q.x for q in v) - b) < 1e-3
    top = max(q.z for q in v)
    assert abs(top - L.door_top(b)) < 1e-3 and top < L.nose(b) - L.STRING_DOWN, (n, top)
gaps = [b2[0] - b1[1] for b1, b2 in zip(L.doors(), L.doors()[1:])]
assert all(abs(g - 0.003) < 1e-6 for g in gaps), gaps

# nothing but the fronts of faces is seen from the room or the stair: the shaft and the cupboard are closed
pts, polys = [], []
for o in obs.values():
    k = len(pts)
    pts += world(o)
    polys += [tuple(k + v for v in p.vertices) for p in o.data.polygons]
tree = BVHTree.FromPolygons(pts, polys)
rnd = random.Random(3)
eyes = [P.SEAT, P.SOFA_SEAT, (3.6, 2.4, 1.65), (0.5, -1.0, 0.3), (2.6, -0.6, 1.0), (1.5, -2.15, 1.9), (3.0, -2.15, 3.6), (2.0, -1.9, 2.6)]
bad = 0
for eye in eyes:
    eye = Vector(eye)
    for _ in range(4000):
        d = Vector((rnd.gauss(0, 1), rnd.gauss(0, 1), rnd.gauss(0, 1))).normalized()
        for dd in (d, (d + Vector((3e-5, 2e-5, 1e-5))).normalized()):
            hit, nrm, _, dist = tree.ray_cast(eye, dd, 30)
            if hit is not None and nrm.dot(dd) < 0:
                break
        else:
            bad += 1
            if bad < 6:
                print("open or back face:", tuple(round(c, 3) for c in eye), tuple(round(c, 3) for c in d), hit and tuple(round(c, 3) for c in hit))
assert bad == 0, bad
# behind an open door: from inside the recess everything is closed too, apart from the doors' backs
eye = Vector(((P.CUPBOARD[0] + P.CUPBOARD[1]) / 2, L.SIDE_Y - 0.2, 0.3))
for _ in range(2000):
    d = Vector((rnd.gauss(0, 1), rnd.gauss(0, 1), rnd.gauss(0, 1))).normalized()
    hit, nrm, _, dist = tree.ray_cast(eye, d, 30)
    assert hit is not None and dist < 3, ("recess open", tuple(d))
print("ok")
