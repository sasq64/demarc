"""Render window.glb re-imported, in a stand-in for the room, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [day] [bare] [glow] [s=0.6]"""

import math
import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

plan = L.plan
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "window.glb"))
sc = bpy.context.scene

# the street as an engine draws it: its base colour, unlit
st = bpy.data.materials["street"]
nt = st.node_tree
img = {n.image.name.split(".")[0]: n for n in nt.nodes if n.type == "TEX_IMAGE"}
em = nt.nodes.new("ShaderNodeEmission")
src = next(n for k, n in img.items() if "basecolor" in k)
if "glow" in opts:
    add = nt.nodes.new("ShaderNodeMixRGB")
    add.blend_type, add.inputs[0].default_value = "ADD", 1
    nt.links.new(src.outputs[0], add.inputs[1])
    nt.links.new(next(n for k, n in img.items() if "emissive" in k).outputs[0], add.inputs[2])
    src = add
nt.links.new(src.outputs[0], em.inputs[0])
nt.links.new(em.outputs[0], next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL").inputs[0])
bpy.data.objects["Street"].visible_shadow = False


def box(name, b, col, skip=""):
    x0, x1, y0, y1, z0, z1 = b
    bpy.ops.mesh.primitive_cube_add(size=1, location=((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2), scale=(x1 - x0, y1 - y0, z1 - z0))
    o = bpy.context.object
    o.name = name
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*col, 1)
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .8
    o.data.materials.append(m)
    return o


def rel(p):
    return tuple(a - b for a, b in zip(p, L.O))


if "bare" not in opts:
    x0, x1 = L.ROOM_X
    y0, t = L.ROOM_Y0, .1
    paper = (.70, .66, .52)
    W = L.WALL
    box("wall_l", (x0 - t, x0, y0, 0, L.FLOOR, L.CEIL), paper)
    box("wall_r", (x1, x1 + t, y0, 0, L.FLOOR, L.CEIL), paper)
    box("wall_b", (x0, x1, y0 - t, y0, L.FLOOR, L.CEIL), paper)
    box("floor", (x0, x1, y0, 0, L.FLOOR - t, L.FLOOR), (.42, .30, .17))
    box("ceil", (x0, x1, y0, 0, L.CEIL, L.CEIL + t), (.8, .8, .78))
    g = .002  # a gap, or the reveal and the wall shadow each other
    box("wall_w1", (x0 - t, -L.HW - g, 0, W, L.FLOOR, L.CEIL), paper)
    box("wall_w2", (L.HW + g, x1 + t, 0, W, L.FLOOR, L.CEIL), paper)
    box("wall_w3", (-L.HW - g, L.HW + g, 0, W, L.FLOOR, -L.HH - g), paper)
    box("wall_w4", (-L.HW - g, L.HW + g, 0, W, L.HH + g, L.CEIL), paper)
    d, (w, dp, h) = rel(plan.DESK[0]), plan.DESK_TOP
    box("desk", (d[0] - w / 2, d[0] + w / 2, d[1] - dp / 2, d[1] + dp / 2, d[2] + h - .03, d[2] + h), (.55, .40, .22))
    m, b = rel(plan.MONITOR[0]), plan.MONITOR[1]
    box("monitor", (m[0] + b[0], m[0] + b[1], m[1] + b[2], m[1] + b[3], m[2] + b[4], m[2] + b[5]), (.55, .53, .47))
    bd, b = rel(plan.BED[0]), plan.BED[2]
    box("bed", (bd[0] + b[0], bd[0] + b[1], bd[1] + b[2], bd[1] + b[3], bd[2], bd[2] + .5), (.25, .32, .5))

lp = rel(plan.LAMP[0])
ld = bpy.data.lights.new("lamp", "POINT")
ld.energy, ld.color, ld.shadow_soft_size = (26, (1, .78, .5), .04)
lo = bpy.data.objects.new("lamp", ld)
sc.collection.objects.link(lo)
lo.location = (lp[0] + .3, lp[1] - .25, lp[2] + .42)
if "day" in opts:
    fd = bpy.data.lights.new("fill", "AREA")
    fd.energy, fd.size = 30, 2.5
    fo = bpy.data.objects.new("fill", fd)
    sc.collection.objects.link(fo)
    fo.location = (0, -1.8, L.CEIL - .05)

pos, tgt, lens = {
    "seat": (L.SEAT, (-.1, .2, -.02), 17),
    "front": ((0, -1.0, .1), (0, .2, .0), 17),
    "down": ((.1, -.14, .28), (.8, 7, -4.5), 15),
    "left": ((.32, -.14, .1), (-10, 10, -1.5), 17),
    "right": ((-.32, -.14, .1), (9, 10, -1.5), 17),
    "room": ((.75, -2.7, .1), (-.05, 0, -.42), 20),
    "radiator": ((.75, -1.0, -.75), (.08, 0, -1.08), 26),
    "sill": ((.05, -.55, -.2), (0, .1, -.52), 24),
    "curtain": ((-.2, -.9, .3), (-.52, -.05, .2), 30),
    "radiator_ref": ((.3, -1.45, -.9), (-.02, 0, -.98), 24),
    "curtain_ref": ((.1, -2.4, .0), (-.03, 0, .0), 24),
    "street_ref": ((.3, -.13, .15), (-14, 12, -3), 17),
    "tree": ((-.2, -.35, .2), (2.2, 3, -.2), 17),
    "top": ((0, -6, 40), (0, 12, -4.5), 20),
    "far": ((0, .5, 2), (0, 20, -2), 14),
}[view]
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end, cd.lens = .02, 300, lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), .6))
sc.render.resolution_x, sc.render.resolution_y = int(1600 * s), int(1000 * s)
w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (0, 0, 0, 1)
sc.world = w
sc.render.engine = "CYCLES"
sc.render.threads_mode, sc.render.threads = "FIXED", 5
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
