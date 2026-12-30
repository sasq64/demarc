"""Check the exported diskbox35.glb: blender -b --python-exit-code 1 -P verify.py"""

import json
import math
import os
import struct
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

PATH = os.path.join(HERE, "diskbox35.glb")

# The file itself: materials, and the stand-in's triangles in the order they are drawn
raw = open(PATH, "rb").read()
n = struct.unpack_from("<I", raw, 12)[0]
doc, blob = json.loads(raw[20:20 + n]), raw[28 + n:]


def array(i):
    acc = doc["accessors"][i]
    view = doc["bufferViews"][acc["bufferView"]]
    kind = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[acc["componentType"]]
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
    assert "byteStride" not in view
    at = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    return np.frombuffer(blob, kind, acc["count"] * width, at).reshape(-1, width)


nodes = {k["name"]: k for k in doc["nodes"]}
mats = {m["name"]: m for m in doc["materials"]}
assert sorted(mats) == ["diskbox35", "diskbox35_label", "diskbox35_lid"], sorted(mats)
lid_mat, plain, paper = mats["diskbox35_lid"], mats["diskbox35"], mats["diskbox35_label"]
assert lid_mat["alphaMode"] == "BLEND" and lid_mat.get("doubleSided") and "baseColorTexture" not in lid_mat["pbrMetallicRoughness"]
assert 0 < lid_mat["pbrMetallicRoughness"]["baseColorFactor"][3] < 1
assert plain.get("alphaMode", "OPAQUE") == "OPAQUE" and "baseColorTexture" in plain["pbrMetallicRoughness"]
assert "normalTexture" in plain and "occlusionTexture" in plain and "metallicRoughnessTexture" in plain["pbrMetallicRoughness"]
assert paper.get("alphaMode", "OPAQUE") == "OPAQUE" and "baseColorTexture" in paper["pbrMetallicRoughness"]
assert all("scale" not in k for k in doc["nodes"])
root = nodes["DiskBox35"]
assert sorted(doc["nodes"][i]["name"] for i in root["children"]) == ["Base", "Label", "Lid", "Slot_First", "Slot_Last", "Standin"]
assert "translation" not in root and "rotation" not in root
prims = lambda name: doc["meshes"][nodes[name]["mesh"]]["primitives"]
used = lambda name: sorted(doc["materials"][p["material"]]["name"] for p in prims(name))
assert used("Base") == ["diskbox35"] and used("Standin") == ["diskbox35"] and used("Lid") == ["diskbox35", "diskbox35_lid"] and used("Label") == ["diskbox35_label"]
assert [a["name"] for a in doc["animations"]] == ["Lid_Open"]
count = {name: sum(doc["accessors"][p["indices"]]["count"] for p in prims(name)) // 3 for name in ("Base", "Label", "Lid", "Standin")}

# The label: on the lid's origin, just outside its slope, between the lock and the top edge; u to the reader's right, v up
(prim,) = prims("Label")
assert count["Label"] == 2 and {"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= set(prim["attributes"])
assert nodes["Label"]["translation"] == nodes["Lid"]["translation"] and "rotation" not in nodes["Label"]
p = (array(prim["attributes"]["POSITION"]).astype(float) + nodes["Label"]["translation"]) * 1000
p = np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1)
nor = array(prim["attributes"]["NORMAL"]).astype(float)
tan = array(prim["attributes"]["TANGENT"]).astype(float)
uv = array(prim["attributes"]["TEXCOORD_0"]).astype(float)
out = np.array(L.lid_front_normal())
up = np.array((0, out[2], -out[1]))
own = p - (0, L.front_y(L.LOCK_Z), L.LOCK_Z)
w, h, low = L.LABEL
assert np.abs(own @ out - L.LIFT).max() < 1e-3, "the label is not just outside the lid"
assert np.abs(uv[:, 0] - (own[:, 0] / w + .5)).max() < 1e-4 and np.abs(1 - uv[:, 1] - (own @ up - low) / h).max() < 1e-4
assert uv.min() == 0 and uv.max() == 1
assert np.allclose(np.stack([nor[:, 0], -nor[:, 2], nor[:, 1]], 1), out, atol=1e-4) and np.allclose(tan[:, :3], (1, 0, 0), atol=1e-4)
a, b, c = (p[array(prim["indices"]).ravel()[:3]][k] for k in range(3))
assert np.cross(b - a, c - a) @ out > 0, "the label faces in"
assert (own @ up).min() > L.LOCK_R + 2, "the label is on the lock"
assert L.KINK < p[:, 2].min() and p[:, 2].max() < L.H - L.LID_EDGE[0][0] - 2 and w / 2 < L.HW - L.ROUND, "the label is off the slope"

(prim,) = prims("Standin")
index, position = array(prim["indices"]).ravel(), array(prim["attributes"]["POSITION"]).astype(float)
assert len(index) == 3 * L.K * L.CAPACITY and L.K <= 12, len(index)
assert "translation" not in nodes["Standin"] and "rotation" not in nodes["Standin"]
hx, hy, t = L.DISK[0] / 2, L.DISK[1] / 2, L.DISK[2]
axes = np.array([L.DISK_X, L.DISK_Y, L.DISK_Z])
for i in range(L.CAPACITY):
    p = position[index[3 * L.K * i:3 * L.K * (i + 1)]] * 1000
    p = np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1)  # glTF to Blender's axes
    own = (p - np.array(L.slot(i))) @ axes.T
    lo, hi = own.min(0), own.max(0)
    assert np.abs(lo - (-hx, -hy, 0)).max() < .5 and np.abs(hi - (hx, hy, t)).max() < .5, f"stand-in {i} is not where disk {i} is: {lo} {hi}"

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PATH)
for o in bpy.data.objects:
    o.animation_data_clear()
