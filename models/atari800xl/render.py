"""Render atari800xl.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [on] [press] [all] [eevee] [grey] [nonormal] [s=scale] [cam=<json>:<name>]"""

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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "atari800xl.glb"))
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
if "on" in opts:
    bpy.data.objects["Power_Switch"].rotation_mode = "XYZ"
    bpy.data.objects["Power_Switch"].rotation_euler.x = L.ROCKER_TURN
if "press" in opts:
    for i, o in enumerate(x for x in bpy.data.objects if x.name.startswith("Key_")):
        if "all" in opts or i % 3 == 0:
            o.location.z -= (L.CONSOLE_TRAVEL if o.parent.name == "Console" else L.TRAVEL) / 1000

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
W, H = 1920, 1280
ORTHO = {"side": (0.24, 640), "front": (0.40, 420), "back": (0.40, 420), "plan": (0.40, 1160)}
VIEWS = {
    "top": ((0.0, 0.08, 1.0), (0, 0.109, 0.03), 85),
    "three": ((-0.33, -0.40, 0.40), (0.0, 0.10, 0.02), 60),
    "evan": ((0.30, -0.50, 0.42), (0.0, 0.10, 0.02), 70),  # replaced by cam=photo_cameras.json:evan
    "rear": ((-0.25, 0.75, 0.30), (0, 0.12, 0.02), 70),
    "ports": ((0.10, 0.52, 0.10), (0.03, 0.2, 0.025), 50),
    "switch": ((-0.26, 0.36, 0.10), (-0.16, 0.217, 0.022), 85),
    "right": ((0.62, 0.02, 0.16), (0.16, 0.11, 0.025), 60),
    "under": ((0.0, 0.109, -1.0), (0, 0.109, 0), 85),
    "keys": ((-0.14, -0.10, 0.22), (-0.09, 0.085, 0.05), 50),
    "keysr": ((0.06, -0.12, 0.22), (0.07, 0.085, 0.05), 50),
    "console": ((0.13, -0.10, 0.20), (0.155, 0.07, 0.04), 50),
    "badge": ((-0.14, 0.03, 0.22), (-0.13, 0.15, 0.06), 50),
    "door": ((0.03, 0.02, 0.20), (0.0, 0.16, 0.06), 50),
    "corner": ((0.33, 0.36, 0.15), (0.17, 0.2, 0.045), 60),
    "low": ((-0.30, -0.22, 0.10), (-0.08, 0.06, 0.04), 50),
    "side": ((0.8, 0.109, 0.032), (0, 0.109, 0.032), 0),  # orthographic, from the right
    "front": ((0, -0.8, 0.032), (0, 0, 0.032), 0),
    "back": ((0, 0.9, 0.032), (0, 0, 0.032), 0),
    "plan": ((0, 0.109, 0.8), (0, 0.109, 0), 0),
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
w.node_tree.nodes["Background"].inputs[1].default_value = 0.5
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


rear = view in ("rear", "switch", "ports", "back", "corner")
if view == "under":
    area((0.0, 0.1, -1.2), (0, 0.1, 0), 1.2, 14)
else:
    area((-0.6 if not rear else 0.6, -0.5 if not rear else 1.0, 1.1), (0, 0.1, 0), 0.8, 16)
    area((0.9, 0.7 if not rear else -0.5, 0.9), (0, 0.1, 0), 0.9, 9)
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
