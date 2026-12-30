"""Check the exported lamp.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(HERE, "../room"))
import plan

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "lamp.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [round(f(p[i] for p in pts), 4) for i in range(3) for f in (min, max)]
mats = sorted(m.name for m in bpy.data.materials)
images = sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0])
chain = []
o = bpy.data.objects["Bulb"]
while o:
    chain.append(o.name)
    o = o.parent
b = bpy.data.objects["Bulb"].matrix_world.translation
s = bpy.data.objects["Shade"].matrix_world.to_3x3().col[2]
print("tris", tris, "box", box, "materials", mats, "images", images)
print("bulb", [round(v, 4) for v in b], "shade axis", [round(-v, 4) for v in s])
assert tris <= 6000
assert mats == ["bulb", "lamp"]
assert [o.data.materials[0].name for o in obs if o.name != "Bulb"] == ["lamp"] * 4
assert bpy.data.objects["Bulb"].data.materials[0].name == "bulb"
assert chain == ["Bulb", "Shade", "Arm_Upper", "Arm_Lower", "Base", "Lamp"], chain
assert all(max(abs(c - 1) for c in o.scale) < 1e-5 for o in bpy.data.objects), "a node is scaled"
assert all(size == (1024, 1024) for _, size in images) and len(images) == 3
want = plan.LAMP[2]
e = 1e-4
assert all(box[i] >= want[i] - e for i in (0, 2, 4)) and all(box[i] <= want[i] + e for i in (1, 3, 5)), (box, want)
