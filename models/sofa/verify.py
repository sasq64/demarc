"""Check the exported sofa.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "sofa.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
names = sorted(o.name for o in bpy.data.objects)
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = np.array([o.matrix_world @ v.co for o in obs for v in o.data.vertices])
lo, hi = pts.min(0), pts.max(0)
images = sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0])
print("nodes", names, "tris", tris)
print("box", lo.round(4), hi.round(4))
print("materials", [m.name for m in bpy.data.materials], "images", images)
assert names == ["Sofa"], names
assert 4000 <= tris <= 7000, tris
assert [m.name for m in bpy.data.materials] == ["Sofa"] and all(len(o.data.materials) == 1 for o in obs)
assert all(tuple(round(s, 5) for s in o.scale) == (1, 1, 1) for o in bpy.data.objects), "scaled node"
assert all(tuple(round(v, 5) for v in o.matrix_world.translation) == (0, 0, 0) for o in bpy.data.objects), "origin"
assert len(images) == 3 and all(s == (L.TEX, L.TEX) for _, s in images), images
e = 1e-4
assert lo[0] >= -L.W / 2 - e and hi[0] <= L.W / 2 + e and lo[1] >= -L.D / 2 - e and hi[1] <= L.D / 2 + e, "outside its box"
assert hi[2] <= L.H + L.OVER + e, "too high"
assert lo[2] >= -1e-6, "below the floor"
uv = np.array([d.uv[:] for o in obs for d in o.data.uv_layers[0].data])
assert uv.min() >= 0 and uv.max() <= 1
# the seat: the cushions' top along their front edge, between the arms
front = pts[(np.abs(pts[:, 0]) < L.INNER - 0.01) & (pts[:, 1] > -0.40) & (pts[:, 1] < -0.33)]
seat = front[:, 2].max()
mid = pts[(np.abs(pts[:, 0]) < L.INNER - 0.01) & (np.abs(pts[:, 1] + 0.12) < 0.1)][:, 2].max()
arm = pts[np.abs(pts[:, 0]) > L.INNER + 0.05][:, 2].max()
print(f"seat at its front edge {seat:.3f}, at the crown {mid:.3f}, arms {arm:.3f}, top {hi[2]:.3f}")
assert abs(seat - L.SEAT_Z) < 0.012, seat
assert abs(arm - L.ARM_H) < 0.005, arm
assert abs(hi[0] - lo[0] - L.W) < 0.004 and abs(hi[1] - lo[1] - L.D) < 0.012 and hi[2] > L.H - 0.015, "smaller than its box"
print("ok")
