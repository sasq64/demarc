"""Check the exported atari800xl.glb: blender -b --python-exit-code 1 -P verify.py"""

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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "atari800xl.glb"))
bpy.context.view_layer.update()
D = bpy.data.objects
obs = [o for o in D if o.type == "MESH"]
keys = [o for o in obs if o.name.startswith("Key_")]
root, body, rocker, led, kb, con = D["Atari800XL"], D["Atari800XL_Body"], D["Power_Switch"], D["LED_Power"], D["Keyboard"], D["Console"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [body.matrix_world @ v.co for v in body.data.vertices]
lo = [min(p[i] for p in pts) for i in range(3)]
size = [round(1000 * (max(p[i] for p in pts) - lo[i]), 2) for i in range(3)]
allz = [(o.matrix_world @ v.co).z for o in obs for v in o.data.vertices]
print("meshes", len(obs), "keys", len(keys), "tris", tris, "body size mm", size, "top of keys mm", round(max(allz) * 1000, 1),
      "materials", sorted(m.name for m in bpy.data.materials), "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
main = {"Key_" + k[0] for k in L.KEYS}
cons = {"Key_" + n for n, _ in L.CONSOLE}
assert main >= {"Key_" + c for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"} and len(main) == 57
assert {o.name for o in keys if o.parent is kb} == main and {o.name for o in keys if o.parent is con} == cons
assert len(obs) == len(keys) + 3 == 65
assert {m.name for m in bpy.data.materials} == {"Atari800XL", "LED_Power"}
assert [m.name for m in led.data.materials] == ["LED_Power"] and all(m.name == "Atari800XL" for o in obs if o is not led for m in o.data.materials)
assert all(len(p.vertices) == 3 for o in obs for p in o.data.polygons)
assert tris < 25000
assert sorted(tuple(i.size) for i in bpy.data.images if i.size[0]) == [(2048, 2048), (2048, 2048), (4096, 4096)]
# 375 x 218 x 60 mm, the 60 from the table with the feet; the bus cover hangs 1.2 mm behind and below the case
assert abs(size[0] - L.W) <= 1 and abs(size[1] - L.DEPTH) <= 1 and abs(size[2] - L.H) <= 1, size
assert abs(lo[0] + L.HW / 1000) < 1e-3 and abs(lo[1]) < 1e-4, lo
assert all(o.parent is root for o in (body, rocker, led, kb, con)) and root.parent is None
assert all(tuple(round(s, 5) for s in o.scale) == (1, 1, 1) for o in obs + [root, kb, con])
assert all(abs(v) < 1e-6 for o in keys for v in o.rotation_quaternion[1:]), "keys share their parent's axes"
for node, a in ((kb, L.KB_TILT), (con, L.TILT)):
    tilt = (root.matrix_world.inverted() @ node.matrix_world).to_euler()
    assert abs(tilt.x - a) < 1e-4 and abs(tilt.y) < 1e-6 and abs(tilt.z) < 1e-6, tuple(tilt)
assert min(allz) > -1e-5 and abs(lo[2]) < 1e-5, min(allz)


def travel(o):
    return (L.CONSOLE_TRAVEL if o.parent is con else L.TRAVEL) / 1000


def tree(o, dz=0.0):
    m = o.parent.matrix_world @ Matrix.Translation(o.location) @ Matrix.Translation((0, 0, dz))
    return BVHTree.FromPolygons([m @ v.co for v in o.data.vertices], [tuple(p.vertices) for p in o.data.polygons])


bt = BVHTree.FromPolygons(pts, [tuple(p.vertices) for p in body.data.polygons])
up, dn = {o.name: tree(o) for o in keys}, {o.name: tree(o, -travel(o)) for o in keys}
hits = []
for a in keys:
    for label, t in (("rest", up[a.name]), ("pressed", dn[a.name])):
        if t.overlap(bt):
            hits.append((a.name, label, "case"))
        for b in keys:
            if b is not a and (t.overlap(up[b.name]) or t.overlap(dn[b.name])):
                hits.append((a.name, label, b.name))
    # in its parent's frame: a pressed key keeps its lower edge under the rim and above the floor
    zs = [v.co.z + a.location.z - travel(a) for v in a.data.vertices]
    floor = (L.CON_FLOOR if a.parent is con else L.WELL_FLOOR) / 1000
    assert min(zs) > floor, a.name
    assert max(zs) > (0.0045 if a.parent is kb else -0.0005), a.name  # and its top stays above the well's rim
print("collisions", hits)
assert not hits
# The rocker, off and on, stays within the walls of its hole.
for angle in (0, L.ROCKER_TURN):
    at = [rocker.matrix_world @ Matrix.Rotation(angle, 4, "X") @ v.co * 1000 for v in rocker.data.vertices]
    assert all(L.SWITCH[0] < p.x < L.SWITCH[1] and L.SWITCH[2] < p.z < L.SWITCH[3] for p in at), at
    edge = [max(p.y for p in at if (p.z > L.ROCKER_PIVOT[2]) == up) - L.DEPTH + L.REAR_IN for up in (False, True)]
    assert all(abs(a - b) < 0.35 for a, b in zip(edge, reversed(L.ROCKER) if angle else L.ROCKER)), edge
print("OK")
