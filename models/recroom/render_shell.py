"""Render shell.glb re-imported, lit by warm bulbs where plan.py has the lamps.
  blender -b -t 5 -P render_shell.py -- <out prefix> <view,view,...> [s=1] [samples=48] [grey]"""

import os
import sys

import bpy
from mathutils import Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan as P

a = sys.argv[sys.argv.index("--") + 1:]
out, views, opts = a[0], a[1].split(","), a[2:]
opt = lambda k, d: float(next((o[len(k) + 1:] for o in opts if o.startswith(k + "=")), d))
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "shell.glb"))
sc = bpy.context.scene
VIEWS = {  # position, target, lens
    "seat": (P.SEAT, (2.4, -2.0, 0.9), 15),
    "desk": (P.SEAT, (P.SEAT[0], 2.6, 1.0), 15),
    "sofa": (P.SOFA_SEAT, (-3.8, -0.5, 0.95), 15),
    "sofastair": (P.SOFA_SEAT, (2.4, -2.2, 1.0), 18),
    "corner": ((3.6, 2.4, 1.65), (-2.0, -1.6, 0.7), 15),
    "stair": ((0.1, 0.1, 1.45), (1.9, -1.75, 0.75), 18),
    "foot": ((0.2, -0.9, 1.1), (1.1, -1.75, 0.55), 24),
    "doors": ((2.6, 0.3, 1.3), (2.6, -1.72, 0.9), 18),
    "door1": ((1.5, -1.0, 0.7), (1.95, -1.72, 0.45), 35),
    "up": ((0.1, -2.15, 1.6), (3.8, -2.15, 2.9), 16),
    "carpet": ((-0.5, 0.5, 1.2), (0.3, 1.2, 0.0), 28),
    "panel": ((0, 1.4, 1.2), (0.4, 2.6, 1.2), 28),
    "top": ((0, 0, 14.0), (0, 0.001, 0), 50),
}
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.02, 50
s = opt("s", 1)
sc.render.resolution_x, sc.render.resolution_y = int(960 * s), int(600 * s)
w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (0, 0, 0, 1)
sc.world = w

for p, watt in ((P.PENDANT[1], 70), (P.TABLE_LAMP[1], 28), (P.FLOOR_LAMP[1], 40), (P.STAIR_LIGHT[1], 22)):
    l = bpy.data.lights.new("l", "POINT")
    l.energy, l.shadow_soft_size, l.color = watt, 0.06, (1.0, 0.72, 0.42)  # about 2700 K
    o = bpy.data.objects.new("l", l)
    sc.collection.objects.link(o)
    o.location = p

if "grey" in opts:
    g = bpy.data.materials.new("grey")
    for o in bpy.data.objects:
        if o.type == "MESH":
            for i in range(len(o.data.materials)):
                o.data.materials[i] = g
if "top" in views:
    bpy.data.objects["Ceiling"].hide_render = True
sc.render.engine = "CYCLES"
sc.cycles.samples = int(opt("samples", 48))
sc.cycles.use_denoising = True
sc.cycles.max_bounces = 6
sc.view_settings.view_transform = "Filmic" if "Filmic" in [i.identifier for i in type(sc.view_settings).bl_rna.properties["view_transform"].enum_items] else sc.view_settings.view_transform
sc.view_settings.exposure = opt("ev", 0)
sc.render.image_settings.file_format = "PNG"
for v in views:
    pos, tgt, lens = VIEWS[v]
    cam.location = pos
    cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
    cd.lens = lens
    sc.render.filepath = out + v + ".png"
    bpy.ops.render.render(write_still=True)
