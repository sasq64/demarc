"""Check the exported nightstand.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "nightstand.glb"))
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
names = ["Nightstand", "Drawer_1", "Drawer_2", "Drawer_3"]
assert sorted(obs) == sorted(names), sorted(obs)
count = {n: sum(len(p.vertices) - 2 for p in obs[n].data.polygons) for n in names}
tris = sum(count.values())
world = lambda n: [obs[n].matrix_world @ v.co for v in obs[n].data.vertices]
bounds = lambda pts: [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
print("tris", count, "all", tris, "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert 1500 <= tris <= 4000
assert len(bpy.data.materials) == 1
assert all(tuple(i.size) == (L.SIZE, L.SIZE) for i in bpy.data.images if i.size[0]) and len([i for i in bpy.data.images if i.size[0]]) == 3
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert all(o.parent == obs["Nightstand"] for n, o in obs.items() if n != "Nightstand")
assert obs["Nightstand"].matrix_world.translation.length < 1e-6

# The size, drawers shut: the carcass alone is the 590 x 440 x 600 box, and only the handles stand out of it.
HANDLE = (L.HANDLE_OUT - (L.FACE + L.D / 2)) / 1000
box = bounds(world("Nightstand"))
print("carcass box", [round(v, 4) for v in box])
for got, want in zip(box, (-L.W / 2, L.W / 2, -L.D / 2, L.D / 2, 0, L.H)):
    assert abs(got - want / 1000) < 1e-3, (got, want)
whole = bounds([p for n in names for p in world(n)])
print("whole box", [round(v, 4) for v in whole], "handles stand out %.1f mm" % (HANDLE * 1000))
assert abs(whole[2] - (box[2] - HANDLE)) < 1e-3 and all(abs(whole[i] - box[i]) < 1e-3 for i in (0, 1, 3, 4, 5))
assert whole[4] > -1e-6, "below the floor"

# Each drawer: origin in the middle of its front face, its box inside the opening shut and out, clear of the others.
eps = 1e-5
for i in range(3):
    n = "Drawer_%d" % (i + 1)
    o = obs[n]
    want = Vector(L.origin(i)) / 1000
    assert (o.matrix_world.translation - want).length < 1e-6, n
    pts = world(n)
    b = bounds(pts)
    top, flat, bottom = (v / 1000 for v in L.DRAWERS[i])
    assert abs(b[5] - top) < 1e-4 and abs(b[4] - bottom) < 1e-4 and abs((b[4] + b[5]) / 2 - want.z) < 1e-4, n
    # the front and all behind it stay inside the opening
    assert b[0] >= -L.OPEN_X / 1000 + eps and b[1] <= L.OPEN_X / 1000 - eps, n
    assert b[4] >= L.ZO0 / 1000 + eps and b[5] <= L.ZO1 / 1000 - eps, n
    assert b[3] <= L.IN_BACK / 1000 - eps, n + " in the back"
    # only the handle stands out of the strips' plane
    assert all(abs(p.x) <= L.HANDLE_X / 1000 + eps for p in pts if p.y < L.FRONT / 1000 + eps), n + " stands out of the strips"
    # out by its travel, some of the box is still in the carcass
    assert b[3] - L.TRAVEL / 1000 > L.FRONT / 1000 + 0.08, n + " falls out"
    # the box behind the front is lower than the front and clear of the drawer above and below
    back = bounds([p for p in pts if p.y > (L.FACE + L.FRONT_T) / 1000 + eps])
    assert back[5] < top - 0.005 and back[4] > flat + 0.002, n
    if i:
        above = bounds(world("Drawer_%d" % i))
        assert b[5] < above[4] - 0.001, n + " touches the one above"

# Nothing of a drawer pokes through the carcass's shell when shut: every vertex is inside the plan outline.
outline = L.ring(L.LIP, L.R - L.LIP)
def inside(x, y):
    c = False
    for (x0, y0), (x1, y1) in zip(outline, outline[1:] + outline[:1]):
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            c = not c
    return c
for n in names[1:]:
    assert all(inside(p.x * 1000, p.y * 1000) for p in world(n) if abs(p.x) > L.HANDLE_X / 1000 + eps), n

# With a drawer out one does not see through: the opening has its five inside faces.
me = obs["Nightstand"].data
inner = [p for p in me.polygons if all(abs(me.vertices[v].co.x) <= L.OPEN_X / 1000 + eps and L.ZO0 / 1000 - eps <= me.vertices[v].co.z <= L.ZO1 / 1000 + eps
                                      and me.vertices[v].co.y >= L.FRONT / 1000 - eps for v in p.vertices)]
dirs = {tuple(round(c) for c in p.normal) for p in inner}
assert dirs >= {(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)}, dirs
uv = [l.uv for o in obs.values() for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
print("ok")
