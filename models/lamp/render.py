"""Render lamp.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [night] [eevee] [s=0.6]"""

import math
import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "lamp.glb"))
bpy.context.view_layer.update()
night = "night" in opts

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
W, H = 1400, 1400
pos, tgt, lens = {
    "seat": ((0.53, -1.06, 0.46), (0.08, -0.08, 0.27), 55),  # from plan.SEAT
    "side": ((0.75, 0.75, 0.30), (0.07, -0.07, 0.28), 60),
    "back": ((-0.75, -0.75, 0.42), (0.07, -0.07, 0.28), 60),
    "front": ((0.95, -0.55, 0.50), (0.08, -0.08, 0.27), 60),
    "shade": ((0.33, 0.02, 0.36), (0.20, -0.20, 0.475), 50),
    "under": ((0.36, -0.42, 0.12), (0.21, -0.21, 0.45), 45),
    "elbow": ((0.10, 0.30, 0.50), (-0.06, 0.06, 0.44), 70),
    "base": ((0.30, 0.22, 0.22), (0.0, 0.0, 0.07), 60),
    "pivot": ((0.05, -0.42, 0.50), (0.19, -0.19, 0.48), 60),
    "top": ((0.12, -0.12, 1.5), (0.12, -0.12, 0), 60),
}[view]
cd.lens = lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(W * s), int(H * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.01 if night else 0.3
sc.world = w


def light(kind, p, t, size, e):
    l = bpy.data.lights.new("a", kind)
    l.energy = e
    if kind == "AREA":
        l.size = size
    else:
        l.spot_size, l.shadow_soft_size, l.color = size, 0.02, (1.0, 0.62, 0.33)
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


if night:
    b = bpy.data.objects["Bulb"].matrix_world
    ax = -bpy.data.objects["Shade"].matrix_world.to_3x3().col[2]
    light("SPOT", b.translation + 0.02 * ax, b.translation + ax, math.radians(150), 60)
    bpy.data.materials["bulb"].node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = 8
else:
    light("AREA", (0.6, -1.0, 1.3), (0.1, -0.1, 0.25), 0.8, 35)
    light("AREA", (-0.9, -0.2, 0.9), (0.1, -0.1, 0.25), 1.0, 14)
    light("AREA", (0.9, 0.9, 0.7), (0.1, -0.1, 0.25), 1.0, 12)
bpy.ops.mesh.primitive_plane_add(size=6, location=(0, 0, -0.0005))
m = bpy.data.materials.new("desk")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.45, .27, .13, 1) if night else (.8, .8, .8, 1)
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
