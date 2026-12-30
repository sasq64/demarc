"""Render walllamp.glb re-imported, on a wall, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [lit] [s=0.6]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "walllamp.glb"))
bpy.context.view_layer.update()
lit = "lit" in opts

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
C = (0.0, 0.24, -0.06)
pos, tgt, lens = {
    "front": ((0.0, 1.6, -0.02), C, 70),
    "side": ((1.5, 0.24, -0.05), C, 70),
    "three": ((1.0, 1.05, 0.2), C, 70),
    "seat": ((0.7, 1.0, -0.5), C, 60),  # from a chair, looking up
    "under": ((0.05, 0.5, -0.8), (0, 0.4, -0.1), 50),
    "close": ((0.35, 0.3, 0.18), (0, 0.08, 0.0), 60),
    "far": ((0.9, 2.6, -0.2), C, 70),
}[view]
cd.lens = lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(1400 * s), int(1400 * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.02 if lit else 0.35
sc.world = w


def light(kind, p, t, size, e):
    l = bpy.data.lights.new("a", kind)
    l.energy = e
    if kind == "AREA":
        l.size = size
    else:
        l.shadow_soft_size, l.color = 0.03, (1.0, 0.62, 0.33)
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


if lit:
    g = bpy.data.objects["WallLamp_Glow"]
    g.visible_shadow = False
    light("POINT", g.matrix_world.translation, C, 0, 12)
else:
    light("AREA", (0.8, 1.4, 0.9), C, 0.8, 14)
    light("AREA", (-1.0, 0.9, 0.2), C, 1.0, 5)
    light("AREA", (0.2, 0.8, -1.0), C, 1.0, 4)
bpy.ops.mesh.primitive_plane_add(size=6, location=(0, -0.0005, 0), rotation=(1.5707963, 0, 0))
m = bpy.data.materials.new("wall")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.72, .68, .58, 1)
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
