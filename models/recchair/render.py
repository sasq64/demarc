"""Render recchair.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> front|side|back|joint|ortho [s=0.6] [grey] [nonormal]
Warm light, about 2700 K. `ortho` is a true side view, 1 px per mm at s=1, for laying over a photo."""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "recchair.glb"))

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, cd.lens = {
    "front": ((1.05, 1.75, 1.65), (0.0, 0.0, 0.40), 50),  # standing in the room
    "side": ((2.6, 0.15, 0.75), (0.0, 0.0, 0.43), 70),
    "back": ((-1.0, -2.1, 1.1), (0.0, 0.0, 0.43), 60),
    "joint": ((0.62, 0.50, 0.66), (0.19, 0.17, 0.42), 70),  # a front leg, the rails and the seat
    "ortho": ((5.0, 0.0, 0.45), (0.0, 0.0, 0.45), 50),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(1600 * s), int(1200 * s)
if view == "ortho":
    cd.type, cd.ortho_scale = "ORTHO", 1.0
    sc.render.resolution_x = sc.render.resolution_y = int(1000 * s)
for m in bpy.data.materials:
    if "grey" in opts:
        nt = m.node_tree
        nt.links.clear()
        nt.links.new(nt.nodes["Principled BSDF"].outputs[0], nt.nodes["Material Output"].inputs[0])
    elif "nonormal" in opts:
        for l in [l for l in m.node_tree.links if l.to_socket.name == "Normal"]:
            m.node_tree.links.remove(l)

WARM = (1.0, 0.72, 0.46)  # about 2700 K
w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1.0, 0.85, 0.7, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.18
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy, l.color = size, e, WARM
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


k = -1 if view == "back" else 1
area((1.6 * k, 1.6 * k, 2.3), (0, 0, 0.4), 1.0, 260)
area((-1.8 * k, 0.6 * k, 1.5), (0, 0, 0.4), 1.5, 90)
bpy.ops.mesh.primitive_plane_add(size=12)
sc.render.film_transparent = bpy.context.object.hide_render = view == "ortho"
m = bpy.data.materials.new("floor")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.30, .21, .15, 1)
m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
