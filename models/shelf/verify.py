"""Check the exported shelf.glb: blender -b --python-exit-code 1 -P verify.py"""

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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "shelf.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
print("meshes", [o.name for o in obs], "tris", tris, "box", [round(v, 4) for v in box],
      "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert [o.name for o in obs] == ["Shelf"] and tuple(obs[0].location) == (0, 0, 0)
assert tris <= 300 and [m.name for m in bpy.data.materials] == ["Shelf"]
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert L.SIZE == 1024 and len([i for i in bpy.data.images if i.size[0]]) == 3
assert all(tuple(i.size) == (L.SIZE, L.SIZE) for i in bpy.data.images if i.size[0])
lim, e = plan.SHELF[2], 1e-5
assert all(lim[2 * i] - e <= box[2 * i] and box[2 * i + 1] <= lim[2 * i + 1] + e for i in range(3)), "outside plan.SHELF"
# The board is the plan's, its top is where things stand, and it is on the wall.
w, d, t = plan.SHELF_TOP
assert max(abs(a - b) for a, b in zip((L.W / 1000, L.D / 1000, L.T / 1000), (w, d, t))) < 1e-9
assert abs(box[1] - box[0] - w) < e and abs(box[3] - box[2] - d) < e and abs(box[5]) < e and abs(box[3]) < e
ends = [p.z for p in pts if abs(p.x) > max(L.BRACKET_X) / 1000 + 0.05]  # clear of the brackets
assert abs(min(ends) + t) < e, "the board's thickness"
flat = [p for p in pts if p.z > -1e-5]
assert min(p.x for p in flat) < -w / 2 + 0.003 and max(p.x for p in flat) > w / 2 - 0.003 and min(p.y for p in flat) < -d + 0.003
# Where the plan hangs it: inside the room, on the window wall, over the monitor and the seat's eyes.
at = plan.SHELF[0]
room = [at[i // 2] + box[i] for i in range(6)]
assert all(plan.ROOM[2 * i] - e <= room[2 * i] and room[2 * i + 1] <= plan.ROOM[2 * i + 1] + e for i in range(3)), "outside the room"
assert abs(room[3] - plan.ROOM[3]) < e, "not on the wall"
assert room[4] > 1.15, "too low"
uv = [l.uv for o in obs for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
print("ok")
