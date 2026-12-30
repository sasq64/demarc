"""Render desk.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [open] [eevee] [s=0.6]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "desk.glb"))
if "open" in opts:
    for n, d in (("Drawer_1", 0.30), ("Drawer_2", 0.12), ("Drawer_3", 0.0)):
        bpy.data.objects[n].location.y -= d

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
W, H = 1600, 1200
pos, tgt, lens = {
    "front": ((0.05, -1.75, 1.55), (0.0, 0.0, 0.42), 35),
    "seat": ((0.0, -0.855, 1.18), (0.0, 0.0, 0.62), 20),
    "left": ((-1.75, -1.55, 1.05), (0.05, 0.0, 0.36), 40),
    "right": ((1.7, -1.5, 1.15), (0.0, 0.0, 0.36), 40),
    "top": ((0.38, -0.62, 1.12), (0.45, -0.12, 0.72), 30),
    "edge": ((-0.25, -0.72, 0.92), (-0.52, -0.33, 0.66), 50),
    "drawers": ((0.05, -0.95, 0.75), (0.5, -0.3, 0.4), 32),
    "pedestal": ((0.55, -1.25, 0.95), (0.495, -0.34, 0.36), 35),
    "knob": ((0.30, -0.62, 0.72), (0.5, -0.345, 0.57), 60),
    "back": ((-1.3, 1.9, 1.2), (0.0, 0.0, 0.36), 40),
    "under": ((-0.2, -1.3, 0.12), (0.1, 0.0, 0.5), 28),
}[view]
cd.lens = lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(W * s), int(H * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.35
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


sg = -1 if view == "back" else 1
area((-1.5, -1.6 * sg, 2.4), (0, 0, 0.5), 1.2, 110)
area((1.8, -0.8 * sg, 1.6), (0, 0, 0.5), 1.5, 45)
bpy.ops.mesh.primitive_plane_add(size=12, location=(0, 0, -0.0005))
m = bpy.data.materials.new("floor")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.62, .6, .57, 1)
bpy.context.object.data.materials.append(m)
if "eevee" in opts:
    sc.render.engine = "BLENDER_EEVEE"
else:
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 64
    sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
