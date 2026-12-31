"""Render sc1224.glb re-imported, so what is judged is what ships.
  blender -b -P render.py -- <out.png> <view> [file.blend] [clay] [on] [s=0.6]
A view is one below or a photo in photo_cameras.json; "on" shows a picture."""

import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
src = next((o for o in opts if o.endswith(".blend")), None)
bpy.ops.wm.read_factory_settings(use_empty=True)
if src:
    bpy.ops.wm.open_mainfile(filepath=src)
else:
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "sc1224.glb"))
sc = bpy.context.scene
mon = bpy.data.objects["Monitor"]
ORG = Vector((0, L.SCREEN_Y, L.SCREEN_Z)) if not src else Vector()
cams = json.load(open(os.path.join(HERE, "photo_cameras.json")))


def to_photo(p):
    """The real hood leans back; ours has the app's picture, which is upright."""
    if p.y > L.HOOD_Y + .1:
        return p
    a = math.radians(L.LEAN)
    y, z = p.y - L.HOOD_Y, p.z - L.HOOD[1]
    return Vector((p.x, L.HOOD_Y + y * math.cos(a) + z * math.sin(a), L.HOOD[1] - y * math.sin(a) + z * math.cos(a)))


cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
W, H = 1600, 1200
for o in [o for o in sc.objects if o.type == "MESH"]:
    m = o.matrix_world.copy()
    o.parent = None
    o.matrix_world = Matrix()
    for v in o.data.vertices:
        p = (m @ v.co) * 1000 + ORG
        v.co = (to_photo(p) if view in cams or "lean" in opts else p) / 1000
if view in cams:
    c = cams[view]
    W, H = c["size"]
    big = max(W, H)
    cd.sensor_width, cd.lens = 36, c["f"] / big * 36
    cd.shift_x, cd.shift_y = -c["pp"][0] * W / 2 / big, c["pp"][1] * H / 2 / big
    cam.matrix_world = Matrix.Translation([v / 1000 for v in c["pos"]]) @ Matrix(c["rot"]).to_4x4()
else:
    pos, tgt, lens = {
        "front": ((0, -1.3, .2), (0, 0, .145), 80),
        "user": ((-.42, -.85, .42), (0, .1, .13), 55),
        "right": ((.75, -.75, .4), (0, .13, .13), 60),
        "side": ((1.6, .18, .16), (0, .18, .145), 90),
        "left": ((-1.6, .18, .16), (0, .18, .145), 90),
        "rear": ((.45, 1.2, .5), (0, .25, .13), 60),
        "back": ((0, 1.8, .16), (0, .3, .14), 90),
        "badge": ((-.069, -.4, .041), (-.069, 0, .0407), 110),
        "plate": ((0, .95, .129), (0, .3555, .1288), 95),
        "bezel": ((-.02, -.24, .3), (-.11, .01, .22), 40),
        "knobs": ((.5, -.05, .16), (.16, .13, .085), 60),
        "ports": ((.05, .85, .12), (0, .33, .045), 75),
        "under": ((.2, -.5, -.6), (0, .15, 0), 50),
        "top": ((0, .18, 1.6), (0, .181, 0), 80),
        "eye": ((0, -.55, .33), (0, .02, .15), 30),
    }[view]
    cd.lens = lens
    cam.location = pos
    cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 0.6 if W < 2000 else .3))
sc.render.resolution_x, sc.render.resolution_y = int(W * s), int(H * s)
sc.render.resolution_percentage = 100
sc.render.filepath = os.path.abspath(out)
sc.view_settings.view_transform = "Standard"

if "clay" in opts:
    sc.render.engine = "BLENDER_WORKBENCH"
    sh = sc.display.shading
    sh.light, sh.color_type, sh.show_cavity, sh.show_shadows = "STUDIO", "MATERIAL", True, True
    for m, c in dict(case=(.62, .63, .6), frame=(.5, .5, .48), rim=(.02,) * 3, base=(.55, .56, .53), badge=(.7, .7, .65), label=(.5, .56, .46), panel=(.5, .5, .48),
                     black=(.03,) * 3, dark=(.03,) * 3, metal=(.6, .5, .2), knob=(.8, .76, .6), led=(0, .4, 0), foot=(.1,) * 3).items():
        if m in bpy.data.materials:
            bpy.data.materials[m].diffuse_color = (*c, 1)
    bpy.ops.render.render(write_still=True)
    sys.exit()

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = .4
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


sg = -1 if cam.location.y > .3 or (view in cams and cams[view]["pos"][1] > 300) else 1
area((-1.0 * sg, .17 - 1.1 * sg, 1.5), (0, .15, .1), .8, 26)
area((1.3 * sg, .17 - .2 * sg, 1.1), (0, .15, .1), .9, 14)
if view == "under":
    area((.5, -.6, -1.2), (0, .1, 0), .8, 25)
else:
    bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0, 0))
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.75, .75, .75, 1)
    bpy.context.object.data.materials.append(m)

# The dirt minimarc draws on the glass
glass = bpy.data.materials["Glass"]
nt = glass.node_tree
b = nt.nodes["Principled BSDF"]
im = nt.nodes.new("ShaderNodeTexImage")
im.image = bpy.data.images.load(os.path.join(HERE, "../../crates/demarc-vr/models/glass.png"))
im.image.colorspace_settings.name = "Non-Color"
add = nt.nodes.new("ShaderNodeMath")
add.inputs[1].default_value = .03
nt.links.new(im.outputs[0], add.inputs[0])
nt.links.new(add.outputs[0], b.inputs["Alpha"])
if "on" in opts:
    b = bpy.data.materials["Screen"].node_tree.nodes["Principled BSDF"]
    nt = bpy.data.materials["Screen"].node_tree
    b.inputs["Base Color"].default_value = (0, 0, 0, 1)
    b.inputs["Emission Strength"].default_value = 1.1
    pic = next((o for o in opts if o.endswith(".png")), None)
    if pic:
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(os.path.abspath(pic))
        nt.links.new(t.outputs[0], b.inputs["Emission Color"])
    else:
        b.inputs["Emission Color"].default_value = (.5, .5, .5, 1)
sc.render.engine = "CYCLES"
sc.cycles.samples = 32
sc.cycles.use_denoising = True
bpy.ops.render.render(write_still=True)
