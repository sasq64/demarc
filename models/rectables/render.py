"""Render rectables.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [grey] [nonormal] [eevee] [s=0.6]
Views: all, game, coffee, end, tv (three-quarter from 1.65 m), edge, joint, under, shelf."""

import os
import sys

import bpy
from mathutils import Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "rectables.glb"))
X = {n: x / 1000 for n, (_, x) in L.PIECES.items()}
g, c, e, t = X["Game_Table"], X["Coffee_Table"], X["End_Table"], X["TV_Stand"]

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
W, H = 1600, 1200
pos, tgt, lens = {
    "all": ((0.0, -6.5, 1.65), (0.0, 0.0, 0.3), 32),
    "game": ((g + 1.7, -2.2, 1.65), (g, 0.0, 0.42), 35),
    "coffee": ((c + 1.4, -1.6, 1.65), (c, 0.0, 0.2), 40),
    "end": ((e + 1.0, -1.3, 1.65), (e, 0.0, 0.25), 50),
    "tv": ((t - 1.2, -2.0, 1.65), (t, 0.0, 0.25), 38),
    "tvfront": ((t + 0.2, -1.9, 0.75), (t, 0.0, 0.28), 35),
    "edge": ((c + 0.95, -0.75, 0.62), (c + 0.52, -0.25, 0.37), 50),
    "joint": ((g + 0.95, -1.15, 0.55), (g + 0.46, -0.66, 0.66), 50),
    "under": ((g - 0.3, -1.9, 0.25), (g, 0.0, 0.55), 28),
    "shelf": ((e + 0.7, -0.9, 0.5), (e, 0.0, 0.2), 40),
}[view]
cd.lens = lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(W * s), int(H * s)

WARM = (1.0, 0.62, 0.30)  # about 2700 K
w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (*WARM, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.12
sc.world = w


def area(p, tg, size, energy):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy, l.color = size, energy, WARM
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(tg) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


cx = tgt[0] if view != "all" else 0.0
for dx in ((-3, 0, 3) if view == "all" else (0,)):
    area((cx + dx - 1.2, -1.6, 2.3), (cx + dx, 0, 0.4), 1.0, 160)
    area((cx + dx + 1.8, -1.0, 1.5), (cx + dx, 0, 0.4), 1.5, 55)
bpy.ops.mesh.primitive_plane_add(size=30, location=(0, 0, -0.0005))
m = bpy.data.materials.new("floor")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.30, .17, .08, 1)
m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 1.0
bpy.context.object.data.materials.append(m)
if "grey" in opts:
    gm = bpy.data.materials.new("grey")
    gm.use_nodes = True
    gm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.5, .5, .5, 1)
    for o in bpy.data.objects:
        if o.type == "MESH" and o.name in X:
            o.data.materials.clear()
            o.data.materials.append(gm)
if "nonormal" in opts:
    for mat in bpy.data.materials:
        if mat.node_tree:
            for l in list(mat.node_tree.links):
                if l.to_socket.name == "Normal":
                    mat.node_tree.links.remove(l)
if "eevee" in opts:
    sc.render.engine = "BLENDER_EEVEE"
else:
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 64
    sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
