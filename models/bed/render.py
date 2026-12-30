"""Render bed.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [eevee] [s=0.6] [lamp]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "bed.glb"))
sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.05, 50
pos, tgt, cd.lens = {
    "room": ((2.0, 1.5, 1.45), (0.0, 0.05, 0.38), 32),
    "seat": ((1.76, 1.32, 1.18), (0.0, 0.0, 0.4), 28),  # from the desk chair
    "foot": ((0.9, 2.6, 0.95), (0.05, 0.4, 0.4), 40),
    "head": ((1.25, -0.25, 1.15), (-0.05, -0.68, 0.6), 40),
    "side": ((2.6, 0.0, 0.7), (0.0, 0.0, 0.42), 35),
    "low": ((1.5, 1.4, 0.25), (0.1, 0.2, 0.3), 30),
    "corner": ((1.0, 1.55, 0.8), (0.4, 0.85, 0.42), 50),
    "top": ((0.0, 0.0, 4.2), (0.0, 0.0, 0.4), 50),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(1600 * s), int(1100 * s)


def mat(name, c, rough=0.8):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*c, 1)
    b.inputs["Roughness"].default_value = rough
    return m


def plane(name, verts, m):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], [(0, 1, 2, 3)])
    o = bpy.data.objects.new(name, me)
    sc.collection.objects.link(o)
    me.materials.append(m)


def area(p, t, size, e, c=(1, 1, 1)):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy, l.color = size, e, c
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


# the corner of the room the bed stands in
x0, y0 = L.BOX[0], L.BOX[2]
plane("floor", [(x0, y0, 0), (5, y0, 0), (5, 5, 0), (x0, 5, 0)], mat("floor", (0.45, 0.36, 0.25), 0.5))
plane("wall_x", [(x0, y0, 0), (x0, 5, 0), (x0, 5, 2.4), (x0, y0, 2.4)], mat("wall", (0.82, 0.8, 0.72)))
plane("wall_y", [(x0, y0, 0), (x0, y0, 2.4), (5, y0, 2.4), (5, y0, 0)], bpy.data.materials["wall"])
w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.05 if "lamp" in opts else 0.22
sc.world = w
if "lamp" in opts:
    area((1.6, 1.6, 1.2), (0, 0, 0.5), 0.15, 60, (1, 0.8, 0.55))
else:
    area((1.8, 0.8, 2.3), (0, 0, 0.4), 1.2, 75)
    area((1.2, 2.6, 1.6), (0, 0.3, 0.4), 1.0, 22)
if "eevee" in opts:
    sc.render.engine = "BLENDER_EEVEE"
else:
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 64
    sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
