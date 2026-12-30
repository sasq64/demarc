"""Check the exported atari1050.glb: blender -b --python-exit-code 1 -P verify.py"""

import math
import os
import sys

import bpy
from mathutils import Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "atari1050.glb"))
for o in bpy.data.objects:
    o.animation_data_clear()
latch = bpy.data.objects["Latch"]
latch.rotation_mode = "QUATERNION"
latch.rotation_quaternion = Quaternion()
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
tris = sum(len(p.vertices) - 2 for o in obs.values() for p in o.data.polygons)
mm = lambda o: [o.matrix_world @ v.co * 1000 + Vector((0, L.D / 2, 0)) for v in o.data.vertices]  # in layout.py's axes
span = lambda pts: [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
box = span([p for o in obs.values() for p in mm(o)])
print("meshes", sorted(obs), "tris", tris, "box", [round(v, 1) for v in box], "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert sorted(obs) == ["Drive", "Latch", "Led_Drive", "Led_Power"]
assert tris <= 4000
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert abs(box[4]) < 1e-3, "not on the table"
assert abs(box[1] - box[0] - L.W) < .5 and abs(box[5] - L.H) < .1, "not its size"
assert box[2] > L.INSET[4] - L.ARM[2] - L.GRIP[3] - .1 and box[3] < L.D + .1, "not its length"
assert sorted(m.name for m in bpy.data.materials) == ["1050", "1050_Led_Drive", "1050_Led_Power"]
uv = [l.uv for o in obs.values() for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
assert [a.name for a in bpy.data.actions] == ["Latch_Shut"] or len(bpy.data.actions) == 1

# The latch turns about its own origin, and shuts the slot only when it is turned
pivot = latch.matrix_world.translation * 1000
assert abs(pivot.x - L.PIVOT[0]) < 1e-3 and abs(pivot.z - L.PIVOT[1]) < 1e-3
slot = L.SLOT
crosses = lambda pts: any(slot[0] < p.x < slot[1] and p.z < slot[2] for p in pts)
open_ = mm(latch)
assert not crosses(open_), "the open latch is over the slot"
latch.rotation_quaternion = Quaternion((0, 1, 0), L.SHUT)
bpy.context.view_layer.update()
shut = mm(latch)
assert crosses(shut), "the shut latch does not reach over the slot"
assert all(p.y < L.INSET[4] for p in shut + open_), "the latch is in the bezel"
ins = L.INSET
assert all(ins[0] < p.x < ins[1] and ins[2] < p.z < ins[3] for p in shut + open_ if p.y > 0), "the latch sweeps through the lip or the panel"
pod, led = L.POD, L.DRIVE_LED
assert all(p.z > pod[3] + 5 for p in shut + open_), "the latch reaches the power switch's pod"
assert all(abs(p.x - led[0]) > led[2] + 1 or abs(p.z - led[1]) > led[2] + 1 for p in shut + open_), "the latch covers the busy light"
for k in range(1, 12):
    latch.rotation_quaternion = Quaternion((0, 1, 0), L.SHUT * k / 12)
    bpy.context.view_layer.update()
    assert all(ins[0] < p.x < ins[1] and ins[2] < p.z < ins[3] for p in mm(latch) if p.y > 0), "the latch sweeps through the lip on its way"

# A disk goes straight in, through the slot, and stays inside the case
a, b = (bpy.data.objects[n] for n in ("Disk_Slot", "Disk"))
way = (b.matrix_world.translation - a.matrix_world.translation) * 1000
assert abs(way.x) < 1e-3 and abs(way.z) < 1e-3 and abs(way.y - (L.DISK_Y[1] - L.DISK_Y[0])) < 1e-3
for e in (a, b):
    q = e.matrix_world.to_quaternion()
    assert (q @ Vector((0, 1, 0)) - Vector((0, -1, 0))).length < 1e-5 and (q @ Vector((0, 0, 1)) - Vector((0, 0, 1))).length < 1e-5, "the label does not come last, face up"
at = b.matrix_world.translation * 1000 + Vector((0, L.D / 2, 0))
h = L.DISK / 2
assert slot[0] < at.x - h and at.x + h < slot[1] and slot[2] < at.z and at.z + L.DISK_T < slot[3], "the disk does not fit the slot"
assert at.y - h > L.INSET[4] and at.y + h < L.D - 20 and at.x + h < L.HW - L.STEP - 3, "the disk is not inside"
print("ok")
