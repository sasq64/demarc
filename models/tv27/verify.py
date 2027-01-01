"""Check tv27.glb: blender -b --python-exit-code 1 -P verify.py"""

import json
import os
import struct
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

path = os.path.join(HERE, "tv27.glb")
with open(path, "rb") as f:
    f.read(12)
    n, _ = struct.unpack("<I4s", f.read(8))
    gltf = json.loads(f.read(n))
names = [n["name"] for n in gltf["nodes"]]
assert sorted(names) == ["LED_Power", "Screen", "TV"], names
root = gltf["nodes"][gltf["scenes"][0]["nodes"][0]]
assert root["name"] == "TV" and len(gltf["scenes"][0]["nodes"]) == 1
assert all("scale" not in n for n in gltf["nodes"]), "a node is scaled"
mats = {m["name"]: m for m in gltf["materials"]}
assert sorted(mats) == ["Screen", "tv27", "tv27_Led"], sorted(mats)
assert "baseColorTexture" not in mats["Screen"]["pbrMetallicRoughness"]
img = lambda m, k: gltf["textures"][k["index"]]["source"]
assert img(mats["tv27"], mats["tv27"]["pbrMetallicRoughness"]["baseColorTexture"]) == img(mats["tv27_Led"], mats["tv27_Led"]["pbrMetallicRoughness"]["baseColorTexture"])
for k in ("normalTexture", "occlusionTexture"):
    assert k in mats["tv27"], k
assert len(mats["tv27_Led"]["extras"]["emissive_on"]) == 3

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=path)
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
tris, lo, hi = {}, Vector((9, 9, 9)), Vector((-9, -9, -9))
for o in obs.values():
    assert all(abs(s - 1) < 1e-6 for s in o.matrix_world.to_scale()), o.name
    o.data.calc_loop_triangles()
    tris[o.name] = len(o.data.loop_triangles)
    for v in o.data.vertices:
        p = o.matrix_world @ v.co
        lo, hi = Vector(map(min, lo, p)), Vector(map(max, hi, p))
print("triangles", tris, sum(tris.values()))
assert 2500 <= sum(tris.values()) <= 5000
print("box mm", [round(c * 1000, 1) for c in lo], [round(c * 1000, 1) for c in hi])
assert lo.z > -1e-5, "below what it stands on"
assert abs(lo.z) < 2e-4, "stands on its base"
assert lo.x >= -.40 and hi.x <= .40 and lo.y >= -.26 and hi.y <= .26 and hi.z <= .62, "outside its box"
size = [(hi.x - lo.x) * 1000, (hi.z - lo.z) * 1000, (hi.y - lo.y) * 1000]
assert all(abs(a - b) < 1.0 for a, b in zip(size, L.SIZE)), size
assert abs(lo.x + hi.x) < 1e-3 and abs(lo.y + hi.y) < 1e-3, "origin under the middle of the footprint"
assert abs(lo.y * 1000 - L.FRONT) < .1, "the front faces -Y"

# The picture: its rectangle, its UVs, and nothing in front of it
s = obs["Screen"]
xs = [(s.matrix_world @ v.co) * 1000 for v in s.data.vertices]
w, h = L.SCREEN
assert abs(min(p.x for p in xs) - (L.SCREEN_X - w)) < .05 and abs(max(p.x for p in xs) - (L.SCREEN_X + w)) < .05
assert abs(min(p.z for p in xs) - (L.SCREEN_Z - h)) < .05 and abs(max(p.z for p in xs) - (L.SCREEN_Z + h)) < .05
assert abs(w / h - 4 / 3) < .01
uv = s.data.uv_layers[0].data
for lp in s.data.loops:
    p = xs[lp.vertex_index]
    u, v = uv[lp.index].uv
    assert abs(u - (p.x - L.SCREEN_X + w) / (2 * w)) < 1e-4 and abs(v - (p.z - L.SCREEN_Z + h) / (2 * h)) < 1e-4, (u, v, p)
assert all(p.normal.y < 0 for p in s.data.polygons), "the picture faces the front"
assert min(p.y for p in xs) > L.FRONT, "the glass is behind the mask"
tv = obs["TV"]
pts = [tv.matrix_world @ v.co for v in tv.data.vertices]
bvh = BVHTree.FromPolygons(pts, [tuple(p.vertices) for p in tv.data.polygons])
sb = BVHTree.FromPolygons([p / 1000 for p in xs], [tuple(p.vertices) for p in s.data.polygons])
for i in range(-20, 21):
    for j in range(-20, 21):
        x, z = L.SCREEN_X + i / 20 * (w - 1), L.SCREEN_Z + j / 20 * (h - 1)
        if (w - abs(x - L.SCREEN_X) < L.SCREEN_R) and (h - abs(z - L.SCREEN_Z) < L.SCREEN_R):
            continue
        o = Vector((x / 1000, -1, z / 1000))
        hit, glass = bvh.ray_cast(o, Vector((0, 1, 0))), sb.ray_cast(o, Vector((0, 1, 0)))
        assert glass[0] is not None
        assert hit[0] is None or hit[0].y > glass[0].y, ("covered", x, z)

# Seen from outside, no face of the set shows its back
allp = pts + [p / 1000 for p in xs]
faces = [tuple(p.vertices) for p in tv.data.polygons] + [tuple(len(pts) + v for v in p.vertices) for p in s.data.polygons]
bvh = BVHTree.FromPolygons(allp, faces)
bad = 0
for k in range(6):
    d = Vector(((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))[k])
    a, b = Vector((d.y, d.z, d.x)), Vector((d.z, d.x, d.y))
    for i in range(-60, 61):
        for j in range(-60, 61):
            o = Vector((0, 0, .26)) - d + (a * i + b * j) * .0071
            hit = bvh.ray_cast(o, d)
            if hit[0] is not None and hit[1].dot(d) > .01:
                hit = bvh.ray_cast(o + (a + b) * 3e-5, d)
            if hit[0] is not None and hit[1].dot(d) > .01:
                bad += 1
                if bad < 9:
                    print("back face", tuple(round(1000 * c) for c in hit[0]), tuple(d))
print("back faces", bad)
assert not bad
led = obs["LED_Power"]
assert abs(led.matrix_world.translation.x * 1000 - L.LED[0]) < .01
print("OK")
