"""Check the exported trashcan.glb: blender -b --python-exit-code 1 -P verify.py"""

import math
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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "trashcan.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
ob = bpy.data.objects["TrashCan"]
me = ob.data
pts = [ob.matrix_world @ v.co for v in me.vertices]
box = [round(f(p[i] for p in pts), 4) for i in range(3) for f in (min, max)]
mats = sorted(m.name for m in bpy.data.materials)
images = sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0])
top_r = max(math.hypot(p.x, p.y) for p in pts if p.z > box[5] - 0.01)
print("tris", tris, "box", box, "top radius", round(top_r, 4), "materials", mats, "images", images)
assert tris <= 700
assert all(len(p.vertices) == 3 for p in me.polygons)
assert [o.name for o in bpy.data.objects] == ["TrashCan"] and ob.parent is None
assert mats == ["TrashCan"] and [m.name for m in me.materials] == ["TrashCan"]
assert max(abs(c - 1) for c in ob.scale) < 1e-5, "the node is scaled"
assert ob.matrix_world.translation.length < 1e-6
assert all(size == (512, 512) for _, size in images) and len(images) == 3, images
nt = me.materials[0].node_tree
bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
assert all(bsdf.inputs[s].is_linked for s in ("Base Color", "Normal", "Roughness")), "a texture is not in the material"
assert not bsdf.inputs["Emission Color"].is_linked and bsdf.inputs["Emission Strength"].default_value == 0 or \
    tuple(bsdf.inputs["Emission Color"].default_value)[:3] == (0, 0, 0)
want = plan.TRASH[2]
e = 1e-4
assert all(box[i] >= want[i] - e for i in (0, 2, 4)) and all(box[i] <= want[i] + e for i in (1, 3, 5)), (box, want)
assert box[4] >= -1e-6, "below the floor"
assert abs(box[5] - box[4] - 0.300) <= 0.001 and abs(box[5] - L.HEIGHT / 1000) <= 0.001
assert abs(top_r - 0.135) <= 0.002
# an open vessel: the bottom's inside is near the floor, nothing shuts the mouth, and one sees the bottom from above
floor = [p for p in pts if 0.003 < p.z < 0.02 and math.hypot(p.x, p.y) < 0.1]
assert len(floor) >= L.SEG, "no bottom inside"
for p in me.polygons:
    c = ob.matrix_world @ p.center
    assert not (c.z > 0.05 and math.hypot(c.x, c.y) < 0.09), "a face inside the mouth"
inv = ob.matrix_world.inverted()
for x, y in [(0.0003, 0.0002), (0.06, 0.03), (-0.08, 0.02), (0.02, -0.09), (-0.05, -0.07)]:
    hit, at, n, _ = ob.ray_cast(inv @ Vector((x, y, 0.5)), Vector((0, 0, -1)))
    assert hit and abs(at.z - L.FLOOR_Z / 1000) < 1e-4 and n.z > 0.9, (x, y, hit, at, n)
# the wall has two sides, both turned the right way
for a in (0.1, 1.7, 3.3, 5.0):
    d = Vector((math.cos(a), math.sin(a), 0))
    hit, at, n, _ = ob.ray_cast(inv @ (d * 0.5 + Vector((0, 0, 0.15))), -d)
    assert hit and n.dot(d) > 0.9, "the outside"
    hit, at2, n, _ = ob.ray_cast(inv @ Vector((0, 0, 0.15)), d)
    assert hit and n.dot(d) < -0.9, "the inside"
    assert 0.001 < (at - at2).length < 0.004, "the wall's thickness"
