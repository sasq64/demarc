"""Render boombox.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> front|photo|top|back|close [s=1]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "boombox.glb"))

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, cd.lens = {
    "front": ((0.0, -1.6, 0.25), (0.0, 0.0, 0.2), 50),
    "photo": ((0.05, -0.75, 0.62), (0.0, 0.0, 0.09), 35),  # as the reference photo is taken
    "top": ((0.0, -0.25, 0.9), (0.0, 0.0, 0.1), 40),
    "back": ((0.5, 1.3, 0.5), (0.0, 0.0, 0.15), 50),
    "close": ((-0.02, -0.42, 0.17), (-0.06, 0.0, 0.07), 50),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 1))
sc.render.resolution_x, sc.render.resolution_y = int(1280 * s), int(960 * s)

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


sg = -1 if view == "back" else 1
area((-0.9, -1.2 * sg, 1.3), (0, 0, 0.1), 1.0, 30)
area((1.2, -0.6 * sg, 0.8), (0, 0, 0.1), 1.2, 12)
bpy.ops.mesh.primitive_plane_add(size=12, location=(0, 0, -0.0005))
m = bpy.data.materials.new("floor")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.62, .6, .57, 1)
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
