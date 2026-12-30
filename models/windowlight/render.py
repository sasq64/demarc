"""Render windowlight.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> front|low|top [grey] [s=0.5]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "windowlight.glb"))
bpy.context.view_layer.update()

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, lens, res = {
    "front": ((0.5, -2.4, -1.25), (0, 0, -0.48), 80, (700, 1400)),  # as the reference photo, from below the shade
    "low": ((0.0, -2.0, -1.2), (0, 0, -0.88), 400, (1000, 1000)),  # seated 2 m away, eyes 1.2 m over the floor
    "top": ((0.3, -0.5, -0.3), (0, 0, -0.03), 85, (1000, 1000)),  # the canopy and its grip
}[view]
cd.lens = lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.5))
sc.render.resolution_x, sc.render.resolution_y = int(res[0] * s), int(res[1] * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.4
sc.world = w


def light(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.energy, l.size = e, size
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


light((1.2, -1.6, -0.2), (0, 0, -0.6), 0.8, 22)
light((-1.5, -0.8, -0.9), (0, 0, -0.6), 1.0, 9)
if "grey" in opts:
    g = bpy.data.materials.new("grey")
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(g)
sc.render.engine = "CYCLES"
sc.cycles.samples = 48
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
