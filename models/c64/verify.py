"""Check the exported c64.glb: blender -b --python-exit-code 1 -P verify.py"""

import os

import bpy
from mathutils import Matrix
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "c64.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
keys = [o for o in obs if o.name.startswith("Key_")]
body = bpy.data.objects["C64_Body"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [body.matrix_world @ v.co for v in body.data.vertices]
size = [round(1000 * (max(p[i] for p in pts) - min(p[i] for p in pts)), 1) for i in range(3)]
print("meshes", len(obs), "keys", len(keys), "tris", tris, "size mm", size, "materials", len({m for o in obs for m in o.data.materials}),
      "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert len(keys) == 66 and len(obs) == 68 and {m.name for m in bpy.data.materials} == {"C64", "LED_Power"} and tris < 35000
assert all(tuple(round(s, 5) for s in o.scale) == (1, 1, 1) for o in keys)
assert all(abs(v) < 1e-6 for o in keys for v in o.rotation_quaternion[1:]), "keys share the Keyboard axes"


def tree(o, dz=0.0):
    m = o.parent.matrix_world @ Matrix.Translation(o.location) @ Matrix.Translation((0, 0, dz))
    return BVHTree.FromPolygons([m @ v.co for v in o.data.vertices], [tuple(p.vertices) for p in o.data.polygons])


bt = BVHTree.FromPolygons(pts, [tuple(p.vertices) for p in body.data.polygons])
up, dn = {o.name: tree(o) for o in keys}, {o.name: tree(o, -0.004) for o in keys}
hits = []
for a in keys:
    for label, t in (("rest", up[a.name]), ("pressed", dn[a.name])):
        if t.overlap(bt):
            hits.append((a.name, label, "case"))
        for b in keys:
            if b is not a and (t.overlap(up[b.name]) or t.overlap(dn[b.name])):
                hits.append((a.name, label, b.name))
print("collisions", hits)
assert not hits
