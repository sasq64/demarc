"""Check the exported bed.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "../room"))
import plan

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "bed.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
names = sorted(o.name for o in bpy.data.objects)
tris = {o.name: sum(len(p.vertices) - 2 for p in o.data.polygons) for o in obs}
pts = np.array([o.matrix_world @ v.co for o in obs for v in o.data.vertices])
lo, hi = pts.min(0), pts.max(0)
images = sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0])
print("nodes", names)
print("tris", tris, "total", sum(tris.values()))
print("box", lo.round(4), hi.round(4))
print("materials", [m.name for m in bpy.data.materials], "images", images)
assert names == ["Bed", "Bed_Frame", "Mattress_Bedding", "Pillow_1", "Pillow_2"], names
assert all(o.parent and o.parent.name == "Bed" for o in obs)
assert sum(tris.values()) <= 12000
assert len(bpy.data.materials) == 1 and all(len(o.data.materials) == 1 for o in obs)
assert all(tuple(round(s, 5) for s in o.scale) == (1, 1, 1) for o in bpy.data.objects), "scaled node"
assert len(images) == 3 and all(s == (2048, 2048) for _, s in images)
b = plan.BED[2]
assert lo[0] >= b[0] and hi[0] <= b[1] and lo[1] >= b[2] and hi[1] <= b[3] and hi[2] <= b[5], "outside plan.BED"
assert lo[2] >= -1e-6, "below the floor"
uv = [np.array([d.uv[:] for d in o.data.uv_layers[0].data]) for o in obs]
assert all(u.min() >= 0 and u.max() <= 1 for u in uv)
print("ok")
