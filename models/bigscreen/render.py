"""Render bigscreen.glb re-imported: blender -b -t 5 -P render.py -- <out.png> <front|side|corner> [picture.png]"""

import os
import sys

import bpy
from mathutils import Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view = a[0], a[1]
picture = a[2] if len(a) > 2 else os.path.join(os.path.dirname(HERE), "party", "textures", "big_picture.png")
VIEWS = {"front": ((0, -22, -3), (0, 0, -0.5), 30), "side": ((-15, -12, -4), (0, 0.2, -0.5), 30), "corner": ((-8.5, -3.5, 2.5), (-6.4, 0.2, 4.6), 35)}

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "bigscreen.glb"))
sc = bpy.context.scene
mat = bpy.data.materials.new("on")
mat.use_nodes = True
nt = mat.node_tree
b = nt.nodes["Principled BSDF"]
b.inputs["Base Color"].default_value = (0, 0, 0, 1)
if os.path.exists(picture):
    t = nt.nodes.new("ShaderNodeTexImage")
    t.image = bpy.data.images.load(picture)
    nt.links.new(t.outputs[0], b.inputs["Emission Color"])
    b.inputs["Emission Strength"].default_value = 1.0
screen = bpy.data.objects["Screen"]
screen.data.materials.clear()
screen.data.materials.append(mat)
bpy.ops.mesh.primitive_plane_add(size=60, location=(0, 0, L.FLOOR))
w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (0.05, 0.06, 0.08, 1)
sc.world = w
sun = bpy.data.objects.new("key", bpy.data.lights.new("key", "AREA"))
sun.data.energy, sun.data.size = 30000, 10
sun.location = (-12, -18, 12)
sun.rotation_euler = (Vector((0, 0, 0)) - Vector(sun.location)).to_track_quat("-Z", "Y").to_euler()
sc.collection.objects.link(sun)
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
pos, tgt, cd.lens = VIEWS[view]
cd.clip_end = 300
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.render.resolution_x, sc.render.resolution_y = 1280, 960
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
