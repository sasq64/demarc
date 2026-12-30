"""Check the exported atarist.glb: blender -b --python-exit-code 1 -P verify.py"""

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

PATH = os.path.join(HERE, "atarist.glb")
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PATH)
bpy.context.view_layer.update()
D = bpy.data.objects
obs = [o for o in D if o.type == "MESH"]
keys = [o for o in obs if o.name.startswith("Key_")]
root, body, kb, fn, btn = D["AtariST"], D["AtariST_Body"], D["Keyboard"], D["Function"], D["Button_Eject"]
leds = [D["LED_Power"], D["LED_Floppy"]]
count = lambda os_: sum(len(p.vertices) - 2 for o in os_ for p in o.data.polygons)
tris = count(obs)
pts = [body.matrix_world @ v.co for v in body.data.vertices]
lo = [min(p[i] for p in pts) for i in range(3)]
size = [round(1000 * (max(p[i] for p in pts) - lo[i]), 2) for i in range(3)]
allz = [(o.matrix_world @ v.co).z for o in obs for v in o.data.vertices]
images = [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]]
print("meshes", len(obs), "keys", len(keys), "tris", tris, "of which keys", count(keys), "body", count([body]), "body size mm", size,
      "top of keys mm", round(max(allz) * 1000, 1), "materials", sorted(m.name for m in bpy.data.materials), "images", images)

main = {"Key_" + k[0] for k in L.KEYS}
func = {"Key_" + k[0] for k in L.FKEYS}
want = {"Key_" + c for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"} | {"Key_KP_%d" % i for i in range(10)} | {"Key_" + n for n in (
    "ESC MINUS EQUALS BACKQUOTE BACKSPACE TAB LBRACKET RBRACKET RETURN DELETE CTRL SEMICOLON QUOTE BACKSLASH LSHIFT RSHIFT COMMA PERIOD "
    "SLASH ALT SPACE CAPS_LOCK HELP UNDO INSERT CLR_HOME UP DOWN LEFT RIGHT KP_LPAREN KP_RPAREN KP_DIVIDE KP_MULTIPLY KP_MINUS KP_PLUS "
    "KP_ENTER KP_PERIOD INTL_LEFT").split()}
assert main == want and func == {"Key_F%d" % i for i in range(1, 11)}, main ^ want
assert {o.name for o in keys if o.parent is kb} == main and {o.name for o in keys if o.parent is fn} == func
assert {o.name for o in D} == main | func | {"AtariST", "AtariST_Body", "Keyboard", "Function", "Button_Eject", "Drive_Flap", "LED_Power", "LED_Floppy"}
flap = D["Drive_Flap"]
assert flap.parent is root and body.parent is root and btn.parent is root and kb.parent is root and fn.parent is root and root.parent is None
assert leds[0].parent is kb and leds[1].parent is fn
assert {m.name for m in bpy.data.materials} == {"AtariST", "LED_Power", "LED_Floppy"}
assert all([m.name for m in o.data.materials] == [o.name if o in leds else "AtariST"] for o in obs)
assert all(len(p.vertices) == 3 for o in obs for p in o.data.polygons)
assert tris < 24000
assert sorted(s for _, s in images) == [(2048, 2048), (2048, 2048), (4096, 4096)]
assert abs(size[0] - L.W) <= 1 and abs(size[1] - L.DEPTH) <= 1 and abs(size[2] - L.H) <= 1, size
assert abs(lo[0] + L.HW / 1000) < 1e-3 and abs(lo[1]) < 1e-4, lo
assert all(tuple(round(s, 5) for s in o.scale) == (1, 1, 1) for o in D)
unturned = [o for o in D if o not in (kb, fn)]
assert all(abs(v) < 1e-6 for o in unturned for v in o.rotation_quaternion[1:]), "only Keyboard and Function are turned"
for node, a in ((kb, L.KB_TILT), (fn, L.LEDGE_TILT)):
    tilt = (root.matrix_world.inverted() @ node.matrix_world).to_euler()
    assert abs(tilt.x - a) < 1e-4 and abs(tilt.y) < 1e-6 and abs(tilt.z) < 1e-6, tuple(tilt)
assert min(allz) > -1e-5 and abs(lo[2]) < 1e-5, min(allz)

