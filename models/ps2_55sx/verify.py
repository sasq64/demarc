"""Check the exported ps2_55sx.glb: blender -b -t 5 --python-exit-code 1 -P verify.py"""

import json
import math
import os
import struct
import sys

import bpy
from mathutils import Quaternion, Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

GLB = os.path.join(HERE, "ps2_55sx.glb")
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=GLB)
bpy.context.view_layer.update()
MID = Vector((0, L.D / 2, 0))
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
tris = sum(len(p.vertices) - 2 for o in obs.values() for p in o.data.polygons)
mm = lambda o: [o.matrix_world @ v.co * 1000 + MID for v in o.data.vertices]  # in layout.py's axes
span = lambda pts: [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
body = obs["PS2_55SX_Body"]
box = span(mm(body))
whole = span([p for o in obs.values() for p in mm(o)])
print("meshes", sorted(obs), "tris", tris, "body", [round(v, 2) for v in box], "all", [round(v, 2) for v in whole])
print("images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])

# Nodes
root = bpy.data.objects["PS2_55SX"]
assert root.parent is None and root.type == "EMPTY"
assert sorted(o.name for o in root.children) == ["Button_Eject", "Disk", "Disk_Slot", "LED_Disk", "LED_Power", "PS2_55SX_Body", "Power_Switch"]
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects), "a node is scaled"
assert 3500 <= tris <= 6000, tris

# Size, and nothing below the table
assert abs(box[1] - box[0] - L.W) < .5 and abs(box[0] + L.HW) < .3, "not its width"
assert abs(box[2]) < .1 and abs(box[3] - L.D) < .1, "not its depth"
assert abs(box[5] - L.H) < .1, "not its height"
assert abs(whole[4]) < 1e-3, "not on the table, or below it"
assert whole[2] > -4.0 and whole[0] == box[0] and whole[1] == box[1] and whole[5] == box[5], "a part sticks out"
top = [p for p in mm(body) if abs(p.z - L.COVER_TOP) < 1e-3 and p.y > L.BEZEL_D - 1.01]
flat = span(top)
print("flat top: z %.1f, x %.1f..%.1f, y %.1f..%.1f" % (L.COVER_TOP, flat[0], flat[1], flat[2], flat[3]))
assert flat[1] - flat[0] > 390 and flat[3] - flat[2] > 375

# One opaque material, the lights' own sharing its textures
data = open(GLB, "rb").read()
doc = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
mats = {m["name"]: m for m in doc["materials"]}
assert sorted(mats) == ["LED_Disk", "LED_Power", "PS2_55SX"], sorted(mats)
assert len(doc["textures"]) == 3 and len(doc["images"]) == 3
tex = lambda m: (m["pbrMetallicRoughness"]["baseColorTexture"]["index"], m["normalTexture"]["index"], m["occlusionTexture"]["index"],
                 m["pbrMetallicRoughness"]["metallicRoughnessTexture"]["index"])
assert len({tex(m) for m in mats.values()}) == 1 and tex(mats["PS2_55SX"])[2] == tex(mats["PS2_55SX"])[3]
assert all(m.get("alphaMode", "OPAQUE") == "OPAQUE" for m in mats.values())
assert all("emissive_on" in mats[n]["extras"] for n in ("LED_Power", "LED_Disk"))
assert max(mats["LED_Power"].get("emissiveFactor", [0])) > 0 and max(mats["LED_Disk"].get("emissiveFactor", [0])) == 0
sizes = sorted(tuple(i.size) for i in bpy.data.images if i.size[0])
assert sizes == [(2048, 2048), (2048, 2048), (4096, 4096)], sizes
for o in obs.values():
    assert len(o.data.materials) == 1 and o.data.materials[0].name == (o.name if o.name.startswith("LED_") else "PS2_55SX")
    assert all(0 <= c <= 1 for l in o.data.uv_layers[0].data for c in l.uv)
for n in ("LED_Power", "LED_Disk"):
    o = obs[n]
    assert len(o.data.polygons) == 2 and all((o.matrix_world.to_3x3() @ p.normal).y < -.99 for p in o.data.polygons), n

# A disk goes straight in through the slot, touches nothing, and ends inside and out of sight
a, b = (bpy.data.objects[n] for n in ("Disk_Slot", "Disk"))
for e in (a, b):
    assert e.matrix_world.to_quaternion().angle < 1e-5, "the disk's place is turned"
pa, pb = (e.matrix_world.translation * 1000 + MID for e in (a, b))
way = pb - pa
assert abs(way.x) < 1e-3 and abs(way.z) < 1e-3 and way.y > L.DISK_L - 1
tree = BVHTree.FromPolygons(mm(body), [tuple(p.vertices) for p in body.data.polygons])
others = [BVHTree.FromPolygons(mm(o), [tuple(p.vertices) for p in o.data.polygons]) for n, o in obs.items() if n != "PS2_55SX_Body"]
QUADS = [(0, 1, 3, 2), (4, 5, 7, 6), (0, 1, 5, 4), (2, 3, 7, 6), (0, 2, 6, 4), (1, 3, 7, 5)]


def disk(at):
    """The disk's box, its origin in the middle of its underside."""
    c = [at + Vector((x, y, z)) for x in (-L.DISK_W / 2, L.DISK_W / 2) for y in (-L.DISK_L / 2, L.DISK_L / 2) for z in (0, L.DISK_T)]
    return BVHTree.FromPolygons(c, QUADS)


for i in range(41):
    d = disk(pa.lerp(pb, i / 40))
    assert not tree.overlap(d), "the disk touches the body %d/40 of the way in" % i
    assert not any(t.overlap(d) for t in others), "the disk touches a part"
s = L.SLOT
assert s[0] < pb.x - L.DISK_W / 2 and pb.x + L.DISK_W / 2 < s[1] and s[2] < pb.z and pb.z + L.DISK_T < s[3], "the disk does not fit the slot"
assert pb.y - L.DISK_L / 2 >= L.FINGER[4] and pb.y + L.DISK_L / 2 < s[4], "the disk is not out of sight, or goes through the slot's end"
assert box[0] < pb.x - L.DISK_W / 2 and pb.x + L.DISK_W / 2 < box[1] and pb.z > L.BASE[4] and pb.z + L.DISK_T < L.COVER_TOP, "the disk is not inside"

# The eject button: its origin in the middle of its face, and pressed it stays in its hole
btn = obs["Button_Eject"]
pts = mm(btn)
bs = span(pts)
at = btn.matrix_world.translation * 1000 + MID
assert abs(at.x - (bs[0] + bs[1]) / 2) < 1e-3 and abs(at.z - (bs[4] + bs[5]) / 2) < 1e-3 and abs(at.y - bs[2]) < 1e-3
h = L.BUTTON
assert h[0] < bs[0] and bs[1] < h[1] and h[2] < bs[4] and bs[5] < h[3], "the button is wider than its hole"
assert bs[3] + L.BUTTON_TRAVEL < L.BUTTON_HOLE, "the pressed button goes through the hole's end"
assert bs[2] + L.BUTTON_TRAVEL > L.PANEL_OUT + .5 and bs[3] > L.PANEL_OUT + 2, "the pressed button leaves a gap"
btn.location.y += L.BUTTON_TRAVEL / 1000
bpy.context.view_layer.update()
assert not tree.overlap(BVHTree.FromPolygons(mm(btn), [tuple(p.vertices) for p in btn.data.polygons])), "the pressed button touches the body"

# The switch turns about its origin, and stays in its pocket all the way
sw = obs["Power_Switch"]
assert (sw.matrix_world.translation * 1000 + MID - Vector(L.SWITCH_PIVOT)).length < 1e-3
k = L.SWITCH_POCKET
sw.rotation_mode = "QUATERNION"
for i in range(9):
    sw.rotation_quaternion = Quaternion((1, 0, 0), math.radians(2 * L.SWITCH_ON * i / 8))
    bpy.context.view_layer.update()
    pts = mm(sw)
    assert all(k[0] < p.x < k[1] for p in pts) and all(k[2] < p.z < k[3] and p.y < k[4] for p in pts if p.y > 0), "the switch leaves its pocket"
    assert not tree.overlap(BVHTree.FromPolygons(pts, [tuple(p.vertices) for p in sw.data.polygons])), "the switch touches the body"
    tip = max(pts, key=lambda p: -p.y)
    assert (tip.z > L.SWITCH_PIVOT[2]) == (i < 4) or i == 4, "the switch is on when down"
print("ok")
