"""Check the exported desk.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "room"))
import layout as L
import plan

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "desk.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
names = sorted(o.name for o in obs)
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
print("meshes", names, "tris", tris, "box", [round(v, 4) for v in box],
      "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert names == ["Desk_Body", "Drawer_1", "Drawer_2", "Drawer_3"]
root = bpy.data.objects["Desk"]
assert all(o.parent is root for o in obs) and tuple(root.location) == (0, 0, 0)
assert tris <= 6000 and len(bpy.data.materials) == 1
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert all(tuple(i.size) == (2048, 2048) for i in bpy.data.images if i.size[0])
lim, e = plan.DESK[2], 1e-5
assert all(lim[2 * i] - e <= box[2 * i] and box[2 * i + 1] <= lim[2 * i + 1] + e for i in range(3)), "outside plan.DESK"
assert box[4] >= -e, "below the floor"

w, d, z = plan.DESK_TOP
body = bpy.data.objects["Desk_Body"]
top = [v.co for v in body.data.vertices if v.co.z > z - 1e-5]
assert abs(max(v.co.z for v in body.data.vertices) - z) < 1e-5 and abs(box[5] - z) < 1e-5
assert min(v.x for v in top) < -w / 2 + 0.006 and max(v.x for v in top) > w / 2 - 0.006
assert min(v.y for v in top) < -d / 2 + 0.006 and max(v.y for v in top) > d / 2 - 0.006

x0, x1, h = (v / 1000 for v in L.KNEE)
for o in obs:
    for p in o.data.polygons:
        vs = [o.matrix_world @ o.data.vertices[i].co for i in p.vertices]
        if all(v.z < h - e for v in vs):
            assert max(v.x for v in vs) <= x0 + e or min(v.x for v in vs) >= x1 - e, f"{o.name} is in the knee room"

# drawers slide out along -Y without leaving their slot
for i, o in enumerate(sorted((o for o in obs if o.name.startswith("Drawer")), key=lambda o: o.name)):
    z0, z1 = (v / 1000 for v in L.DRAWERS[i])
    zs = [(o.matrix_world @ v.co).z for v in o.data.vertices]
    assert z0 - e <= min(zs) and max(zs) <= z1 + e, o.name
uv = [l.uv for o in obs for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
print("ok")
