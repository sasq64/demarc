"""Render shell.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render_shell.py -- <out prefix> <view,view,...> [s=0.8] [eevee] [dark]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan

a = sys.argv[sys.argv.index("--") + 1:]
out, views, opts = a[0], a[1].split(","), a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "shell.glb"))
sc = bpy.context.scene
sx, sy, sz = plan.SEAT
VIEWS = {  # position, target, lens
    "seat": ((sx, sy, sz), (sx, 1.8, sz - 0.02), 15),
    "door": ((0.85, -1.62, 1.62), (-0.35, 1.8, 1.05), 15),
    "bed": ((-1.25, -0.5, 1.25), (1.5, 0.1, 1.1), 15),
    "left": ((1.3, -0.2, 1.4), (-1.5, 0.1, 1.2), 15),
    "back": ((-0.6, 1.2, 1.5), (0.3, -1.8, 1.1), 16),
    "poster": ((0.45, 0.85, 1.62), (0.86, 1.8, 1.82), 35),
    "poster2": ((0.9, 0.9, 1.3), (1.5, 0.42, 1.2), 30),
    "doorclose": ((0.1, -0.55, 1.25), (0.72, -1.8, 1.05), 28),
    "handle": ((0.3, -1.25, 1.12), (0.5, -1.8, 1.0), 40),
    "socket": ((0.9, 0.3, 0.5), (1.5, 0.84, 0.16), 40),
    "floor": ((0.9, -1.2, 1.5), (-0.2, -0.5, 0.0), 22),
    "lamp": ((0.9, -0.9, 1.3), (0, 0, 2.1), 30),
    "top": ((0, 0, 9.0), (0, 0.001, 0), 60),
}
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.02, 50
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.8))
sc.render.resolution_x, sc.render.resolution_y = int(1280 * s), int(800 * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (0.02, 0.03, 0.07, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.6
sc.world = w
def light(p, energy, radius=0.12):
    l = bpy.data.lights.new("l", "POINT")
    l.energy, l.shadow_soft_size, l.color = energy, radius, (1.0, 0.80, 0.58)
    o = bpy.data.objects.new("l", l)
    sc.collection.objects.link(o)
    o.location = p


if "dark" in opts:
    light((0.35, 1.45, 1.05), 12, 0.05)
else:
    light((0.25, 0.2, 1.55), 22)
    light((-0.5, -0.9, 1.3), 7)
if "eevee" in opts:
    sc.render.engine = "BLENDER_EEVEE"
else:
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 64
    sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.image_settings.file_format = "PNG"
sc.render.image_settings.color_mode = "RGB"
for view in views:
    pos, tgt, cd.lens = VIEWS[view]
    cam.location = pos
    cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
    for n in ("Ceiling", "Ceiling_Lamp"):
        bpy.data.objects[n].hide_render = view == "top"
    sc.render.filepath = os.path.abspath(out + view + ".png")
    bpy.ops.render.render(write_still=True)
