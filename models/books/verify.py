"""Check the exported books.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L
from layout import plan

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "books.glb"))
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
tris = sum(len(p.vertices) - 2 for o in obs.values() for p in o.data.polygons)
print("meshes", sorted(obs), "tris", tris, "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert sorted(obs) == sorted(b[0] for b in L.BOOKS)
assert tris <= 400 and len(bpy.data.materials) == 1
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert all(tuple(i.size) == ((16, 16) if "normal" in i.name else (L.SIZE, L.SIZE)) for i in bpy.data.images if i.size[0])
(bx, by, _), _, case = plan.BOOKCASE
(dx, dy, _), _, desk = plan.DESK
e = 1e-4
boxes = {}
for name, _, w, h, t, _ in L.BOOKS:
    o = obs[name]
    own = [v.co for v in o.data.vertices]
    size = [max(p[i] for p in own) - min(p[i] for p in own) for i in range(3)]
    assert all(abs(a - b / 1000) < e for a, b in zip(size, (w, h, t))), (name, size)
    assert abs(min(p.z for p in own)) < e, name + ": its origin is not on its back cover"
    pts = [o.matrix_world @ p for p in own]
    box = boxes[name] = [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
    if name == L.ON_DESK:
        assert abs(box[4] - plan.DESK_TOP[2]) < e, name
        assert dx + desk[0] < box[0] and box[1] < dx + desk[1] and dy + desk[2] < box[2] and box[3] < dy + desk[3], name
        assert box[1] < plan.C64[0][0] - 0.23, "under the keyboard"
    else:  # on its shelf, between the boards
        assert abs(box[4] - plan.BOOK_SHELF) < e, name
        assert box[5] < plan.BOOK_SHELF + 0.3, name
        assert bx + 0.008 < box[0] and box[1] < bx + case[1] and by + case[2] + 0.018 < box[2] and box[3] < by + case[3] - 0.018, name
names = sorted(boxes)
for i, a in enumerate(names):
    for b in names[i + 1:]:
        A, B = boxes[a], boxes[b]
        assert any(A[2 * k + 1] <= B[2 * k] + 1e-6 or B[2 * k + 1] <= A[2 * k] + 1e-6 for k in range(3)), (a, b, "overlap")
uv = [l.uv for o in obs.values() for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
print("ok")
