"""Render trashcan.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> seat|side|back|top [grey] [nonormal] [s=0.57]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "trashcan.glb"))
bpy.context.view_layer.update()

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, lens = {
    "seat": ((0, -0.45, 0.9), (0, 0, 0.17), 70),  # as by someone sitting at the desk
    "side": ((0.25, -1.0, 0.22), (0, 0, 0.15), 75),
    "back": ((-0.3, 0.95, 0.4), (0, 0, 0.15), 75),  # the seam
    "top": ((0, -0.02, 1.0), (0, 0, 0), 85),
}[view]
cd.lens = lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.57))
sc.render.resolution_x, sc.render.resolution_y = int(1400 * s), int(1400 * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.3
sc.world = w


def light(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.energy, l.size = e, size
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


light((0.7, -1.2, 1.6), (0, 0, 0.15), 1.0, 90)
light((-1.2, -0.3, 1.0), (0, 0, 0.15), 1.2, 40)
light((0.9, 1.1, 0.9), (0, 0, 0.15), 1.2, 30)
if "grey" in opts:
    g = bpy.data.materials.new("grey")
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(g)
if "nonormal" in opts:
    for m in bpy.data.materials:
        for l in [l for l in m.node_tree.links if l.to_socket.name == "Normal"]:
            m.node_tree.links.remove(l)
bpy.ops.mesh.primitive_plane_add(size=6, location=(0, 0, -0.0005))
m = bpy.data.materials.new("floor")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.45, .40, .33, 1)
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 48
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
