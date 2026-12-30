"""Check the exported windowlight.glb: blender -b --python-exit-code 1 -P verify.py"""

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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "windowlight.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
count = {o.name: sum(len(p.vertices) - 2 for p in o.data.polygons) for o in obs}
tris = sum(count.values())
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [round(f(p[i] for p in pts), 4) for i in range(3) for f in (min, max)]
mats = sorted(m.name for m in bpy.data.materials)
images = sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0])
root, glow = bpy.data.objects["WindowLight"], bpy.data.objects["WindowLight_Glow"]
g = glow.matrix_world.translation
gp = [glow.matrix_world @ v.co for v in glow.data.vertices]
gbox = [round(f(p[i] for p in gp), 4) for i in range(3) for f in (min, max)]
print("tris", tris, count, "box", box, "materials", mats, "images", images)
print("glow", [round(v, 4) for v in g], "box", gbox)
assert tris <= 500
assert all(len(p.vertices) == 3 for o in obs for p in o.data.polygons)
assert sorted(o.name for o in bpy.data.objects) == ["WindowLight", "WindowLight_Glow"]
assert glow.parent == root and root.parent is None
assert mats == ["WindowLight"] and all(o.data.materials[0].name == "WindowLight" for o in obs)
assert all(max(abs(c - 1) for c in o.scale) < 1e-5 for o in bpy.data.objects), "a node is scaled"
assert all(max(abs(c) for c in o.rotation_euler) < 1e-6 for o in bpy.data.objects), "a node is turned"
assert root.matrix_world.translation.length < 1e-6
assert all(size == (256, 256) for _, size in images) and len(images) == 3, images
e = 1e-4


def inside(b, want):
    return all(b[i] >= want[i] - e for i in (0, 2, 4)) and all(b[i] <= want[i] + e for i in (1, 3, 5))


assert inside(box, plan.WINDOW_LIGHT[2]), (box, plan.WINDOW_LIGHT[2])
assert inside(gbox, plan.WINDOW_SHADE), (gbox, plan.WINDOW_SHADE)
assert (g - Vector(plan.NIGHT_BULB)).length < 1e-5 and abs(g.z - L.GLOW_Z / 1000) < 1e-5
assert abs(gbox[4] - -0.95) < e and abs(box[4] - -0.95) < e, "the shade's rim"
assert abs(box[5]) < e and abs(max(v.co.z for v in root.data.vertices)) < e, "the canopy's top is on the ceiling"
assert max(v.co.z for v in root.data.vertices if Vector((v.co.x, v.co.y)).length > 0.02) > -e
# shut below and all around: every ray out of the bulb meets the shade from inside
inv = glow.matrix_world.inverted()
dirs = [(0, 0, -1), (0, 0, 1), (1, 0, 0), (0, 1, 0)]
for i in range(400):
    z = 1 - 2 * (i + 0.5) / 400
    a = i * math.pi * (3 - math.sqrt(5))
    r = math.sqrt(1 - z * z)
    dirs.append((r * math.cos(a), r * math.sin(a), z))
for d in dirs:
    d = Vector(d).normalized()
    hit, _, n, _ = glow.ray_cast(inv @ g, d)
    if not hit or n.dot(d) <= 0:  # a ray along an edge: once more, a little aside
        d = (d + Vector((3e-4, 2e-4, 1e-4))).normalized()
        hit, _, n, _ = glow.ray_cast(inv @ g, d)
    assert hit and n.dot(d) > 0, tuple(d)
# seen from below, nothing but the plate, the inner wall and the rim: rays up into the shade from a seated eye
for dx in (-0.04, -0.02, 0, 0.02, 0.04):
    for dz in (-0.949, -0.93, -0.915):
        eye = Vector((0, -2.0, -1.2))
        d = (Vector((dx, 0.0, dz)) - eye).normalized()
        hit, _, n, _ = glow.ray_cast(inv @ eye, d)
        assert hit and n.dot(d) < 0, (dx, dz)
# no face of the root is inside out: each looks away from the axis, the flat ones down but for the collar's top
for p in root.data.polygons:
    c, n = p.center, p.normal
    assert n.dot(Vector((c.x, c.y, 0))) > -1e-6, (c[:], n[:])
    assert abs(n.z) < 0.999 or (n.z > 0) == (c.z < -0.6), (c[:], n[:])
print("ok")