lid = bpy.data.objects["Lid"]
lid.rotation_mode = "QUATERNION"
lid.rotation_quaternion = Quaternion()
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
assert sorted(obs) == ["Base", "Label", "Lid", "Standin"]
assert all(o.parent and o.parent.name == "DiskBox35" for o in bpy.data.objects if o.name != "DiskBox35")
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
mm = lambda o: [o.matrix_world @ v.co * 1000 for v in o.data.vertices]
span = lambda pts: [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
box = span([p for o in obs.values() for p in mm(o)])
images = {i.name: tuple(i.size) for i in bpy.data.images if i.size[0]}
print("triangles", count, "box", [round(v, 1) for v in box], "images", images)
assert count["Base"] + count["Lid"] <= 2500 and count["Standin"] == L.K * L.CAPACITY
assert sorted(images.values()) == [(512, 256), (L.SIZE // 2,) * 2, (L.SIZE // 2,) * 2, (L.SIZE,) * 2] and L.SIZE <= 2048
assert abs(box[4]) < 1e-3, "not on the table"
assert abs(box[1] - box[0] - L.W - 2 * L.PIN_OUT) < .2 and abs(box[5] - L.H) < .1, "not its size"
assert abs(box[2] + L.HD + L.FLANGE[2]) < 1 and abs(box[3] - L.AXIS[0] - L.EAR_R) < .1
uv = [l.uv for o in obs.values() for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
assert (lid.matrix_world.translation * 1000 - Vector((0, *L.AXIS))).length < 1e-3, "the lid's origin is not on the hinge"

# The slots are what layout.py says
slots = [bpy.data.objects[k].matrix_world.copy() for k in ("Slot_First", "Slot_Last")]
for m, i in zip(slots, (0, L.CAPACITY - 1)):
    assert (m.translation * 1000 - Vector(L.slot(i))).length < 1e-2
    for k, axis in enumerate((L.DISK_X, L.DISK_Y, L.DISK_Z)):
        assert (m.to_3x3().col[k] - Vector(axis)).length < 1e-5
assert Vector(L.DISK_Z).y < -.9 and Vector(L.DISK_Y).z < -.9, "label to the front, shutter down"


def tree(o, m=None):
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bm.transform(m or o.matrix_world)
    t = BVHTree.FromBMesh(bm)
    pts = [v.co.copy() for v in bm.verts]
    bm.free()
    return t, pts


# Every real disk at its slot: inside the tray, under the shut lid, touching neither
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "../media/floppy35.glb"))
parts = [o for o in bpy.data.objects if o.type == "MESH" and o.name not in obs]
bpy.ops.object.select_all(action="DESELECT")
for o in parts:
    o.select_set(True)
bpy.context.view_layer.objects.active = parts[0]
bpy.ops.object.join()
floppy = parts[0]
size = span([floppy.matrix_world @ v.co * 1000 for v in floppy.data.vertices])
assert abs(size[1] - size[0] - L.DISK[0]) < .1 and abs(size[3] - size[2] - L.DISK[1]) < .4 and size[5] - size[4] < L.DISK[2] + .4, size
base, _ = tree(obs["Base"])
shut, _ = tree(lid)
disks = []
for i in range(L.CAPACITY):
    m = slots[0].copy()
    m.translation = slots[0].translation.lerp(slots[1].translation, i / (L.CAPACITY - 1))
    t, pts = tree(floppy, m @ floppy.matrix_world)
    disks.append(t)
    assert not t.overlap(base), f"disk {i} cuts the tray"
    assert not t.overlap(shut), f"disk {i} cuts the shut lid"
    for p in pts:
        x, y, z = p * 1000
        assert abs(x) < L.HW - L.WALL and L.FLOOR < z < L.H - 2 and L.front_y(z) + L.WALL < y < L.HD - L.WALL, f"disk {i} is not inside"
    if i:
        assert not t.overlap(disks[i - 1]), f"disks {i - 1} and {i} cut each other"
assert not shut.overlap(base), "the shut lid cuts the tray"

# The lid on its way open cuts neither the tray nor the disks, and stays over the table
for step in range(1, 21):
    lid.rotation_quaternion = Quaternion((1, 0, 0), -L.OPEN * step / 20)
    bpy.context.view_layer.update()
    t, pts = tree(lid)
    assert not t.overlap(base), f"the lid cuts the tray at {step / 20:.2f}"
    assert not any(t.overlap(d) for d in disks), f"the lid cuts a disk at {step / 20:.2f}"
    assert min(p.z for p in pts) > 0, "the open lid goes under the table"
q = nodes["Lid"].get("rotation", [0, 0, 0, 1])
assert max(abs(a - b) for a, b in zip(q, (0, 0, 0, 1))) < 1e-6, "the lid is not shut at rest"
h = L.OPEN / 2
print("slots (glTF): translation, rotation xyzw")
for k in ("Slot_First", "Slot_Last"):
    print(" ", k, [round(v, 5) for v in nodes[k]["translation"]], [round(v, 5) for v in nodes[k]["rotation"]])
print("lid: hinge at", [round(v, 5) for v in nodes["Lid"]["translation"]], "open turn xyzw", [round(v, 5) for v in (-math.sin(h), 0, 0, math.cos(h))])
print("ok")
