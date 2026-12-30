"""Render atarist.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [press] [all] [leds|off] [disk [half]] [eevee] [grey] [nonormal] [s=scale] [cam=<json>:<name>]"""

import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "atarist.glb"))
if "grey" in opts:  # shape and normals alone
    g = bpy.data.materials.new("grey")
    g.use_nodes = True
    g.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.35, .35, .35, 1)
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(g)
if "nonormal" in opts:
    for m in bpy.data.materials:
        nt = m.node_tree
        for l in list(nt.links):
            if l.to_socket.name == "Normal":
                nt.links.remove(l)
if "press" in opts:
    for i, o in enumerate(x for x in bpy.data.objects if x.name.startswith("Key_")):
        if "all" in opts or i % 3 == 0:
            o.location.z -= (L.F_TRAVEL if o.parent.name == "Function" else L.TRAVEL) / 1000
    bpy.data.objects["Button_Eject"].location.x -= L.BUTTON_TRAVEL / 1000
if "leds" in opts or "off" in opts:
    for m in bpy.data.materials:
        if m.name.startswith("LED_"):
            m.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = 3.0 if "leds" in opts else 0.0
if "disk" in opts:  # a box the size of a 3.5" disk, where an inserted one is
    bpy.ops.mesh.primitive_cube_add(size=1, location=[v / 1000 for v in L.DISK_AT])
    bpy.context.object.scale = (L.DISK[1] / 1000, L.DISK[0] / 1000, L.DISK[2] / 1000)
    if "half" in opts:
        bpy.context.object.location.x += 0.05
    dm = bpy.data.materials.new("disk")
    dm.use_nodes = True
    dm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.02, .05, .5, 1)
    bpy.context.object.data.materials.append(dm)

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
W, H = 1920, 1280
ORTHO = {"side": (0.32, 520), "front": (0.50, 360), "back": (0.50, 360), "plan": (0.50, 1250), "leftside": (0.32, 520)}
VIEWS = {
    "user": ((0.0, -0.42, 0.52), (0, 0.13, 0.02), 50),
    "top": ((0.0, 0.10, 1.2), (0, 0.146, 0.03), 85),
    "three": ((-0.40, -0.46, 0.46), (0.0, 0.13, 0.02), 60),
    "threer": ((0.52, -0.42, 0.36), (0.02, 0.14, 0.02), 60),
    "rear": ((-0.25, 0.95, 0.34), (0, 0.16, 0.02), 70),
    "ports": ((0.12, 0.75, 0.12), (0.03, 0.29, 0.025), 50),
    "right": ((0.80, 0.10, 0.18), (0.2, 0.19, 0.03), 60),
    "drive": ((0.60, 0.30, 0.10), (0.235, 0.215, 0.034), 70),
    "left": ((-0.80, 0.16, 0.14), (-0.2, 0.19, 0.03), 60),
    "under": ((0.0, 0.146, -1.2), (0, 0.146, 0), 85),
    "keys": ((-0.14, -0.14, 0.26), (-0.10, 0.07, 0.04), 50),
    "keysr": ((0.12, -0.14, 0.26), (0.13, 0.07, 0.04), 50),
    "fkeys": ((-0.12, 0.02, 0.22), (-0.11, 0.135, 0.055), 50),
    "badge": ((0.17, 0.05, 0.20), (0.175, 0.145, 0.058), 50),
    "vents": ((-0.30, 0.02, 0.22), (-0.15, 0.24, 0.06), 50),
    "low": ((-0.36, -0.26, 0.10), (-0.08, 0.08, 0.04), 50),
    "side": ((0.9, 0.146, 0.032), (0, 0.146, 0.032), 0),  # orthographic, from the right
    "leftside": ((-0.9, 0.146, 0.032), (0, 0.146, 0.032), 0),
    "front": ((0, -0.8, 0.032), (0, 0, 0.032), 0),
    "back": ((0, 0.9, 0.032), (0, 0, 0.032), 0),
    "plan": ((0, 0.146, 0.8), (0, 0.146, 0), 0),
}
ROLL = {}
pos, tgt, lens = VIEWS[view]
cam.location = pos
if lens:
    cd.lens = lens
else:
    cd.type = "ORTHO"
    cd.ortho_scale, H = ORTHO[view]
cam.rotation_euler = ((Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y") @ Quaternion((0, 0, 1), ROLL.get(view, 0))).to_euler()
if view == "under":
    cam.rotation_euler = (math.pi, 0, math.pi)
if view == "plan":
    cam.rotation_euler = (0, 0, 0)
for o in opts:
    if o.startswith("cam="):  # a camera solved from a photo: f in pixels, pos in mm, rot's rows the camera's right, down, forward
        path, name = o[4:].rsplit(":", 1)
        c = json.load(open(path))[name]
        W, H = c["size"]
        R = Matrix(c["rot"])
        m = Matrix((R[0], -R[1], -R[2])).transposed().to_4x4()
        m.translation = Vector(c["pos"]) / 1000
        cam.matrix_world = m
        cd.type = "PERSP"
        cd.sensor_fit, cd.sensor_width = "HORIZONTAL", 36
        cd.lens = c["f"] * 36 / W
        cd.shift_x = -(c.get("cx", W / 2) - W / 2) / W
        cd.shift_y = (c.get("cy", H / 2) - H / 2) / W
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.75))
sc.render.resolution_x, sc.render.resolution_y = int(W * s), int(H * s)
sc.render.resolution_percentage = 100
sc.render.film_transparent = False

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.4
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


rear = view in ("rear", "ports", "back", "drive")
if view == "under":
    area((0.0, 0.146, -1.4), (0, 0.146, 0), 1.2, 22)
else:
    area((-0.6 if not rear else 0.6, -0.5 if not rear else 1.0, 1.1), (0, 0.1, 0), 0.8, 11)
    area((0.9, 0.7 if not rear else -0.5, 0.9), (0, 0.1, 0), 0.9, 6)
    bpy.ops.mesh.primitive_plane_add(size=6, location=(0, 0, -0.0002))
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.9, .9, .9, 1)
    bpy.context.object.data.materials.append(m)
if "eevee" in opts:
    sc.render.engine = "BLENDER_EEVEE"
else:
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 48
    sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
