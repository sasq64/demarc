"""Check bigscreen.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "bigscreen.glb"))
bpy.context.view_layer.update()
frame, screen = bpy.data.objects["Bigscreen"], bpy.data.objects["Screen"]
assert all(max(abs(s - 1) for s in o.scale) < 1e-5 for o in bpy.data.objects), "scaled nodes"
tris = sum(len(p.vertices) - 2 for p in frame.data.polygons)
pts = np.array([frame.matrix_world @ v.co for v in frame.data.vertices])
print("triangles", tris, "from", pts.min(0).round(3), "to", pts.max(0).round(3))
assert tris < 4000
assert [m.name for m in frame.data.materials] == ["bigscreen"] and [m.name for m in screen.data.materials] == ["Screen"]
assert abs(pts[:, 2].min() - L.FLOOR) < 1e-4, "it stands on the stage"
inside = pts[np.abs(pts[:, 0]) <= L.PICTURE[0] / 2]
assert inside[:, 1].min() > -1e-4, "nothing but the plates is in front of the picture's plane"
sp = np.array([screen.matrix_world @ v.co for v in screen.data.vertices])
w, h = L.PICTURE
assert np.allclose(sp.min(0), (-w / 2, 0, -h / 2), atol=1e-4) and np.allclose(sp.max(0), (w / 2, 0, h / 2), atol=1e-4)
# The opening is open: the app draws its picture there, under what it draws of the model.
tree = BVHTree.FromPolygons([tuple(p) for p in pts], [tuple(p.vertices) for p in frame.data.polygons])
for x in np.linspace(-w / 2 + 0.01, w / 2 - 0.01, 25):
    for z in np.linspace(-h / 2 + 0.01, h / 2 - 0.01, 19):
        assert tree.ray_cast(Vector((x, -5, z)), Vector((0, 1, 0)), 20)[0] is None, ("in the opening", x, z)
print("ok")
