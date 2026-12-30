"""Check the exported a1200.glb: blender -b --python-exit-code 1 -P verify.py"""

import json
import os
import struct
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

LEDS = {"LED_Power", "LED_Floppy", "LED_HardDisk", "LED_CapsLock"}
KEYS = {"Key_" + k[0] for k in L.KEYS}


def read(name):
    data = open(os.path.join(HERE, name), "rb").read()
    return json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])


for name in ("a1200.glb", "a1200-ktx2.glb"):
    if not os.path.exists(os.path.join(HERE, name)):
        print("no", name)
        continue
    doc = read(name)
    prims = [(m, p) for m in doc["meshes"] for p in m["primitives"]]
    assert len(prims) == len(doc["meshes"]) == 102
    assert all({"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= set(p["attributes"]) for _, p in prims)
    nodes = {n["name"]: n for n in doc["nodes"]}
    assert set(nodes) == {"A1200", "A1200_Body", "Button_Eject", "Keyboard"} | KEYS | LEDS and "animations" not in doc
    assert all("scale" not in n for n in doc["nodes"]) and [n["name"] for n in doc["nodes"] if "rotation" in n] == ["Keyboard"]
    kids = lambda n: {doc["nodes"][i]["name"] for i in nodes[n].get("children", [])}
    assert KEYS <= kids("Keyboard") and kids("Key_CAPS_LOCK") == {"LED_CapsLock"}
    # Every material shows the same textures; each LED has its own
    mats = {m["name"]: m for m in doc["materials"]}
    assert set(mats) == {"A1200"} | LEDS
    same = [json.dumps([m["pbrMetallicRoughness"], m["normalTexture"], m["occlusionTexture"]], sort_keys=True) for m in doc["materials"]]
    assert len(set(same)) == 1 and len(doc["images"]) == 3 and not any("alphaMode" in m for m in doc["materials"])
    for n in LEDS:
        assert doc["materials"][doc["meshes"][nodes[n]["mesh"]]["primitives"][0]["material"]]["name"] == n
        assert max(mats[n]["extras"]["emissive_on"]) == 1
    print(name, "lit", {n: m["emissiveFactor"] for n, m in mats.items() if "emissiveFactor" in m},
          "vertices", sum(doc["accessors"][p["attributes"]["POSITION"]]["count"] for _, p in prims))

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "a1200.glb"))
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
keys, body = [obs[k] for k in sorted(KEYS)], obs["A1200_Body"]
tris = {n: sum(len(p.vertices) - 2 for p in o.data.polygons) for n, o in obs.items()}
sizes = {i.name: tuple(i.size) for i in bpy.data.images if i.size[0]}
faces = [tuple(p.vertices) for p in body.data.polygons]
pts = [body.matrix_world @ v.co for v in body.data.vertices]
lo, hi = ([round(1000 * f(p[i] for p in pts), 1) for i in range(3)] for f in (min, max))
print("triangles", sum(tris.values()), "keys", sum(tris[o.name] for o in keys), "box mm", lo, hi, "images", sizes)
assert sum(tris.values()) < 35000 and abs(lo[2]) < .05
assert all(w == h and w & (w - 1) == 0 for w, h in sizes.values())


def tree(o, dz=0.0):
    m = o.parent.matrix_world @ Matrix.Translation(o.location) @ Matrix.Translation((0, 0, dz))
    return BVHTree.FromPolygons([m @ v.co for v in o.data.vertices], [tuple(p.vertices) for p in o.data.polygons])


bt = BVHTree.FromPolygons(pts, faces)
up, dn = {o.name: tree(o) for o in keys}, {o.name: tree(o, -L.TRAVEL / 1000) for o in keys}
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

# Seen from outside, no face shows its back
allp, allf, own = [], [], []
for o in obs.values():
    n = len(allp)
    allp += [o.matrix_world @ v.co for v in o.data.vertices]
    allf += [tuple(n + i for i in p.vertices) for p in o.data.polygons]
    own += [o.name] * len(o.data.polygons)
bvh = BVHTree.FromPolygons(allp, allf)
bad = shot = 0
for x in range(-2, 3):
    for y in range(-2, 3):
        for z in range(-2, 3):
            if max(abs(x), abs(y), abs(z)) != 2:
                continue
            d = Vector((x, y, z)).normalized()
            a = d.orthogonal().normalized()
            b = d.cross(a)
            for i in range(-70, 71):
                for j in range(-70, 71):
                    hit = bvh.ray_cast(Vector((0, .115, .04)) - d + (a * i + b * j) * .00379, d)
                    shot += hit[0] is not None
                    if hit[0] is not None and hit[1].dot(d) > .02:
                        bad += 1
                        if bad < 12:
                            print("back face", own[hit[2]], [round(1000 * c, 1) for c in hit[0]], [round(c, 2) for c in d])
print("rays that hit", shot, "back faces", bad)
assert not bad
print("OK")
