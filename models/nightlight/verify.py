"""Check the exported nightlight.glb: blender -b --python-exit-code 1 -P verify.py"""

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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "nightlight.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [round(f(p[i] for p in pts), 4) for i in range(3) for f in (min, max)]
mats = sorted(m.name for m in bpy.data.materials)
images = sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0])
root, glow = bpy.data.objects["NightLight"], bpy.data.objects["NightLight_Glow"]
g = glow.matrix_world.translation
gp = [glow.matrix_world @ v.co for v in glow.data.vertices]
radius = max((p - g).length for p in gp)
print("tris", tris, "box", box, "materials", mats, "images", images)
print("glow", [round(v, 4) for v in g], "radius", round(max(Vector((p.x, p.y)).length for p in gp), 4), "farthest", round(radius, 4))
assert tris <= 500
assert all(len(p.vertices) == 3 for o in obs for p in o.data.polygons)
assert sorted(o.name for o in bpy.data.objects) == ["NightLight", "NightLight_Glow"]
assert glow.parent == root and root.parent is None
assert mats == ["NightLight"] and all(o.data.materials[0].name == "NightLight" for o in obs)
assert all(max(abs(c - 1) for c in o.scale) < 1e-5 for o in bpy.data.objects), "a node is scaled"
assert root.matrix_world.translation.length < 1e-6
assert all(size == (256, 256) for _, size in images) and len(images) == 3, images
want = plan.NIGHT_LIGHT[2]
e = 1e-4
assert all(box[i] >= want[i] - e for i in (0, 2, 4)) and all(box[i] <= want[i] + e for i in (1, 3, 5)), (box, want)
assert box[4] >= -e
assert abs(box[0] - want[0]) < e, "the cord ends at the box's side"
assert min(p.z for p in gp) > g.z - 0.05 and abs(g.x) + abs(g.y) < 1e-6 and abs(g.z - L.GLOW_Z / 1000) < 1e-5
# shut from below and all around: every ray out of the bulb meets the shade
inv = glow.matrix_world.inverted()
for d in [(0, 0, -1), (0.5, 0.2, -1), (-0.7, 0.6, -1), (1, 0, 0), (0, 1, 0.5), (0, 0, 1), (0.9, -0.9, -1)]:
    assert glow.ray_cast(inv @ g, Vector(d).normalized())[0], d
