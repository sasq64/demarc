"""Check the exported spectrum.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
from mathutils import Matrix
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "spectrum.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
keys = [o for o in obs if o.name.startswith("Key_")]
body = bpy.data.objects["Spectrum_Body"]
kb = bpy.data.objects["Keyboard"]
root = bpy.data.objects["Spectrum"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [body.matrix_world @ v.co for v in body.data.vertices]
lo = [min(p[i] for p in pts) for i in range(3)]
size = [round(1000 * (max(p[i] for p in pts) - lo[i]), 2) for i in range(3)]
print("meshes", len(obs), "keys", len(keys), "tris", tris, "size mm", size, "materials", [m.name for m in bpy.data.materials],
      "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
names = {"Key_" + c for c in "0123456789QWERTYUIOPASDFGHJKLZXCVBNM"} | {"Key_ENTER", "Key_CAPS_SHIFT", "Key_SYMBOL_SHIFT", "Key_SPACE"}
assert {o.name for o in keys} == names and len(keys) == 40 and len(obs) == 41
assert {m.name for m in bpy.data.materials} == {"Spectrum"}
assert all(len(p.vertices) == 3 for o in obs for p in o.data.polygons)
assert tris < 25000
# 233 x 144 x 30 mm, the 30 from the table, feet included
assert all(abs(a - b) <= 1 for a, b in zip(size, (L.W, L.DEPTH, L.H))), size
assert body.parent.name == "Spectrum" and kb.parent.name == "Spectrum" and all(o.parent is kb for o in keys)
assert all(tuple(round(s, 5) for s in o.scale) == (1, 1, 1) for o in keys + [body, kb])
assert all(abs(v) < 1e-6 for o in keys for v in o.rotation_quaternion[1:]), "keys share the Keyboard axes"
# the Keyboard is tilted with the faceplate, about X only
tilt = (root.matrix_world.inverted() @ kb.matrix_world).to_euler()
assert abs(tilt.x - L.TILT) < 1e-4 and abs(tilt.y) < 1e-6 and abs(tilt.z) < 1e-6, tuple(tilt)
zmin = min((o.matrix_world @ v.co).z for o in obs for v in o.data.vertices)
assert zmin > -1e-5 and abs(lo[2]) < 1e-5, zmin
T = L.TRAVEL / 1000


def tree(o, dz=0.0):
    m = o.parent.matrix_world @ Matrix.Translation(o.location) @ Matrix.Translation((0, 0, dz))
    return BVHTree.FromPolygons([m @ v.co for v in o.data.vertices], [tuple(p.vertices) for p in o.data.polygons])


bt = BVHTree.FromPolygons(pts, [tuple(p.vertices) for p in body.data.polygons])
up, dn = {o.name: tree(o) for o in keys}, {o.name: tree(o, -T) for o in keys}
hits = []
for a in keys:
    for label, t in (("rest", up[a.name]), ("pressed", dn[a.name])):
        if t.overlap(bt):
            hits.append((a.name, label, "case"))
        for b in keys:
            if b is not a and (t.overlap(up[b.name]) or t.overlap(dn[b.name])):
                hits.append((a.name, label, b.name))
    # in the Keyboard frame: a pressed key still stands above the faceplate and stays inside its hole
    zs = [v.co.z + a.location.z - T for v in a.data.vertices]
    assert max(zs) > 0.001 and min(zs) > -L.POCKET / 1000, a.name
print("collisions", hits)
assert not hits
print("OK")
