"""Check the exported reclamps.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "reclamps.glb"))
bpy.context.view_layer.update()
D = bpy.data.objects
obs = [o for o in D if o.type == "MESH"]
count = {o.name: sum(len(p.vertices) - 2 for p in o.data.polygons) for o in obs}
tris = sum(count.values())
mats = sorted(m.name for m in bpy.data.materials)
images = sorted((i.name, tuple(i.size)) for i in bpy.data.images if i.size[0])
print("tris", tris, count, "materials", mats, "images", images)
assert 2000 <= tris <= 4500, tris
assert sorted(o.name for o in D) == sorted(["RecLamps"] + list(L.NODES) + [n + "_Glow" for n in L.NODES])
assert mats == ["RecLamps"] and all(len(o.data.materials) == 1 for o in obs)
assert all(max(abs(c - 1) for c in o.scale) < 1e-5 for o in D), "a node is scaled"
assert len(images) == 3 and all(size == (2048, 2048) for _, size in images)
root = D["RecLamps"]
assert root.type == "EMPTY" and root.parent is None and root.matrix_world.translation.length < 1e-6


def box_of(nodes):
    """In the lamp's own frame, metres."""
    inv = nodes[0].matrix_world.inverted()
    pts = [inv @ (o.matrix_world @ v.co) for o in nodes for v in o.data.vertices]
    return [round(f(q[i] for q in pts), 4) for i in range(3) for f in (min, max)]


def within(box, want):
    e = 1e-4
    return all(box[i] >= want[i] - e for i in (0, 2, 4)) and all(box[i] <= want[i] + e for i in (1, 3, 5))


# the box each lamp must stay in, and the least it must reach in z
WANT = {
    "Pendant": ((-0.225, 0.225, -0.225, 0.225, -0.90, 0.0), (-0.90, 0.0)),
    "Table_Lamp": ((-0.16, 0.16, -0.16, 0.16, 0.0, 0.57), (0.0, 0.53)),
    "Floor_Lamp": ((-0.20, 0.20, -0.20, 0.20, 0.0, 1.57), (0.0, 1.53)),
    "Stair_Light": ((-0.08, 0.08, 0.0, 0.16, -0.08, 0.08), (-0.06, 0.06)),
}
SHADE = {"Pendant": (0.40, 0.45, 0.20, 0.25), "Table_Lamp": (0.29, 0.31, 0.21, 0.23), "Floor_Lamp": (0.37, 0.39, 0.25, 0.28),
         "Stair_Light": (0.13, 0.14, 0.13, 0.14)}
for name in L.NODES:
    o, g = D[name], D[name + "_Glow"]
    assert o.parent == root and g.parent == o, name
    assert (o.matrix_world.translation - Vector(L.STAND[name])).length < 1e-6, name
    assert o.matrix_world.to_3x3().is_orthogonal and (o.matrix_world.to_quaternion().angle < 1e-5), name
    box, (want, (zlo, zhi)) = box_of([o, g]), WANT[name]
    gb = box_of([g])
    bulb = Vector(L.BULB[name]) / 1000
    print(name, "box", box, "glow origin", [round(v, 4) for v in g.location], "glow box", [round(v + bulb[i // 2], 4) for i, v in enumerate(gb)])
    assert within(box, want), (name, box, want)
    assert box[4] <= zlo + 2e-3 and box[5] >= zhi, (name, box)
    assert (g.location - bulb).length < 1e-6, name
    w0, w1, h0, h1 = SHADE[name]
    assert w0 <= gb[1] - gb[0] <= w1 and h0 <= gb[5] - gb[4] <= h1, (name, gb)
    # the bulb's place is free: nothing of the file nearer than BULB_CLEAR
    at = o.matrix_world @ bulb
    for m in obs:
        bvh = BVHTree.FromPolygons([m.matrix_world @ v.co for v in m.data.vertices], [tuple(p.vertices) for p in m.data.polygons])
        hit = bvh.find_nearest(at)
        assert hit[3] >= L.BULB_CLEAR / 1000 - 1e-5, (name, m.name, hit[3])
    # and it is inside the shade: a ray sideways from it meets the glow node's inner face
    inv = g.matrix_world.inverted()
    for d in ((1, 0, 0), (-1, 0, 0), (0, 0.3, 1) if name == "Stair_Light" else (0, 1, 0)):
        ok, _, n, _ = g.ray_cast(inv @ at, Vector(d).normalized())
        assert ok and (n.dot(Vector(d)) < 0) == (name != "Stair_Light"), (name, d)  # the globe is a closed shell
assert abs(box_of([D["Pendant"], D["Pendant_Glow"]])[4] + 0.90) < 1e-4  # the rim
assert box_of([D["Stair_Light"], D["Stair_Light_Glow"]])[2] > -1e-5
print("ok")
