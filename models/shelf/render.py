"""Render shelf.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> seat|side|under|top [s=0.6] [grey]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "room"))
sys.dont_write_bytecode = True
import plan

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "shelf.glb"))

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
seat = tuple(s - o for s, o in zip(plan.SEAT, plan.SHELF[0]))
pos, tgt, cd.lens = {
    "seat": (seat, (0.0, -0.10, -0.10), 24),  # as from the desk
    "side": ((1.45, -1.05, -0.32), (0.30, -0.16, -0.12), 40),
    "under": ((0.95, -0.75, -0.45), (0.45, -0.12, -0.12), 50),  # a bracket from below
    "top": ((0.9, -1.6, 0.7), (0.0, -0.18, -0.08), 40),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(1600 * s), int(1200 * s)
if "grey" in opts:
    for m in bpy.data.materials:
        m.node_tree.links.clear()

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


area((1.4, -2.0, 1.0), (0, -0.18, -0.1), 1.2, 160)
area((-1.2, -1.6, -1.0), (0, -0.18, -0.1), 1.5, 90)
bpy.ops.mesh.primitive_plane_add(size=12, location=(0, 0.0005, 0), rotation=(1.5708, 0, 0))  # the wall
m = bpy.data.materials.new("wall")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.62, .6, .57, 1)
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
