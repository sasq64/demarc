"""Check the exported bookcase.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "room"))
sys.dont_write_bytecode = True
import layout as L
import plan

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "bookcase.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
print("meshes", [o.name for o in obs], "tris", tris, "box", [round(v, 4) for v in box],
      "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert [o.name for o in obs] == ["Bookcase"] and tuple(obs[0].location) == (0, 0, 0)
assert tris <= 1000 and len(bpy.data.materials) == 1
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert all(tuple(i.size) == (L.SIZE, L.SIZE) for i in bpy.data.images if i.size[0])
lim, e = plan.BOOKCASE[2], 1e-5
assert all(lim[2 * i] - e <= box[2 * i] and box[2 * i + 1] <= lim[2 * i + 1] + e for i in range(3)), "outside plan.BOOKCASE"
# It stands clear of the skirting board, and of the curtain.
x0, y1 = plan.BOOKCASE[0][0] + box[0], plan.BOOKCASE[0][1] + box[3]
assert x0 >= plan.ROOM[0] + plan.SKIRTING[1], "in the skirting board"
assert y1 <= plan.ROOM[3] - 0.16, "in the curtain"
# The books' shelf is where the plan has it.
assert abs(L.SHELVES[L.BOOKS] / 1000 - plan.BOOK_SHELF) < 1e-6
uv = [l.uv for o in obs for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
print("ok")
