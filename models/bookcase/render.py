"""Render bookcase.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> front|seat|side|shelf [s=0.6]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "bookcase.glb"))

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, cd.lens = {
    "front": ((3.6, -0.3, 1.2), (0.14, 0.0, 0.875), 40),
    "seat": ((2.25, -0.70, 1.18), (0.14, 0.0, 0.95), 28),  # as from the desk
    "side": ((2.2, -2.6, 1.5), (0.14, 0.0, 0.875), 40),
    "shelf": ((0.95, -0.45, 1.25), (0.14, 0.05, 1.1), 35),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(1200 * s), int(1600 * s)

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


area((2.4, -1.6, 2.6), (0, 0, 0.9), 1.2, 220)
area((2.0, 1.8, 1.4), (0, 0, 0.9), 1.5, 80)
for at, turn in (((0, 0, -0.0005), (0, 0, 0)), ((-0.014, 0, 0), (0, 1.5708, 0))):
    bpy.ops.mesh.primitive_plane_add(size=12, location=at, rotation=turn)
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
