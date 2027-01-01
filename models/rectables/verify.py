"""Check the exported rectables.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "rectables.glb"))
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
tris = {n: sum(len(p.vertices) - 2 for p in o.data.polygons) for n, o in obs.items()}
print("tris", tris, sum(tris.values()), "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
assert sorted(obs) == sorted(L.PIECES), sorted(obs)
assert 2500 <= sum(tris.values()) <= 5000
assert len(bpy.data.materials) == 1 and all(len(o.data.materials) == 1 for o in obs.values())
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
imgs = [i for i in bpy.data.images if i.size[0]]
assert len(imgs) == 3 and all(tuple(i.size) == (L.SIZE, L.SIZE) for i in imgs)
root = bpy.data.objects["RecTables"]
e = 2e-5
flat = {}
for n, ((w, d, h), x) in L.PIECES.items():
    o = obs[n]
    w, d, h, x = w / 1000, d / 1000, h / 1000, x / 1000
    assert o.parent is root and max(abs(a - b) for a, b in zip(o.matrix_world.translation, (x, 0, 0))) < e, n + " is not at its place"
    assert max(abs(v) for v in o.rotation_euler) < 1e-6
    co = [v.co for v in o.data.vertices]  # about the node's own origin
    box = [f(c[i] for c in co) for i in range(3) for f in (min, max)]
    want = (-w / 2, w / 2, -d / 2, d / 2, 0, h)
    assert max(abs(a - b) for a, b in zip(box, want)) < e, (n, box)
    # the top is flat at its height, but for the rounded rim
    top = [c for c in co if c.z > h - e]
    fx, fy = max(c.x for c in top) - min(c.x for c in top), max(c.y for c in top) - min(c.y for c in top)
    rim = 2 * L.TOP_EDGE / 1000 + e
    assert fx >= w - rim and fy >= d - rim, (n, fx, fy)
    assert abs(max(c.x for c in top) + min(c.x for c in top)) < e and abs(max(c.y for c in top) + min(c.y for c in top)) < e
    up = [p for p in o.data.polygons if all(o.data.vertices[i].co.z > h - e for i in p.vertices)]
    assert up and all(p.normal.z > 0.9999 for p in up), n
    flat[n] = (fx, fy)
    uv = [l.uv for l in o.data.uv_layers[0].data]
    assert all(0 <= c <= 1 for u in uv for c in u)
print("flat tops", {n: (round(a, 4), round(b, 4)) for n, (a, b) in flat.items()})
assert flat["TV_Stand"][0] >= L.TV[0] / 1000, "the television is wider than the flat top"

# a chair at each side of the game table
free_h, free_w = (v / 1000 for v in L.GAME_FREE)
assert free_w >= L.CHAIR_W / 1000
o = obs["Game_Table"]
low, half = 9.0, free_w / 2
for p in o.data.polygons:
    vs = [o.data.vertices[i].co for i in p.vertices]
    for ax in (0, 1):  # the strip a chair at a side is pushed in along
        if min(v[ax] for v in vs) < half - e and max(v[ax] for v in vs) > -half + e:
            low = min(low, min(v.z for v in vs))
assert low >= free_h - e, "the game table's knee room: %.3f" % low
legs = [v.co for v in o.data.vertices if v.co.z < 0.3]
print("game table: free under the apron %.3f, between the legs %.3f by %.3f" % (
    low, 2 * min(abs(c.x) for c in legs), 2 * min(abs(c.y) for c in legs)))

# the lower shelves, and the TV stand open to the front
for n, z in L.SHELF_TOP.items():
    o = obs[n]
    area = sum(p.area for p in o.data.polygons if p.normal.z > 0.999 and abs(p.center.z - z / 1000) < e)
    assert area > 0.5 * L.PIECES[n][0][0] * L.PIECES[n][0][1] * 1e-6, n + " has no shelf"
o = obs["TV_Stand"]
d = L.PIECES["TV_Stand"][0][1] / 1000
for p in o.data.polygons:
    zs = [o.data.vertices[i].co.z for i in p.vertices]
    if p.normal.y < -0.99 and p.area > 0.02:
        assert p.center.y > 0.2 or max(zs) - min(zs) < 0.08, "the TV stand is shut at the front"
assert any(p.normal.y < -0.99 and p.center.y > d / 2 - 0.02 and p.area > 0.1 for p in o.data.polygons), "the TV stand has no back"
print("ok")
