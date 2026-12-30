"""Check the exported walllamp.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(HERE, "../room"))
sys.path.insert(0, HERE)
import layout as L
import plan

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "walllamp.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [round(f(p[i] for p in pts), 4) for i in range(3) for f in (min, max)]
mats = sorted(m.name for m in bpy.data.materials)
images = sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0])
root, glow = bpy.data.objects["WallLamp"], bpy.data.objects["WallLamp_Glow"]
b = glow.matrix_world.translation
bulb, axis, half = L.light()
print("tris", tris, "box", box, "materials", mats, "images", images)
print("bulb", [round(v, 4) for v in b], "shade axis", [round(v, 4) for v in axis], "half-angle", round(half, 1))
assert tris <= 1500
assert sorted(o.name for o in bpy.data.objects) == ["WallLamp", "WallLamp_Glow"]
assert glow.parent == root and root.parent is None
assert mats == ["WallLamp"] and all(len(o.data.materials) == 1 for o in obs)
assert all(max(abs(c - 1) for c in o.scale) < 1e-5 for o in bpy.data.objects), "a node is scaled"
assert root.matrix_world.translation.length < 1e-6
assert all(size == (512, 512) for _, size in images) and len(images) == 3
assert (b - Vector(bulb) / 1000).length < 1e-5
r = max((glow.matrix_world @ v.co - b).length for v in glow.data.vertices)
assert r < 0.04, "the glow node holds more than the bulb"
assert half >= 55 and abs(b.y - 0.40) <= 0.01 and -0.10 <= b.z <= -0.05
# the bulb is inside the shade: nothing of it below the rim's plane
a = Vector(axis)
rim = Vector(L.on_axis(L.SH_LEN)) / 1000
assert all((glow.matrix_world @ v.co - rim).dot(a) < 0 for v in glow.data.vertices)
want = plan.WALL_LAMP[2]
e = 1e-4
assert all(box[i] >= want[i] - e for i in (0, 2, 4)) and all(box[i] <= want[i] + e for i in (1, 3, 5)), (box, want)
