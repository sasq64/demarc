"""Check the exported corkboard.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path[:0] = [HERE, os.path.join(HERE, "../room")]
import layout as L
import plan

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "corkboard.glb"))
bpy.context.view_layer.update()
assert [o.name for o in bpy.data.objects] == ["CorkBoard"]
ob = bpy.data.objects["CorkBoard"]
me = ob.data
pts = [ob.matrix_world @ v.co for v in me.vertices]
box = [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
print("tris", len(me.polygons), "box", [round(v, 4) for v in box])
assert len(me.polygons) <= 1000 and all(len(p.vertices) == 3 for p in me.polygons)
assert [m.name for m in bpy.data.materials] == ["CorkBoard"]
assert sorted(tuple(i.size) for i in bpy.data.images if i.size[0]) == [(L.SIZE, L.SIZE)] * 3
at, _, want = plan.CORKBOARD
assert all(abs(a - b) < 1e-5 for a, b in zip(box, want)), (box, want)
# On the window wall, under the shelf's board and between its brackets.
assert abs(at[1] - plan.ROOM[3]) < 1e-6
assert at[2] + want[5] < plan.SHELF[0][2] - plan.SHELF_TOP[2] and at[2] + want[4] > plan.DESK_TOP[2]
assert abs(at[0] - plan.SHELF[0][0]) + want[1] < 0.435
# The cork is where the plan has it, and all of it faces the room.
x0, x1, y, z0, z1 = plan.CORK
for x in (x0 + 0.001, 0.0003, x1 - 0.001):
    for z in (z0 + 0.001, 0.0004, z1 - 0.001):
        hit, to, n, _ = ob.ray_cast(Vector((x, -1, z)), Vector((0, 1, 0)))
        assert hit and abs(to.y - y) < 1e-5 and n.y < -0.99, (x, z, hit, to, n)
for x, z in ((0.391, 0), (-0.391, 0), (0.001, 0.241), (0.001, -0.241)):
    hit, to, n, _ = ob.ray_cast(Vector((x, -1, z)), Vector((0, 1, 0)))
    assert hit and abs(to.y - want[2]) < 1e-5 and n.y < -0.99, (x, z, hit, to, n)
assert all(0 <= c <= 1 for l in me.uv_layers[0].data for c in l.uv)
print("ok")
