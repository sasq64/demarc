"""Check the exported a1010.glb: blender -b --python-exit-code 1 -P verify.py"""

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

GLB = os.path.join(HERE, "a1010.glb")
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=GLB)
bpy.context.view_layer.update()
MID = Vector((0, L.D / 2, 0))
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
count = {n: sum(len(p.vertices) - 2 for p in o.data.polygons) for n, o in obs.items()}
tris = sum(count.values())
mm = lambda o: [o.matrix_world @ v.co * 1000 + MID for v in o.data.vertices]  # in layout.py's axes
span = lambda pts: [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
drive = obs["Drive"]
box = span(mm(drive))
whole = span([p for o in obs.values() for p in mm(o)])
print("tris", count, tris, "drive", [round(v, 2) for v in box], "all", [round(v, 2) for v in whole])
print("images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])

# Nodes
root = bpy.data.objects["A1010"]
assert root.parent is None and root.type == "EMPTY" and root.matrix_world.translation.length < 1e-6
assert sorted(o.name for o in root.children) == ["Button_Eject", "Disk", "Disk_Slot", "Drive", "Led_Drive"]
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects), "a node is scaled"
assert 1500 <= tris <= 4000, tris

# Size, on the table and nothing below it
stub = L.GROMMET[4] + L.CABLE[3]
assert abs(box[0] + L.HW) < .05 and abs(box[1] - L.HW) < .05, "not its width"
assert abs(box[2]) < .05 and abs(box[3] - L.D - stub) < .05, "not its depth"
case = [p for p in mm(drive) if not (L.GROMMET[0] - .1 < p.x < L.GROMMET[1] + .1 and L.GROMMET[2] - .1 < p.z < L.GROMMET[3] + .1 and p.y > L.D - 2)]
assert abs(max(p.y for p in case) - L.D) < .05, "the case is not as deep as the sheet says"
assert abs(box[5] - L.H) < .05, "not its height"
assert abs(whole[4]) < 1e-3, "not on the table, or below it"
assert abs(whole[2] + L.BUTTON_OUT) < .05, "the button does not stand out as far as it should"

# One opaque material, the light's own sharing its textures
data = open(GLB, "rb").read()
doc = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
mats = {m["name"]: m for m in doc["materials"]}
assert sorted(mats) == ["A1010", "A1010_Led_Drive"], sorted(mats)
assert len(doc["images"]) == 3
assert all(i["mimeType"] == "image/png" and "bufferView" in i for i in doc["images"])
src = lambda t: doc["textures"][t["index"]]["source"]
tex = lambda m: (src(m["pbrMetallicRoughness"]["baseColorTexture"]), src(m["normalTexture"]), src(m["occlusionTexture"]),
                 src(m["pbrMetallicRoughness"]["metallicRoughnessTexture"]))
assert len({tex(m) for m in mats.values()}) == 1 and tex(mats["A1010"])[2] == tex(mats["A1010"])[3]
assert all(m.get("alphaMode", "OPAQUE") == "OPAQUE" for m in mats.values())
assert max(mats["A1010_Led_Drive"].get("emissiveFactor", [0])) > 0 and max(mats["A1010"].get("emissiveFactor", [0])) == 0
sizes = sorted(tuple(i.size) for i in bpy.data.images if i.size[0])
assert sizes == [(2048, 2048), (2048, 2048), (4096, 4096)], sizes
for o in obs.values():
    assert len(o.data.materials) == 1 and o.data.materials[0].name == ("A1010_Led_Drive" if o.name == "Led_Drive" else "A1010")
    assert all(0 <= c <= 1 for l in o.data.uv_layers[0].data for c in l.uv)

# A disk goes straight in through the slot, touches nothing, and ends inside and out of sight
a, b = (bpy.data.objects[n] for n in ("Disk_Slot", "Disk"))
for e in (a, b):
    assert e.matrix_world.to_quaternion().angle < 1e-5, "the disk's place is turned"
pa, pb = (e.matrix_world.translation * 1000 + MID for e in (a, b))
way = pb - pa
assert abs(way.x) < 1e-3 and abs(way.z) < 1e-3 and way.y > L.DISK_L - 1
assert abs(pa.y + L.DISK_L / 2 - L.DISK_IN) < 1e-3
trees = {n: BVHTree.FromPolygons(mm(o), [tuple(p.vertices) for p in o.data.polygons]) for n, o in obs.items()}
QUADS = [(0, 1, 3, 2), (4, 5, 7, 6), (0, 1, 5, 4), (2, 3, 7, 6), (0, 2, 6, 4), (1, 3, 7, 5)]


def disk(at):
    """The disk's box, its origin in the middle of its underside."""
    c = [at + Vector((x, y, z)) for x in (-L.DISK_W / 2, L.DISK_W / 2) for y in (-L.DISK_L / 2, L.DISK_L / 2) for z in (0, L.DISK_T)]
    return BVHTree.FromPolygons(c, QUADS)


for i in range(41):
    d = disk(pa.lerp(pb, i / 40))
    for n, t in trees.items():
        assert not t.overlap(d), "the disk touches %s %d/40 of the way in" % (n, i)
s = L.SLOT
assert s[0] < pb.x - L.DISK_W / 2 and pb.x + L.DISK_W / 2 < s[1] and s[2] < pb.z and pb.z + L.DISK_T + .3 < s[3], "the disk does not fit the slot"
assert pb.y - L.DISK_L / 2 > L.MOUTH and pb.y - L.DISK_L / 2 > L.POCKET[4] and pb.y + L.DISK_L / 2 < s[4], "the disk is not out of sight, or goes through the slot's end"
assert s[4] < L.D - 20 and abs(pb.x) + L.DISK_W / 2 < L.HW - 5, "the disk is not inside the case"

# The eject button: its origin in the middle of its face, and pressed it stays in its hole
btn = obs["Button_Eject"]
bs = span(mm(btn))
at = btn.matrix_world.translation * 1000 + MID
assert abs(at.x - (bs[0] + bs[1]) / 2) < 1e-3 and abs(at.z - (bs[4] + bs[5]) / 2) < 1e-3 and abs(at.y - bs[2]) < 1e-3
h = L.BUTTON_HOLE
assert h[0] < bs[0] and bs[1] < h[1] and h[2] < bs[4] and bs[5] < h[3], "the button is wider than its hole"
assert not trees["Drive"].overlap(trees["Button_Eject"]), "the button touches the bezel"
assert bs[3] + L.BUTTON_TRAVEL < h[4], "the pressed button goes through the hole's end"
assert bs[2] + L.BUTTON_TRAVEL < 0 and bs[3] > 2, "the pressed button leaves a gap"
btn.location.y += L.BUTTON_TRAVEL / 1000
bpy.context.view_layer.update()
assert not trees["Drive"].overlap(BVHTree.FromPolygons(mm(btn), [tuple(p.vertices) for p in btn.data.polygons])), "the pressed button touches the bezel"

# The light is in its window
ls = span(mm(obs["Led_Drive"]))
w = L.LED
assert w[0] < ls[0] and ls[1] < w[1] and w[2] < ls[4] and ls[5] < w[3] and abs(ls[2] - L.LED_FACE) < 1e-3 and ls[3] < w[4]
print("ok")
