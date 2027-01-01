"""Render gameshelf.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> quarter|front|top|low [grey] [nonormal] [s=1]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "gameshelf.glb"))

for m in bpy.data.materials:
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    if "grey" in opts:
        for k in ("Base Color", "Roughness", "Metallic"):
            for l in list(b.inputs[k].links):
                nt.links.remove(l)
        b.inputs["Base Color"].default_value = (.6, .6, .6, 1)
        b.inputs["Roughness"].default_value = .6
    if "grey" in opts or "nonormal" in opts:
        for l in list(b.inputs["Normal"].links):
            nt.links.remove(l)

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, cd.lens = {
    "quarter": ((-1.25, -1.56, 1.65), (0.0, 0.0, 0.42), 28),  # standing, 2 m from its middle
    "front": ((0.0, -3.2, 0.9), (0.0, 0.0, 0.43), 40),
    "top": ((0.5, -0.9, 1.65), (0.1, 0.0, 0.75), 35),
    "low": ((0.75, -1.1, 0.75), (0.2, 0.1, 0.4), 35),  # into the bays, as from a chair
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 1))
sc.render.resolution_x, sc.render.resolution_y = int(960 * s), int(640 * s)

warm = (1.0, .78, .55)
w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, .86, .7, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.15
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy, l.color = size, e, warm
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


area((-1.2, -1.8, 2.2), (0, 0, 0.5), 0.8, 110)  # a ceiling lamp out in the room
area((1.8, -1.4, 1.2), (0, 0, 0.5), 1.5, 35)
for at, turn, c in (((0, 0, -0.0005), (0, 0, 0), (.30, .17, .09)), ((0, 0.2005, 0), (1.5708, 0, 0), (.35, .2, .1))):
    bpy.ops.mesh.primitive_plane_add(size=12, location=at, rotation=turn)
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*c, 1)
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .8
    bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