# the LEDs' materials: the power light on, the drive's off, both saying what on is
raw = open(PATH, "rb").read()
doc = json.loads(raw[20:20 + struct.unpack_from("<I", raw, 12)[0]])
mats = {m["name"]: m for m in doc["materials"]}
assert max(mats["LED_Power"].get("emissiveFactor", [0])) > 0 and max(mats["LED_Floppy"].get("emissiveFactor", [0])) == 0
assert all(len(mats[n]["extras"]["emissive_on"]) == 3 for n in ("LED_Power", "LED_Floppy"))
assert len(doc["textures"]) == 3 and not doc.get("animations")


def travel(o):
    return (L.F_TRAVEL if o.parent is fn else L.TRAVEL) / 1000


def tree(o, d=(0, 0, 0)):
    m = o.parent.matrix_world @ Matrix.Translation(o.location) @ Matrix.Translation(d)
    return BVHTree.FromPolygons([m @ v.co for v in o.data.vertices], [tuple(p.vertices) for p in o.data.polygons])


bt = BVHTree.FromPolygons(pts, [tuple(p.vertices) for p in body.data.polygons])
up, dn = {o.name: tree(o) for o in keys}, {o.name: tree(o, (0, 0, -travel(o))) for o in keys}
hits = []
for a in keys:
    for label, t in (("rest", up[a.name]), ("pressed", dn[a.name])):
        if t.overlap(bt):
            hits.append((a.name, label, "case"))
        for b in keys:
            if b is not a and (t.overlap(up[b.name]) or t.overlap(dn[b.name])):
                hits.append((a.name, label, b.name))
    zs = [v.co.z + a.location.z - travel(a) for v in a.data.vertices]
    assert min(zs) > (L.F_FLOOR if a.parent is fn else L.WELL_FLOOR) / 1000, a.name
for label, t in (("rest", tree(btn)), ("pressed", tree(btn, (-L.BUTTON_TRAVEL / 1000, 0, 0)))):
    if t.overlap(bt):
        hits.append(("Button_Eject", label, "case"))
print("collisions", hits)
assert not hits

# a disk that is in: clear of every face, and with the case over, under, before and behind every corner
c, (dw, dl, dt) = Vector(L.DISK_AT) / 1000, [v / 2000 for v in L.DISK]
cs = [c + Vector((sx * dl, sy * dw, sz * dt)) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
box = BVHTree.FromPolygons(cs, [(0, 1, 3, 2), (4, 5, 7, 6), (0, 1, 5, 4), (2, 3, 7, 6), (0, 2, 6, 4), (1, 3, 7, 5)])
assert not box.overlap(bt), "the disk goes through the case"
for p in cs:
    for d in ((0, 0, 1), (0, 0, -1), (0, 1, 0), (0, -1, 0), (-1, 0, 0)):
        assert bt.ray_cast(p, Vector(d))[0] is not None, (p, d)
assert max(p.x for p in cs) < L.HW / 1000
# the dust flap is behind the mouth, and a disk that is in ends before it and hides it
fx = [(flap.matrix_world @ v.co).x for v in flap.data.vertices]
assert max(fx) - min(fx) < 1e-6 and fx[0] < max(p.x for p in cs) < (L.HW - L.SLOT_RIM[4]) / 1000, fx
others = [o for o in obs if o not in (body, flap)]
assert not any(box.overlap(tree(o)) for o in others if o.parent is root), "the disk meets the button"
print("disk box", [round(v * 1000, 2) for v in c], "inside")

# seen from outside, no face shows its back
allp, allf, own = [], [], []
for o in obs:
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
                    o = Vector((0, .146, .03)) - d + (a * i + b * j) * .00379
                    hit = bvh.ray_cast(o, d)
                    shot += hit[0] is not None
                    if hit[0] is not None and hit[1].dot(d) > .02:
                        hit = bvh.ray_cast(o + a * 2e-5 + b * 3e-5, d)  # not a ray along an edge
                    if hit[0] is not None and hit[1].dot(d) > .02:
                        bad += 1
                        if bad < 12:
                            print("back face", own[hit[2]], [round(1000 * c, 1) for c in hit[0]], [round(c, 2) for c in d])
print("rays that hit", shot, "back faces", bad)
assert not bad
print("OK")
