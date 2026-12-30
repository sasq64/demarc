"""Check the exported diskbox525.glb: blender -b --python-exit-code 1 -P verify.py"""

import json
import math
import os
import struct
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Quaternion, Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

PATH = os.path.join(HERE, "diskbox525.glb")
MID = Vector((0, L.D / 2, 0))
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PATH)
for o in bpy.data.objects:
    o.animation_data_clear()
lid = bpy.data.objects["Lid"]
lid.rotation_mode = "QUATERNION"
lid.rotation_quaternion = Quaternion()
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
tris = {k: len(o.data.polygons) for k, o in obs.items()}
mm = lambda o: [o.matrix_world @ v.co * 1000 + MID for v in o.data.vertices]  # in layout.py's axes
span = lambda pts: [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
box = span(mm(obs["Base"]) + mm(obs["Lid"]))
images = {i.name: tuple(i.size) for i in bpy.data.images if i.size[0]}
print("tris", tris, "box", [round(v, 1) for v in box], "images", images)

# Nodes, budgets, size
assert sorted(obs) == ["Base", "Label", "Lid", "Standin"]
assert sorted(o.name for o in bpy.data.objects if o.type == "EMPTY") == ["DiskBox525", "Slot_First", "Slot_Last"]
root = bpy.data.objects["DiskBox525"]
assert all(o.parent is root for o in bpy.data.objects if o is not root) and root.matrix_world.translation.length < 1e-9
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert tris["Base"] + tris["Lid"] <= 2500 and tris["Standin"] == L.CAPACITY * L.K and L.K <= 12
assert abs(box[4]) < 1e-3, "not on the table"
assert abs(box[5] - L.H - L.PADS[-1]) < .1 and abs(box[0] + L.HW + L.PIN[1]) < .1 and abs(box[1] - L.HW - L.PIN[1]) < .1, "not its size"
assert abs(box[2] + L.GRIP[2]) < .1 and abs(box[3] - L.D) < .1, "not its size"
assert images == {"diskbox525_basecolor": (L.SIZE,) * 2, "diskbox525_normal": (L.SIZE // 2,) * 2, "diskbox525_orm": (L.SIZE // 2,) * 2, "diskbox525_label": (512, 256)}, images
uv = [l.uv for k in ("Base", "Standin") for l in obs[k].data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
assert len(bpy.data.actions) == 1
hinge = lid.matrix_world.translation * 1000 + MID
assert (hinge - Vector((0, *L.HINGE))).length < 1e-3, "the lid's origin is not on the hinge"

# The file itself: materials, and the stand-in's triangles in disk order
with open(PATH, "rb") as f:
    f.read(12)
    n, _ = struct.unpack("<II", f.read(8))
    doc = json.loads(f.read(n))
    n, _ = struct.unpack("<II", f.read(8))
    blob = f.read(n)
mats = {m["name"]: m for m in doc["materials"]}
assert sorted(mats) == ["diskbox525", "diskbox525_label", "diskbox525_lid"]
clear, plain = mats["diskbox525_lid"], mats["diskbox525"]
assert clear.get("alphaMode") == "BLEND" and clear.get("doubleSided") and "baseColorTexture" not in clear["pbrMetallicRoughness"]
assert clear["pbrMetallicRoughness"]["baseColorFactor"][3] < 1
assert plain.get("alphaMode", "OPAQUE") == "OPAQUE" and all(k in plain for k in ("normalTexture", "occlusionTexture"))
assert [a["name"] for a in doc["animations"]] == ["Lid_Open"]
meshes = {nd["name"]: doc["meshes"][nd["mesh"]] for nd in doc["nodes"] if "mesh" in nd}
name = lambda p: doc["materials"][p["material"]]["name"]
assert [name(p) for p in meshes["Lid"]["primitives"]] == ["diskbox525_lid", "diskbox525"]
assert [name(p) for p in meshes["Base"]["primitives"]] == ["diskbox525"] and [name(p) for p in meshes["Standin"]["primitives"]] == ["diskbox525"]


def array(i):
    acc = doc["accessors"][i]
    view = doc["bufferViews"][acc["bufferView"]]
    kind = {5123: "<u2", 5125: "<u4", 5126: "<f4", 5121: "u1"}[acc["componentType"]]
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
    at = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    return np.frombuffer(blob, kind, acc["count"] * width, at).reshape(-1, width)


# The label: on the lid's origin, just outside its slope, between the lock and the top edge; u to the reader's right
assert [name(p) for p in meshes["Label"]["primitives"]] == ["diskbox525_label"] and tris["Label"] == 2
nodes = {nd["name"]: nd for nd in doc["nodes"]}
assert nodes["Label"]["translation"] == nodes["Lid"]["translation"] and "rotation" not in nodes["Label"]
prim = meshes["Label"]["primitives"][0]
p = (array(prim["attributes"]["POSITION"]).astype(float) + nodes["Label"]["translation"]) * 1000
p = np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1) + np.array(MID)
c, out, up = map(np.array, L.lock_frame())
own, uv = p - c, array(prim["attributes"]["TEXCOORD_0"])
w, h, low = L.LABEL
assert np.abs(own @ out - L.LIFT).max() < 1e-3, "the label is not just outside the lid"
assert np.abs(uv[:, 0] - (own[:, 0] / w + .5)).max() < 1e-4 and np.abs(1 - uv[:, 1] - (own @ up - low) / h).max() < 1e-4
a, b, d = (p[array(prim["indices"]).ravel()[:3]][k] for k in range(3))
assert np.cross(b - a, d - a) @ out > 0, "the label faces in"
assert low > L.LOCK[1] + 2 and L.LOCK[0] + low + h < math.hypot(L.TOP_Y, L.H - L.LIP) - 5, "the label is off the slope"

prim = meshes["Standin"]["primitives"][0]
index, pos = array(prim["indices"]).reshape(-1, 3), array(prim["attributes"]["POSITION"])
assert len(index) == L.CAPACITY * L.K
pos = np.stack([pos[:, 0], -pos[:, 2], pos[:, 1]], 1) * 1000 + np.array(MID)  # glTF to layout.py's mm
slots = [bpy.data.objects[k].matrix_world for k in ("Slot_First", "Slot_Last")]
turn = slots[0].to_quaternion()
assert turn.rotation_difference(slots[1].to_quaternion()).angle < 1e-5
assert turn.rotation_difference(Quaternion((1, 0, 0), L.DISK_TURN)).angle < 1e-5
h, t = L.DISK / 2, L.DISK_T
corners = [Vector((x, y, z)) for x in (-h, h) for y in (-h, h) for z in (0, t)]
edge = [Vector((x, y, z)) for x in (-h, h) for y in np.linspace(-h, h, 28) for z in (0, t)]
s, c = math.sin(L.LEAN), math.cos(L.LEAN)
for i in range(L.CAPACITY):
    at = slots[0].translation.lerp(slots[1].translation, i / (L.CAPACITY - 1))
    assert ((at * 1000 + MID) - Vector(L.disk_origin(i))).length < 1e-3
    world = lambda p: turn @ (p / 1000) * 1000 + at * 1000 + MID
    real = np.array([world(p) for p in corners])
    mine = pos[index[i * L.K:(i + 1) * L.K].ravel()]
    assert np.abs(mine.min(0) - real.min(0)).max() < .5 and np.abs(mine.max(0) - real.max(0)).max() < .5, "stand-in %d is not where its disk is" % i
    # the real disk: on the floor, between the walls, under the shut lid with room to spare
    for p in map(world, edge):
        assert p.z > L.FLOOR and abs(p.x) < L.HW - L.TAPER - L.WALL - 2, "disk %d is in the tray's wall" % i
        k = (p.z - L.FLOOR) / (L.RIM[-1][1] - L.FLOOR)
        assert p.y < L.REST + k * (L.BACK_IN - L.REST) - .5 and p.y < L.D - 3, "disk %d is in the back wall" % i
        k = (p.z - L.FLOOR) / (L.RIM[0][1] - L.FLOOR)
        assert p.y > L.FRONT_IN + min(k, 1) * (L.INSET + L.WALL - L.FRONT_IN) + 2, "disk %d is in the front wall" % i
        assert p.z < L.lid_top(p.y) - 4 and abs(p.x) < L.HW - 4, "disk %d touches the lid" % i
assert abs(s * s + c * c - 1) < 1e-9
# label's edge up, its face to the front
assert (turn @ Vector((0, 1, 0))).z > .9 and (turn @ Vector((0, 0, 1))).y < -.9


# The lid, shut, opening and open, cuts neither the tray nor the disks (the pins on its axis go through it)
def tree(o, skip=lambda p: False):
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bm.transform(o.matrix_world)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if skip(f.calc_center_median() * 1000 + MID)], context="FACES")
    out = BVHTree.FromBMesh(bm)
    return out


pin = lambda p: math.hypot(p.y - L.HINGE[0], p.z - L.HINGE[1]) < L.PIN[0] + .1 and abs(p.x) > L.HW - L.HULL_IN - .1
base, disks = tree(obs["Base"], pin), tree(obs["Standin"])
for deg in range(0, round(math.degrees(L.OPEN)) + 1, 5):
    lid.rotation_quaternion = Quaternion((1, 0, 0), -math.radians(deg))
    bpy.context.view_layer.update()
    moved = tree(lid)
    assert not moved.overlap(base), "the lid cuts the tray at %d degrees" % deg
    assert not moved.overlap(disks), "the lid cuts the disks at %d degrees" % deg
top = max(p.z for p in mm(lid))
assert top > 300, "the lid does not open"
print("ok")
