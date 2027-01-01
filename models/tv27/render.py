"""Render tv27.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [grey] [on] [w=960]
Views: front sofa side back controls top rear."""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "tv27.glb"), merge_vertices=True)
sc = bpy.context.scene
pos, tgt, lens = {
    "front": ((0, -3.0, .26), (0, 0, .26), 100),
    "sofa": ((.75, -2.1, .5), (0, 0, .25), 75),  # a sofa seat: 2.1 m in front, the eye 0.5 m over the base
    "side": ((-3.0, 0, .26), (0, 0, .26), 110),
    "back": ((.9, 2.0, .6), (0, 0, .25), 70),
    "rear": ((0, 3.0, .26), (0, 0, .26), 100),
    "controls": ((.17, -.8, .56), (.305, -.225, .45), 85),
    "top": ((-.5, -1.2, 1.3), (0, 0, .25), 50),
}[view]
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.lens, cd.clip_start = lens, .01
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
W = int(next((o[2:] for o in opts if o.startswith("w=")), 960))
sc.render.resolution_x, sc.render.resolution_y, sc.render.resolution_percentage = W, W * 3 // 4, 100
sc.render.filepath = os.path.abspath(out)
sc.view_settings.view_transform = "Standard"

if "grey" in opts:
    for m in bpy.data.materials:
        nt = m.node_tree
        b = nt.nodes["Principled BSDF"]
        for s in ("Base Color", "Normal", "Roughness", "Metallic"):
            for l in list(b.inputs[s].links):
                nt.links.remove(l)
        b.inputs["Base Color"].default_value = (.6, .6, .58, 1)
        b.inputs["Roughness"].default_value = .6
for m in bpy.data.materials:
    if "emissive_on" in m and "on" in opts:
        b = m.node_tree.nodes["Principled BSDF"]
        b.inputs["Emission Color"].default_value = (*m["emissive_on"], 1)
        b.inputs["Emission Strength"].default_value = 3
if "on" in opts:
    b = bpy.data.materials["Screen"].node_tree.nodes["Principled BSDF"]
    b.inputs["Emission Color"].default_value = (.25, .3, .5, 1)
    b.inputs["Emission Strength"].default_value = 1.0

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, .82, .62, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = .25
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy, l.color = size, e, (1, .78, .55)
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


sg = -1 if pos[1] > .3 else 1
area((-1.4 * sg, -1.6 * sg, 1.9), (0, 0, .25), 1.0, 140)
area((1.8 * sg, -.4 * sg, 1.3), (0, 0, .25), 1.2, 60)
bpy.ops.mesh.primitive_plane_add(size=10, location=(0, 0, 0))
m = bpy.data.materials.new("floor")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.45, .3, .2, 1)
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 48
sc.cycles.use_denoising = True
bpy.ops.render.render(write_still=True)
