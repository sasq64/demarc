"""Render books.glb re-imported, the books stood in a row.
  blender -b -t 5 -P render.py -- <out.png> fronts|backs|spines|pile [s=1]"""

import math
import os
import sys

import bpy
from mathutils import Euler, Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "books.glb"))

x = 0.0
for i, (name, _, w, h, t, _) in enumerate(L.BOOKS):
    w, h, t = w / 1000, h / 1000, t / 1000
    o = bpy.data.objects[name]
    if view == "spines":  # as in the shelf, the spines to -Y
        o.matrix_world = Matrix.Translation((x, w / 2, h / 2)) @ Matrix(((0, 0, 1), (1, 0, 0), (0, 1, 0))).to_4x4()
        x += t + 0.001
    elif view == "pile":
        o.matrix_world = Matrix.Translation((0, 0, x)) @ Euler((0, 0, math.radians(90 + 9 * i))).to_matrix().to_4x4()
        x += t
    else:  # upright, the front or the back to -Y
        turn = Matrix(((1, 0, 0), (0, 0, -1), (0, 1, 0))) if view == "fronts" else Matrix(((-1, 0, 0), (0, 0, 1), (0, 1, 0)))
        o.matrix_world = Matrix.Translation((x + w / 2, t if view == "backs" else 0, h / 2)) @ turn.to_4x4()
        x += w + 0.02

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, cd.lens = {
    "fronts": ((x / 2, -1.6, 0.16), (x / 2, 0, 0.12), 70),
    "backs": ((x / 2, -1.6, 0.16), (x / 2, 0, 0.12), 70),
    "spines": ((0.22, -0.6, 0.2), (x / 2, 0, 0.12), 70),
    "pile": ((0.45, -0.55, 0.45), (0, 0, 0.03), 60),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 1))
wide = view in ("fronts", "backs")
sc.render.resolution_x, sc.render.resolution_y = int((1600 if wide else 900) * s), int((600 if wide else 800) * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.6
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


area((-0.8, -1.4, 1.4), (0.3, 0, 0.1), 1.0, 30)
area((1.5, -1.0, 0.8), (0.3, 0, 0.1), 1.2, 12)
bpy.ops.mesh.primitive_plane_add(size=12, location=(0, 0, -0.0005))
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
