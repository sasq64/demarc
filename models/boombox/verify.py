"""Check the exported boombox.glb: blender -b --python-exit-code 1 -P verify.py"""

import math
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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "boombox.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
print("meshes", [o.name for o in obs], "tris", tris, "box", [round(v, 4) for v in box],
      "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert [o.name for o in obs] == ["Boombox"] and tuple(obs[0].location) == (0, 0, 0)
assert tris <= 4000 and len(bpy.data.materials) == 1
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert all(tuple(i.size) == (L.SIZE, L.SIZE) for i in bpy.data.images if i.size[0])
at, turn, lim = plan.BOOMBOX
e = 1e-5
assert all(lim[2 * i] - e <= box[2 * i] and box[2 * i + 1] <= lim[2 * i + 1] + e for i in range(3)), "outside plan.BOOMBOX"
assert abs(box[4]) < e, "not on the table"
# Turned as the plan has it, it is on the desk, beside the monitor and off the walls.
c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
room = [(at[0] + c * p.x - s * p.y, at[1] + s * p.x + c * p.y, p.z) for p in pts]
(dx, dy, _), _, desk = plan.DESK
low = [p for p in room if p[2] < 0.01]
assert all(dx + desk[0] <= x <= dx + desk[1] and dy + desk[2] <= y <= dy + desk[3] for x, y, _ in low), "its feet are off the desk"
assert max(x for x, _, _ in room) < plan.ROOM[1] - 0.01 and max(y for _, y, _ in room) < plan.ROOM[3] - 0.01, "in a wall"
assert min(x for x, _, _ in room) > plan.MONITOR[0][0] + plan.MONITOR[1][1] + 0.005, "in the monitor"
uv = [l.uv for o in obs for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
print("ok")
