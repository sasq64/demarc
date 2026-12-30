"""Render a1352.glb re-imported, so what is judged is what ships.
  blender -b -P render.py -- <out.png> <view> [file.blend] [clay] [press] [s=0.6]
A view is one below or a photo in photo_cameras.json, which are in the case's
own axes, in mm (see layout.py)."""

import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
src = next((o for o in opts if o.endswith(".blend")), None)
bpy.ops.wm.read_factory_settings(use_empty=True)
if src:
    bpy.ops.wm.open_mainfile(filepath=os.path.abspath(src))
else:
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "a1352.glb"))
sc = bpy.context.scene
for o in sc.objects:
    o.animation_data_clear()
    if o.name.startswith("Button"):
        o.rotation_mode = "XYZ"
        o.rotation_euler = (-L.PRESS if "press" in opts else 0, 0, 0)
cams = json.load(open(os.path.join(HERE, "photo_cameras.json")))

# From the case's axes to the table's, as build_a1352.py's rest()
m = Matrix.Rotation(-L.REST, 4, "X")
z = (m @ (Vector((0, 0, L.floor(0))) + L.STAND * Vector((0, -math.sin(L.REST), -math.cos(L.REST))))).z
REST = Matrix.Scale(.001, 4) @ Matrix.Translation((0, 0, -z)) @ m

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.005, 50
W, H = 1600, 1200
if view in cams:
    c = cams[view]
    W, H = c["size"]
    big = max(W, H)
    cd.sensor_width, cd.lens = 36, c["f"] / big * 36
    cd.shift_x, cd.shift_y = -c["pp"][0] / big, c["pp"][1] / big
    w = REST @ Matrix.Translation(c["pos"]) @ Matrix(c["rot"]).to_4x4()
    loc, rot, _ = w.decompose()
    cam.matrix_world = Matrix.LocRotScale(loc, rot, None)
    pos = cam.location
else:
    pos, tgt, lens = {
        "user": ((-.09, -.2, .19), (0, 0, .01), 70),
        "left": ((-.26, -.03, .11), (0, 0, .012), 80),
        "side": ((-.5, 0, .02), (0, 0, .014), 130),
        "front": ((.1, .23, .11), (0, 0, .01), 80),
        "nose": ((0, .3, .05), (0, .05, .01), 120),
        "rear": ((.09, -.24, .07), (0, 0, .012), 80),
        "top": ((0, -.001, .4), (0, 0, 0), 110),
        "buttons": ((-.06, -.06, .09), (0, .033, .018), 60),
        "under": ((0, 0, -.42), (0, 0, 0), 90),
        "label": ((0, .015, -.16), (0, .015, 0), 80),
        "ball": ((-.05, -.08, -.09), (0, -.016, 0), 60),
    }[view]
    cd.lens = lens
    cam.location = pos
    cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
    if view in ("under", "label"):
        cam.rotation_euler = (math.pi, 0, math.pi)
s = float(next((o[2:] for o in opts if o.startswith("s=")), .6))
sc.render.resolution_x, sc.render.resolution_y = round(W * s), round(H * s)
sc.render.resolution_percentage = 100
sc.render.filepath = os.path.abspath(out)
sc.view_settings.view_transform = "Standard"
below = Vector(pos).z < 0

if "clay" in opts:
    sc.render.engine = "BLENDER_WORKBENCH"
    sh = sc.display.shading
    sh.light, sh.color_type, sh.show_cavity, sh.show_shadows = "STUDIO", "MATERIAL", True, True
    for n, c in dict(case=(.62, .6, .52), under=(.62, .6, .52), groove=(.1,) * 3, button=(.36, .33, .28), dark=(.02,) * 3, port=(.25, .23, .2), pad=(.9, .9, .85), ball=(.1,) * 3, screw=(.4,) * 3).items():
        if n in bpy.data.materials:
            bpy.data.materials[n].diffuse_color = (*c, 1)
    bpy.ops.render.render(write_still=True)
    sys.exit()

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = .45
sc.world = w


def area(p, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (-Vector(p)).to_track_quat("-Z", "Y").to_euler()


k = -1 if below else 1
area((-.35, .25, .5 * k), .25, 2.4)
area((.45, -.3, .4 * k), .3, 1.1)
if not below:
    bpy.ops.mesh.primitive_plane_add(size=4, location=(0, 0, 0))
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.75, .75, .75, 1)
    bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 48
sc.cycles.use_denoising = True
bpy.ops.render.render(write_still=True)
