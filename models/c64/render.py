"""Render c64.glb re-imported, so what is judged is what ships.
  blender -b -P render.py -- <out.png> <view> [press] [blend] [scale]"""

import json
import math
import os
import sys

import bpy
from mathutils import Euler, Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
src = next((o for o in opts if o.endswith(".blend")), None)
if src:
    bpy.ops.wm.open_mainfile(filepath=src)
else:
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "c64.glb"))
if "press" in opts:
    for i, o in enumerate(x for x in bpy.data.objects if x.name.startswith("Key_")):
        if "all" in opts or i % 3 == 0:
            o.location.z -= 0.004

sc = bpy.context.scene
cams = json.load(open(os.path.join(HERE, "photo_cameras.json")))
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
W, H = 1600, 900
if view in cams:
    c = cams[view]
    W, H = c["size"]
    cd.sensor_width, cd.lens = 36, c["f"] / max(W, H) * 36
    cam.matrix_world = Matrix.Translation([v / 1000 for v in c["pos"]]) @ Matrix(c["rot"]).to_4x4()
else:
    pos, tgt, lens = {
        "user": ((0.0, -0.33, 0.42), (0, 0.085, 0.05), 32),
        "close": ((-0.11, -0.10, 0.27), (-0.09, 0.075, 0.06), 45),
        "right": ((0.52, 0.06, 0.16), (0.2, 0.135, 0.025), 70),
        "rear": ((0.12, 0.62, 0.17), (0.0, 0.2, 0.025), 50),
        "under": ((0.05, -0.05, -0.75), (0, 0.1, 0), 50),
        "badge": ((-0.12, 0.02, 0.24), (-0.12, 0.17, 0.07), 60),
        "legends": ((-0.02, 0.0, 0.45), (-0.02, 0.079, 0.06), 45),
        "frow": ((0.05, -0.12, 0.12), (0.08, 0.08, 0.06), 50),
    }[view]
    cd.lens = lens
    cam.location = pos
    cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(W * s), int(H * s)
sc.render.film_transparent = False

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.45
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


rear = view in ("BL", "rear")
sg = -1 if rear else 1
area((-0.5 * sg, -0.3 if not rear else 0.9, 1.1), (0, 0.1, 0), 0.5, 12)
area((0.9, 0.7 if not rear else -0.4, 0.9), (0, 0.1, 0), 0.7, 7)
if view == "under":
    area((0.4, -0.4, -1), (0, 0.1, 0), 0.8, 12)
else:
    bpy.ops.mesh.primitive_plane_add(size=6, location=(0, 0, -0.0016))
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.9, .9, .9, 1)
    bpy.context.object.data.materials.append(m)
if "eevee" in opts:
    sc.render.engine = "BLENDER_EEVEE"
else:
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 48
    sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
