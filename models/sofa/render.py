"""Render sofa.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [eevee] [grey] [nonormal] [day] [w=960]
Views: q3 (standing, 1.65 m up and 2.5 m off), front, side, top, near (an arm and the seams), back, low."""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "sofa.glb"))
sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.05, 60
pos, tgt, lens, aspect = {
    "q3": ((-1.55, -1.96, 1.65), (0.0, 0.0, 0.40), 40, 0.62),
    "front": ((0.0, -3.6, 1.0), (0.0, 0.0, 0.40), 50, 0.5),
    "side": ((14.0, 0.0, 0.40), (0.0, 0.0, 0.40), 400, 0.9),
    "top": ((0.0, -0.01, 5.0), (0.0, 0.0, 0.0), 70, 0.5),
    "near": ((-1.45, -1.05, 1.05), (-0.72, -0.25, 0.50), 50, 0.75),
    "back": ((1.7, 2.3, 1.5), (0.0, 0.0, 0.40), 40, 0.62),
    "low": ((-1.3, -2.2, 0.5), (0.0, 0.0, 0.38), 40, 0.5),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
cd.lens = lens
w = int(next((o[2:] for o in opts if o.startswith("w=")), 960))
sc.render.resolution_x, sc.render.resolution_y = w, int(w * aspect)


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


def area(p, t, size, e, kelvin=2700):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    try:
        l.use_temperature, l.temperature = True, kelvin
    except AttributeError:
        l.color = (1.0, 0.63, 0.32) if kelvin < 4000 else (1, 1, 1)
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


sofa = bpy.data.objects["Sofa"]
# brown carpet, and wood panelling well behind
plane("floor", [(-8, -8, 0), (8, -8, 0), (8, 8, 0), (-8, 8, 0)], mat("floor", (0.16, 0.10, 0.06), 0.95))
if view not in ("side", "back"):
    plane("wall", [(-8, 1.2, 0), (8, 1.2, 0), (8, 1.2, 2.4), (-8, 1.2, 2.4)], mat("wall", (0.22, 0.12, 0.06), 0.6))
wd = bpy.data.worlds.new("w")
wd.use_nodes = True
wd.node_tree.nodes["Background"].inputs[0].default_value = (1, 0.8, 0.6, 1)
wd.node_tree.nodes["Background"].inputs[1].default_value = 0.08
sc.world = wd
if "grey" in opts:
    sofa.data.materials[0] = mat("grey", (0.6, 0.6, 0.6), 0.7)
if "nonormal" in opts:
    nt = sofa.data.materials[0].node_tree
    for l in [l for l in nt.links if l.to_socket.name == "Normal"]:
        nt.links.remove(l)
k = 6500 if "day" in opts or "grey" in opts else 2700
gain = 1.0 if k > 4000 else 1.25  # a 2700 K lamp gives less light a watt
area((-1.6, -2.2, 2.3), (0, 0, 0.4), 1.2, 95 * gain, k)  # a ceiling lamp in front
area((2.2, -1.0, 1.5), (0, 0, 0.5), 0.6, 32 * gain, k)  # a floor lamp at the side
area((0.5, 2.6, 2.2), (0, 0, 0.5), 1.0, 26 * gain, k)
if "eevee" in opts:
    sc.render.engine = "BLENDER_EEVEE"
else:
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 96
    sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
