"""Render nightlight.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> front|low|back|top [grey] [s=0.5]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "nightlight.glb"))
bpy.context.view_layer.update()

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, lens = {
    "front": ((0.62, -0.25, 0.16), (0, 0, 0.09), 85),  # as from the room, the shelf at chest height
    "low": ((0.45, -0.2, 0.02), (0, 0, 0.09), 70),
    "back": ((-0.4, 0.45, 0.25), (0, 0, 0.08), 70),
    "top": ((0.05, -0.05, 0.9), (0, 0, 0), 85),
}[view]
cd.lens = lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.5))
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


light((0.6, -1.0, 1.0), (0, 0, 0.1), 0.8, 30)
light((-0.9, -0.2, 0.7), (0, 0, 0.1), 1.0, 12)
light((0.9, 0.9, 0.6), (0, 0, 0.1), 1.0, 10)
if "grey" in opts:
    g = bpy.data.materials.new("grey")
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(g)
bpy.ops.mesh.primitive_plane_add(size=6, location=(0, 0, -0.0005))
m = bpy.data.materials.new("shelf")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.62, .42, .22, 1)
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 48
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
