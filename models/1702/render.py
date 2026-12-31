"""Render 1702.glb re-imported, so what is judged is what ships.
  blender -b -P render.py -- <out.png> <view> [file.blend] [clay] [on] [s=0.6]
A view is one below or a photo in photo_cameras.json; "on" shows a picture."""

import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
src = next((o for o in opts if o.endswith(".blend")), None)
bpy.ops.wm.read_factory_settings(use_empty=True)
if src:
    bpy.ops.wm.open_mainfile(filepath=src)
else:
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "1702.glb"))
sc = bpy.context.scene
mon = bpy.data.objects["Monitor"]
ORG = Vector((0, L.SCREEN_Y, L.SCREEN_Z)) if not src else Vector()
cams = json.load(open(os.path.join(HERE, "photo_cameras.json")))


def to_photo(p):
    """The real one's front may lean; ours is upright, as the app's picture."""
    return Vector((p.x, p.y + math.tan(math.radians(LEAN)) * p.z, p.z))


LEAN = 0.0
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
        v.co = (to_photo(p) if view in cams else p) / 1000
if view in cams:
    c = cams[view]
    W, H = c["size"]
    big = max(W, H)
    cd.sensor_width, cd.lens = 36, c["f"] / big * 36
    cd.shift_x, cd.shift_y = -c["pp"][0] * W / 2 / big, c["pp"][1] * H / 2 / big
    cam.matrix_world = Matrix.Translation([v / 1000 for v in c["pos"]]) @ Matrix(c["rot"]).to_4x4()
else:
    pos, tgt, lens = {
        "front": ((0, -1.4, .24), (0, 0, .18), 80),
        "user": ((-.42, -.9, .46), (0, .1, .17), 55),
        "right": ((.8, -.8, .42), (0, .15, .17), 60),
        "side": ((-1.7, .19, .25), (0, .19, .17), 90),
        "rear": ((.5, 1.25, .5), (0, .25, .17), 60),
        "back": ((0, 1.7, .2), (0, .3, .18), 80),
        "controls": ((.06, -.4, .1), (.06, 0, .04), 50),
        "ports": ((.22, .8, .27), (.11, .335, .215), 60),
        "label": ((0, .75, .21), (0, .4, .207), 60),
        "top": ((0, -.3, 1.2), (0, .15, .2), 60),
        "under": ((.2, -.5, -.6), (0, .15, 0), 50),
        "eye": ((0, -.6, .37), (0, .02, .19), 30),
        "above": ((-.12, -.62, .42), (0, 0, .12), 40),
        "plate": ((-.3, -.32, .13), (.02, 0, .05), 60),
        "platefront": ((0, -.55, .075), (0, 0, .052), 110),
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
    for m in bpy.data.materials:
        m.diffuse_color = (.62, .6, .56, 1)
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
area((-1.0 * sg, .17 - 1.1 * sg, 1.5), (0, .15, .1), .8, 30)
area((1.3 * sg, .17 - .2 * sg, 1.1), (0, .15, .1), .9, 14)
if view == "under":
    area((.5, -.6, -1.2), (0, .1, 0), .8, 25)
elif view not in ("F", "B"):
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
        b.inputs["Emission Color"].default_value = (.07, .05, .5, 1)
sc.render.engine = "CYCLES"
sc.cycles.samples = 32
sc.cycles.use_denoising = True
bpy.ops.render.render(write_still=True)
