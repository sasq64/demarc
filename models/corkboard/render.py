"""Render corkboard.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> front|corner"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
out, view = sys.argv[sys.argv.index("--") + 1:][:2]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "corkboard.glb"))
sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start = 0.01
pos, tgt, cd.lens = {"front": ((0, -1.3, 0), (0, 0, 0), 50), "corner": ((0.15, -0.35, 0.0), (0.33, 0, 0.18), 50)}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
sc.render.resolution_x, sc.render.resolution_y = 1000, 700
w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.4
sc.world = w
l = bpy.data.lights.new("a", "AREA")
l.energy, l.size = 30, 0.5
o = bpy.data.objects.new("a", l)
sc.collection.objects.link(o)
o.location = (-0.9, -1.0, 1.0)
o.rotation_euler = (Vector((0, 0, 0)) - o.location).to_track_quat("-Z", "Y").to_euler()
bpy.ops.mesh.primitive_plane_add(size=6, location=(0, 0.0005, 0), rotation=(1.5708, 0, 0))
sc.render.engine = "CYCLES"
sc.cycles.samples = 48
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
