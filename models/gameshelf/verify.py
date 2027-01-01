"""Check the exported gameshelf.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bmesh
import bpy
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "gameshelf.glb"))
bpy.context.view_layer.update()
obs = [o for o in bpy.data.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in obs for p in o.data.polygons)
pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
box = [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
print("meshes", [o.name for o in obs], "tris", tris, "box", [round(v, 4) for v in box],
      "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert [o.name for o in obs] == ["GameShelf"] and tuple(obs[0].location) == (0, 0, 0)
assert 400 <= tris <= 900 and [m.name for m in bpy.data.materials] == ["GameShelf"]
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert len([i for i in bpy.data.images if i.size[0]]) == 3
assert all(tuple(i.size) == (L.SIZE, L.SIZE) for i in bpy.data.images if i.size[0])
e = 1e-5
lim = (-0.80, 0.80, -0.20, 0.20, 0.0, 0.85)
assert all(lim[i] - e <= box[i] <= lim[i] + e for i in range(6)), "not the box 1.60 x 0.40 x 0.85"
# The top is flat at 0.85, out to 3 mm from its edges.
flat = [p for p in pts if p.z > 0.85 - e]
fb = [f(p[i] for p in flat) for i in range(2) for f in (min, max)]
assert fb[0] < -0.797 and fb[1] > 0.797 and fb[2] < -0.197 and fb[3] > 0.197, "the top is not flat"
# The plinth is set back, and the top is over the sides.
assert max(abs(p.x) for p in pts if p.z < 0.8) <= 0.79 + e and min(p.y for p in pts if p.z < 0.8) >= -0.19 - e
# The bays are clear, each at least 0.76 wide and 0.33 high, and a shelf's top is under each.
assert len(L.BAYS) == 4
o = obs[0]
tree = BVHTree.FromPolygons([tuple(o.matrix_world @ v.co) for v in o.data.vertices], [tuple(p.vertices) for p in o.data.polygons])
for bay in L.BAYS:
    b = [v / 1000 for v in bay]
    print("bay", b, "clear %.3f x %.3f x %.3f" % (b[1] - b[0], b[3] - b[2], b[5] - b[4]))
    assert b[1] - b[0] >= 0.76 - e and b[5] - b[4] >= 0.33 and b[3] - b[2] >= 0.27
    bm = bmesh.new()
    g = 0.0005
    for v in bmesh.ops.create_cube(bm, size=1.0)["verts"]:
        # from in front of the case, so that nothing stands in the opening either
        lo, hi = (b[0] + g, b[2] - 0.05, b[4] + g), (b[1] - g, b[3] - g, b[5] - g)
        v.co = [(lo[i] + hi[i]) / 2 + v.co[i] * (hi[i] - lo[i]) for i in range(3)]
    assert not tree.overlap(BVHTree.FromBMesh(bm)), "something in a bay"
    bm.free()
    # the floor of the bay is there, flat, 3 mm inside its edges
    for x in (b[0] + 0.003, b[1] - 0.003):
        for y in (b[2] + 0.004 + 0.003, b[3] - 0.003):
            hit = tree.ray_cast((x, y, b[4] + 0.1), (0, 0, -1))
            assert hit[0] is not None and abs(hit[0].z - b[4]) < e, "no shelf under a bay"
hit = tree.ray_cast((0.3, -1, 0.04), (0, 1, 0))[0]
assert abs(hit.y - (-0.20 + 0.01 + 0.03)) < e, "the plinth"
assert [s / 1000 for s in L.SHELVES] == [0.105, 0.475]
uv = [l.uv for o in obs for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
print("ok")
