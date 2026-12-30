"""Render spectrum.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [press] [all] [eevee] [grey] [nonormal] [s=scale]"""

import math
import os
import sys

import bpy
from mathutils import Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "spectrum.glb"))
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
            o.location.z -= L.TRAVEL / 1000

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
W, H = 1920, 1280
ROLL = {"three": 0.189}
pos, tgt, lens = {
    "top": ((0.0, 0.066, 0.75), (0, 0.068, 0), 100),
    "three": ((-0.226, -0.149, 0.221), (-0.016, 0.057, 0.010), 43.5),  # fitted to Nico Kaiser's photo, with ROLL
    "bertram": ((-0.19, -0.29, 0.36), (0.0, 0.06, 0.0), 62),
    "rear": ((0.0, 0.52, 0.24), (0, 0.075, 0.0), 62),
    "ports": ((0.03, 0.33, 0.07), (0.03, 0.14, 0.012), 50),
    "under": ((0.0, 0.072, -0.75), (0, 0.072, 0), 100),
    "close": ((-0.105, -0.045, 0.13), (-0.062, 0.062, 0.017), 50),
    "corner": ((0.14, -0.08, 0.12), (0.085, 0.035, 0.012), 50),
    "side": ((-0.6, 0.072, 0.015), (0, 0.072, 0.015), 0),  # orthographic, from the left
    "low": ((0.02, -0.235, 0.185), (0.012, 0.05, 0.012), 39),  # as the Fuller Box photo, 16:9
    "tq": ((-0.15, -0.23, 0.25), (0.058, 0.022, 0.008), 125),
    "tq_left": ((-0.25, -0.19, 0.28), (-0.066, 0.078, 0.016), 105),
    "leftgap": ((-0.19, 0.0, 0.07), (-0.112, 0.06, 0.016), 90),
    "logo": ((-0.07, 0.06, 0.12), (-0.07, 0.125, 0.03), 50),
}[view]
cam.location = pos
if view == "low":
    H = 1080
if lens:
    cd.lens = lens
else:
    cd.type, cd.ortho_scale, H = "ORTHO", 0.17, 480
cam.rotation_euler = ((Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y") @ Quaternion((0, 0, 1), ROLL.get(view, 0))).to_euler()
if view == "under":
    cam.rotation_euler = (math.pi, 0, math.pi)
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


rear = view in ("rear", "ports")
area((-0.5 if not rear else 0.5, -0.3 if not rear else 0.9, 1.0), (0, 0.07, 0), 0.6, 14)
area((0.8, 0.6 if not rear else -0.4, 0.8), (0, 0.07, 0), 0.7, 8)
if view == "under":
    area((0.4, -0.4, -1), (0, 0.07, 0), 0.8, 16)
else:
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
