"""Check the exported modelm.glb: blender -b -t 5 --python-exit-code 1 -P verify.py"""

import json
import os
import struct
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

PATH = os.path.join(HERE, "modelm.glb")
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PATH)
bpy.context.view_layer.update()
D = bpy.data.objects
obs = [o for o in D if o.type == "MESH"]
keys = [o for o in obs if o.name.startswith("Key_")]
root, body, kb = D["ModelM"], D["ModelM_Body"], D["Keyboard"]
LEDS = ("LED_Num", "LED_Caps", "LED_Scroll")
leds = [D[n] for n in LEDS]
count = lambda os_: sum(len(p.vertices) - 2 for o in os_ for p in o.data.polygons)
tris = count(obs)
pts = [body.matrix_world @ v.co for v in body.data.vertices]
case = [p for p in pts if p.y <= L.DEPTH / 1000 + 1e-5]  # without the plug and the cable's stub
lo = [min(p[i] for p in case) for i in range(3)]
size = [round(1000 * (max(p[i] for p in case) - lo[i]), 2) for i in range(3)]
over = round(1000 * max(p.y for p in pts), 1)
allz = [(o.matrix_world @ v.co).z for o in obs for v in o.data.vertices]
images = [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]]
print("meshes", len(obs), "keys", len(keys), "tris", tris, "of which keys", count(keys), "body", count([body]), "leds", count(leds))
print("case size mm", size, "with the cable's stub", over, "deep; top of keys mm", round(max(allz) * 1000, 1),
      "materials", sorted(m.name for m in bpy.data.materials), "images", images)

want = {"Key_" + c for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"} | {"Key_KP_%d" % i for i in range(10)} | {"Key_F%d" % i for i in range(1, 13)} | {
    "Key_" + n for n in ("ESC PRINT_SCREEN SCROLL_LOCK PAUSE BACKQUOTE MINUS EQUALS BACKSPACE TAB LBRACKET RBRACKET BACKSLASH CAPS_LOCK SEMICOLON QUOTE "
                         "RETURN LSHIFT COMMA PERIOD SLASH RSHIFT LCTRL LALT SPACE RALT RCTRL INSERT HOME PAGE_UP DELETE END PAGE_DOWN UP LEFT DOWN "
                         "RIGHT NUM_LOCK KP_DIVIDE KP_MULTIPLY KP_MINUS KP_PLUS KP_ENTER KP_PERIOD").split()}
have = {o.name for o in keys}
assert len(want) == 101 and have == want, have ^ want
assert {o.name for o in D} == want | set(LEDS) | {"ModelM", "ModelM_Body", "Keyboard"}, {o.name for o in D}
assert root.parent is None and body.parent is root and kb.parent is root and all(o.parent is kb for o in keys + leds)
assert {m.name for m in bpy.data.materials} == {"ModelM", *LEDS}
assert all([m.name for m in o.data.materials] == [o.name if o in leds else "ModelM"] for o in obs)
assert all(len(p.vertices) == 3 for o in obs for p in o.data.polygons)
assert 9000 <= tris <= 14000, tris
assert sorted(s for _, s in images) == [(2048, 2048), (2048, 2048), (4096, 4096)]
assert abs(size[0] - L.W) <= 0.5 and abs(size[1] - L.DEPTH) <= 0.5 and abs(size[2] - L.H) <= 0.5, size
assert over < 272, over
assert abs(lo[0] + L.HW / 1000) < 1e-3 and abs(lo[1]) < 1e-4, lo
assert all(tuple(round(s, 5) for s in o.scale) == (1, 1, 1) for o in D)
assert all(abs(v) < 1e-6 for o in (root, body, kb) for v in o.rotation_quaternion[1:]), "only keys and lights are turned"
assert all(abs(o.rotation_quaternion[2]) < 1e-6 and abs(o.rotation_quaternion[3]) < 1e-6 for o in keys + leds), "turned about X only"
assert min(allz) > -1e-5 and abs(lo[2]) < 1e-5, min(allz)
for k in L.KEYS:  # each key where the layout has it, leaning as the bed
    o = D["Key_" + k[0]]
    y, z = L.bed(k[2])
    assert (o.matrix_world.translation * 1000 - Vector((k[1], y, z))).length < 0.01, k[0]
    assert abs(o.matrix_world.to_euler().x - L.bed_angle(k[2])) < 1e-4, k[0]

raw = open(PATH, "rb").read()
doc = json.loads(raw[20:20 + struct.unpack_from("<I", raw, 12)[0]])
mats = {m["name"]: m for m in doc["materials"]}
assert max(mats["LED_Num"].get("emissiveFactor", [0])) > 0
assert all(max(mats[n].get("emissiveFactor", [0])) == 0 for n in LEDS[1:])
assert all(len(mats[n]["extras"]["emissive_on"]) == 3 for n in LEDS)
assert len(doc["textures"]) == 3 and len(doc["images"]) == 3 and not doc.get("animations")
assert len({m["pbrMetallicRoughness"]["baseColorTexture"]["index"] for m in doc["materials"]}) == 1


def tree(o, press=0.0):
    """The key's faces in the world, pressed along its own up."""
    m = o.matrix_world @ Matrix.Translation((0, 0, -press))
    return BVHTree.FromPolygons([m @ v.co for v in o.data.vertices], [tuple(p.vertices) for p in o.data.polygons])


T = L.TRAVEL / 1000
bt = BVHTree.FromPolygons(pts, [tuple(p.vertices) for p in body.data.polygons])
up, dn = {o.name: tree(o) for o in keys}, {o.name: tree(o, T) for o in keys}
hits = []
for a in keys:
    for label, t in (("rest", up[a.name]), ("pressed", dn[a.name])):
        if t.overlap(bt):
            hits.append((a.name, label, "case"))
        for b in keys:
            if b is not a and (t.overlap(up[b.name]) or t.overlap(dn[b.name])):
                hits.append((a.name, label, b.name))
    low = min(v.co.z for v in a.data.vertices) - T  # in the key's own axes, whose origin is on the bed
    assert low * 1000 > -L.WELL_FLOOR + 0.5, (a.name, low)
    # under every corner of the pressed skirt there is the well's floor, not the panel
    m = a.matrix_world @ Matrix.Translation((0, 0, -T))
    zmin = min(v.co.z for v in a.data.vertices)
    for v in a.data.vertices:
        if v.co.z < zmin + 1e-6:
            p = m @ v.co
            hit = bt.ray_cast(p, -(a.matrix_world.to_3x3().col[2]))
            assert hit[0] is not None and 0.0005 < hit[3] < 0.012, (a.name, hit[3])
print("collisions", hits)
assert not hits
print("OK")
