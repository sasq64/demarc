"""Check party.glb and its lightmaps: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan as P

UNLIT = {"glow"}
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "party.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
mats = lambda o: {s.material.name.split(".")[0] for s in o.material_slots if s.material}
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
print("meshes", len(obs), "triangles", tris, "materials", sorted({m for o in obs for m in mats(o)}))
assert tris < 72000
assert {m for o in obs for m in mats(o)} == {"floor", "brick", "roof", "gear", "desk", "glow"}
assert all(max(abs(s - 1) for s in o.scale) < 1e-5 for o in bpy.data.objects), "scaled nodes"
for mat in bpy.data.materials:
    bsdf = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    assert bsdf.inputs["Base Color"].is_linked, mat.name  # minimarc takes what has a base colour texture

world = lambda o: [o.matrix_world @ v.co for v in o.data.vertices]
x0, x1, y0, y1, z0, eaves = P.HALL
E = 0.01
for o in obs:
    pts = np.array(world(o))
    assert pts[:, 0].min() >= x0 - E and pts[:, 0].max() <= x1 + E and pts[:, 1].min() >= y0 - E and pts[:, 1].max() <= y1 + E, o.name
    assert pts[:, 2].min() >= z0 - E and pts[:, 2].max() <= P.RIDGE + E, o.name
    # Under the roof.
    assert (pts[:, 2] <= eaves + (P.RIDGE - eaves) * (1 - np.abs(pts[:, 0]) / x1) + E).all(), o.name
    if not mats(o) <= UNLIT:
        assert len(o.data.uv_layers) == 2, o.name
        uv = np.empty(len(o.data.loops) * 2, np.float32)
        o.data.uv_layers[1].data.foreach_get("uv", uv)
        assert uv.min() >= 0 and uv.max() <= 1, o.name

sizes = set()
for name in ("wash", "screens", "big"):
    img = bpy.data.images.load(os.path.join(HERE, "textures", f"party_light_{name}.png"))
    sizes.add(tuple(img.size))
print("lightmaps", sizes)
assert len(sizes) == 1 and len(set(sizes.pop())) == 1


def tree(obs):
    pts, polys = [], []
    for o in obs:
        n = len(pts)
        pts += world(o)
        polys += [tuple(n + v for v in p.vertices) for p in o.data.polygons]
    return BVHTree.FromPolygons(pts, polys)


# Nothing of the hall is between the eyes and the big screen, nor in the picture's plane.
hall = tree(obs)
big, (w, h) = P.SCREEN
for seat in (Vector(P.SEAT), Vector(P.FLOOR_SEAT)):
    for i in range(13):
        for j in range(10):
            to = Vector(big) + Vector(((i / 12 - 0.5) * w, 0, (j / 9 - 0.5) * h))
            hit = hall.ray_cast(seat, (to - seat).normalized(), (to - seat).length - 0.05)
            assert hit[0] is None, ("in the way of the picture", tuple(to), tuple(hit[0]))
# The seat's table is where the room's desk is from its eyes, and bare where the keyboard and the monitor go.
dx0, dx1, dy0, dy1, top = P.DESK
desk = next(o for o in obs if mats(o) == {"desk"})
tops = np.array([p for p in world(desk) if abs(p.z - top) < 1e-4])
seat = Vector(P.SEAT)
print("the seat's table:", tops.min(0).round(3), tops.max(0).round(3), "eyes above it:", round(seat.z - top, 3))
assert np.allclose(tops.min(0)[:2], (dx0, dy0), atol=1e-3) and np.allclose(tops.max(0)[:2], (dx1, dy1), atol=1e-3)
assert abs(seat.z - top - 0.46) < 1e-6 and abs(dy0 - seat.y - 0.48) < 1e-6
# And so is the table of the seat on the floor, which has a top under all of it.
fx, fy, fz = P.FLOOR_SEAT
floor_desk = (fx - P.TABLE[0] / 2, fx + P.TABLE[0] / 2, fy + 0.48, fy + 0.48 + P.TABLE[1], P.TABLE[2])
assert abs(fz - P.TABLE[2] - 0.46) < 1e-6
for x0, x1, y0, y1, top in (P.DESK, floor_desk):
    for x in np.linspace(x0 + 0.05, x1 - 0.05, 19):
        for y in np.linspace(y0 + 0.05, y1 - 0.05, 9):
            assert hall.ray_cast(Vector((x, y, top + 0.6)), Vector((0, 0, -1)), 0.598)[0] is None, ("on a seat's table", x, y)
            assert hall.ray_cast(Vector((x, y, top + 0.6)), Vector((0, 0, -1)), 0.602)[0] is not None, ("no table", x, y)
# The eyes are clear of everything.
for seat in (P.SEAT, P.FLOOR_SEAT):
    near = hall.find_nearest(Vector(seat))
    print("nearest to the eyes, m:", round(near[3], 3))
    assert near[3] > 0.4
print("ok")
