"""Check the exported window.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "window.glb"))
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
tris = {n: sum(len(p.vertices) - 2 for p in o.data.polygons) for n, o in obs.items()}
pts = {n: [o.matrix_world @ v.co for v in o.data.vertices] for n, o in obs.items()}
box = {n: [(min(p[i] for p in ps), max(p[i] for p in ps)) for i in range(3)] for n, ps in pts.items()}
outside = tris["Street"]
inside = sum(tris.values()) - outside
images = {i.name.split(".")[0]: tuple(i.size) for i in bpy.data.images if i.size[0]}
print("tris", tris, "inside", inside, "outside", outside, "total", inside + outside)
print("images", images)
for n, b in box.items():
    print("%-14s" % n, " ".join("%7.3f..%-7.3f" % c for c in b))

assert outside <= 1500 and inside <= 6500
assert {m.name for m in bpy.data.materials} == {"window", "glass", "street"}
assert [m.name for m in obs["Window_Glass"].data.materials] == ["glass"] and [m.name for m in obs["Street"].data.materials] == ["street"]
assert all(tuple(round(s, 5) for s in o.scale) == (1, 1, 1) for o in bpy.data.objects), "scaled node"
assert images == {"window_basecolor": (2048, 2048), "window_normal": (2048, 2048), "window_orm": (2048, 2048), "street_basecolor": (1024, 1024),
                  "street_emissive": (512, 512)}

e = 1e-4
room = [n for n in obs if n not in ("Street", "Window_Glass")]
for n in room:
    (x0, x1), (y0, y1), (z0, z1) = box[n]
    assert y0 >= L.LIMIT_Y - e and y1 <= L.WALL + e, n + " sticks out"
    assert z0 >= L.FLOOR - e and z1 <= L.CEIL + e and x0 >= L.ROOM_X[0] + e, n
    if n != "Radiator":
        assert all(p.z >= L.SILL_Z[0] - .02 for p in pts[n] if p.y < 0), n + " hangs below the sill"
    assert all(abs(p.x) <= L.HW + e and abs(p.z) <= L.HH + e for p in pts[n] if p.y > e), n + " is in the wall"
for n in ("Curtain_L", "Curtain_R", "Curtain_Rod"):
    assert box[n][0][0] > L.LIMIT_X[0] and box[n][0][1] <= L.LIMIT_X[1], n
(x0, x1), (y0, y1), (z0, z1) = box["Radiator"]
assert x0 >= L.RAD[0] - e and x1 <= L.RAD[1] + e and y0 >= -L.RAD[4] - e and z1 <= L.RAD[3] + e
assert all(p.x > L.RAD_X[1] for p in pts["Radiator"] if p.z < L.RAD[2] - e), "only the pipes go below the radiator"
g = box["Window_Glass"]
assert 0 < g[1][0] and g[1][1] < L.WALL
assert all(p.y >= L.WALL - .04 for p in pts["Street"] if abs(p.x) < 20 and p.z < 10), "the street reaches into the house"
assert any(abs(p.z - L.STREET_Z) < e for p in pts["Street"])

# Whatever is seen through the glass, from the seat and from anywhere a head gets, is street.
st = obs["Street"]
tree = BVHTree.FromPolygons(pts["Street"], [tuple(p.vertices) for p in st.data.polygons])
eyes = [Vector(L.SEAT)] + [Vector((x, y, z)) for x in (-.8, -.4, 0, .4, .8, 1.5) for y in (L.GLASS_Y - .3, -1.0, -2.5) for z in (-.45, 0, .3)]
n, miss = 0, []
for eye in eyes:
    for i in range(25):
        for j in range(25):
            p = Vector((g[0][0] + (g[0][1] - g[0][0]) * (i + .5) / 25, L.GLASS_Y, g[2][0] + (g[2][1] - g[2][0]) * (j + .5) / 25))
            n += 1
            if tree.ray_cast(p, (p - eye).normalized())[0] is None:
                miss.append((tuple(round(c, 2) for c in eye), tuple(round(c, 2) for c in p)))
print("rays through the glass", n, "that leave the world", len(miss), miss[:5])
assert not miss
print("OK")
