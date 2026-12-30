"""Check the exported tac2.glb: blender -b --python-exit-code 1 -P verify.py"""

import json
import math
import os
import struct
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

PATH = os.path.join(HERE, "tac2.glb")
data = open(PATH, "rb").read()
doc = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
assert len(doc["materials"]) == 1
prims = [p for m in doc["meshes"] for p in m["primitives"]]
assert len(prims) == 4 and all({"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= set(p["attributes"]) for p in prims)
assert all("scale" not in n and "rotation" not in n for n in doc["nodes"])
nodes = {n["name"]: n for n in doc["nodes"]}
assert set(nodes) == {"TAC_2", "Joystick_Body", "Stick", "Button_Left", "Button_Right"}
assert nodes["Button_Left"]["translation"][0] < 0 < nodes["Button_Right"]["translation"][0]
assert nodes["Button_Left"]["translation"][2] < 0, "the buttons are away from the user, at -Z"
at = nodes["Stick"]["translation"]
assert abs(at[0]) < 1e-6 and abs(at[2]) < 1e-6 and abs(at[1] - L.PIVOT / 1000) < 1e-6
clips = {}
for a in doc["animations"]:
    (ch,) = a["channels"]
    clips[a["name"]] = (doc["nodes"][ch["target"]["node"]]["name"], ch["target"]["path"])
    acc = doc["accessors"][a["samplers"][0]["input"]]
    assert acc["min"] == [0.0] and abs(acc["max"][0] - .2) < 1e-6
want = {"Stick_" + w: ("Stick", "rotation") for w in L.WAYS} | {"Fire_Left": ("Button_Left", "translation"), "Fire_Right": ("Button_Right", "translation")}
assert clips == want, clips
print("clips", sorted(clips))
print("vertices", sum(doc["accessors"][p["attributes"]["POSITION"]]["count"] for p in prims))

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PATH)
sc = bpy.context.scene
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}


def play(o, name):
    """Where a clip takes its node, halfway through."""
    acts = [s.action for t in o.animation_data.nla_tracks for s in t.strips] + [o.animation_data.action]
    act = next(a for a in acts if a and a.name == name)
    for t in o.animation_data.nla_tracks:
        t.mute = True
    o.animation_data.action = act
    if act.slots:
        o.animation_data.action_slot = act.slots[0]
    a, b = act.frame_range
    out = []
    for f in (a, (a + b) / 2, b):
        sc.frame_set(int(f), subframe=f % 1)
        out.append(o.matrix_world.copy())
    assert (out[0].translation - out[2].translation).length < 1e-7
    return out[1]


stick = obs["Stick"]
for way, (x, y) in L.WAYS.items():
    m = play(stick, "Stick_" + way)
    top = m.to_3x3() @ Vector((0, 0, 1))
    n = math.hypot(x, y)
    want = Vector((x / n * math.sin(L.TILT), y / n * math.sin(L.TILT), math.cos(L.TILT)))
    assert (top - want).length < 1e-4, (way, top, want)
    assert (m.translation - Vector((0, 0, L.PIVOT / 1000))).length < 1e-6
for side in ("Left", "Right"):
    o = obs["Button_" + side]
    m = play(o, "Fire_" + side)
    sc.frame_set(0)
    assert abs((o.matrix_world.translation.z - m.translation.z) * 1000 - L.PRESS) < 1e-3
for o in obs.values():
    rest = Vector(nodes[o.name].get("translation", (0, 0, 0)))
    o.animation_data_clear()
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = Quaternion()
    o.location = (rest.x, -rest.z, rest.y)
bpy.context.view_layer.update()

tris = {n: sum(len(p.vertices) - 2 for p in o.data.polygons) for n, o in obs.items()}
sizes = {i.name: tuple(i.size) for i in bpy.data.images if i.size[0]}
print("triangles", tris, sum(tris.values()), "images", sizes)
assert sum(tris.values()) < 8000
assert len(sizes) == 3 and all(w == h and w & (w - 1) == 0 for w, h in sizes.values())


def world(o, m=None):
    m = m or o.matrix_world
    return [m @ v.co for v in o.data.vertices], [tuple(p.vertices) for p in o.data.polygons]


allp = [p for o in obs.values() for p in world(o)[0]]
lo, hi = ([round(1000 * f(p[i] for p in allp), 2) for i in range(3)] for f in (min, max))
print("box mm", lo, hi)
assert abs(lo[2]) < .05, "stands on the table"
assert abs(hi[0] - L.W) < .1 and abs(lo[0] + L.W) < .1 and abs(hi[2] - L.BALL_Z - L.BALL_R) < .1

# Leaning, the shaft and its collar stay clear of the dome; the boot under them is meant to sit in its hole
body = BVHTree.FromPolygons(*world(obs["Joystick_Body"]))
me = stick.data
rise = math.sqrt(L.BOOT_R ** 2 - L.COLLAR_R ** 2) / 1000 - 1e-5
keep = [tuple(p.vertices) for p in me.polygons if all(me.vertices[v].co.z > rise for v in p.vertices)]
assert 400 < len(keep) < len(me.polygons)
gap = 1e9
for way, to in L.WAYS.items():
    for k in range(5):
        m = Matrix.Translation(stick.matrix_world.translation) @ Quaternion(L.tilt_axis(*to), L.TILT * k / 4).to_matrix().to_4x4()
        pts = [m @ v.co for v in me.vertices]
        hit = BVHTree.FromPolygons(pts, keep).overlap(body)
        assert not hit, (way, k, len(hit))
    for f in keep:
        for v in f:
            near = body.find_nearest(pts[v])
            gap = min(gap, near[3])
print("the stick leans %.0f degrees, and then clears the dome by %.2f mm" % (math.degrees(L.TILT), gap * 1000))
assert gap > .0008

# The buttons go down inside their rims without touching them. Under the rim the top is whole, and they pass through it unseen
bp, bf = world(obs["Joystick_Body"])
rims = BVHTree.FromPolygons(bp, [f for f in bf if any(bp[v].z > (L.H + .01) / 1000 for v in f)])
for side in ("Left", "Right"):
    o = obs["Button_" + side]
    for k in range(5):
        m = Matrix.Translation((0, 0, -L.PRESS / 1000 * k / 4)) @ o.matrix_world
        assert not BVHTree.FromPolygons(*world(o, m)).overlap(rims), (side, k)
    top = max((m @ v.co).z for v in o.data.vertices) * 1000
    assert top > L.H + L.BEZEL_H, "a pressed button still stands above its rim"

# Seen from outside, no face shows its back
pts, faces = [], []
for o in obs.values():
    p, f = world(o)
    faces += [tuple(len(pts) + i for i in t) for t in f]
    pts += p
bvh = BVHTree.FromPolygons(pts, faces)
bad = shot = 0
for x in range(-2, 3):
    for y in range(-2, 3):
        for z in range(-2, 3):
            if max(abs(x), abs(y), abs(z)) != 2:
                continue
            d = Vector((x, y, z)).normalized()
            a = d.orthogonal().normalized()
            b = d.cross(a)
            for i in range(-40, 41):
                for j in range(-40, 41):
                    p = Vector((0, 0, .055)) - d * .5 + (a * i + b * j) * .0023
                    hit = bvh.ray_cast(p, d)
                    shot += hit[0] is not None
                    if hit[0] is not None and hit[1].dot(d) > .02:
                        bad += 1
                        if bad < 9:
                            print("back face", [round(1000 * c, 1) for c in hit[0]], tuple(d))
print("rays that hit", shot, "back faces", bad)
assert not bad
print("OK")
