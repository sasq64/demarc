"""Check the exported recchair.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

BOX = (-0.22, 0.22, -0.23, 0.23, 0.0, 0.86)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "recchair.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
print("meshes", [o.name for o in obs], "tris", tris, "box", [round(v, 4) for v in box],
      "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert [o.name for o in obs] == ["Chair"] and tuple(obs[0].location) == (0, 0, 0)
assert 1000 <= tris <= 1800, tris
assert [m.name for m in bpy.data.materials] == ["RecChair"]
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert L.SIZE == 1024 and len([i for i in bpy.data.images if i.size[0]]) == 3
assert all(tuple(i.size) == (L.SIZE, L.SIZE) for i in bpy.data.images if i.size[0])
e = 1e-5
assert all(BOX[2 * i] - e <= box[2 * i] and box[2 * i + 1] <= BOX[2 * i + 1] + e for i in range(3)), "outside the box"
assert abs(box[0] + box[1]) < 1e-4 and abs(box[2] + box[3]) < 1e-4, "the origin is not under the middle"
# Four feet on the floor, and nothing below it.
assert abs(box[4]) < e
feet = {(p.x > 0, p.y > 0) for p in pts if p.z < 1e-4}
assert len(feet) == 4, feet
# The seat: its top at 0.45 at the front edge, and with its frame under a table's apron at 0.62.
front = [p.z for p in pts if p.y > box[3] - 0.03]
assert abs(max(front) - 0.45) < 1e-4, max(front)
posts = max(p.y for p in pts if p.z > 0.66)
assert posts <= (L.Y0 + L.LEG_D) / 1000 + e, "the back is forward of the posts"
assert max(p.z for p in pts if p.y > (L.Y0 + L.LEG_D) / 1000 + 0.001) < 0.62
assert all(p.y <= L.post_front(p.z * 1000) / 1000 + e for p in pts if p.z > 0.66), "a slat is forward of the posts"
uv = [l.uv for o in obs for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
print("ok")
