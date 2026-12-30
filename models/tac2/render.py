"""Render tac2.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [clay] [fire] [way=UpLeft] [s=0.6] [mask]
A view is one below or a photo in photo_cameras.json, in mm in layout.py's
axes. `mask` renders white on black, to lay over a photo."""

import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "tac2.glb"))
sc = bpy.context.scene
way = next((o[4:] for o in opts if o.startswith("way=")), None)
REST = {"Stick": (0, 0, L.PIVOT), "Button_Left": (-L.BUTTON[0], L.BUTTON[1], L.H), "Button_Right": (L.BUTTON[0], L.BUTTON[1], L.H)}
for o in sc.objects:
    o.animation_data_clear()
    if o.name in REST:
        o.location = Vector(REST[o.name]) / 1000
        o.rotation_mode = "QUATERNION"
        o.rotation_quaternion = Quaternion()
    if o.name == "Stick" and way:
        o.rotation_quaternion = Quaternion(L.tilt_axis(*L.WAYS[way]), L.TILT)
    elif o.name.startswith("Button") and "fire" in opts:
        o.location.z -= L.PRESS / 1000
path = os.path.join(HERE, "photo_cameras.json")
cams = json.load(open(path)) if os.path.exists(path) else {}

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
    w = Matrix.Scale(.001, 4) @ Matrix.Translation(c["pos"]) @ Matrix(c["rot"]).to_4x4()
    loc, rot, _ = w.decompose()
    cam.matrix_world = Matrix.LocRotScale(loc, rot, None)
    pos = cam.location
else:
    pos, tgt, lens = {
        "user": ((-.05, -.3, .27), (0, 0, .04), 75),
        "hero": ((-.2, -.27, .21), (0, 0, .045), 80),
        "front": ((0, -.5, .06), (0, 0, .055), 110),
        "side": ((-.5, 0, .06), (0, 0, .055), 110),
        "rear": ((.14, .3, .2), (0, 0, .045), 80),
        "top": ((0, -.001, .5), (0, 0, 0), 110),
        "plate": ((0, -.09, .2), (0, -.008, .035), 70),
        "logo": ((-.06, -.14, .1), (-.02, -.035, .03), 80),
        "under": ((0, 0, -.5), (0, 0, 0), 110),
        "low": ((.2, -.3, -.12), (0, 0, .04), 80),
    }[view]
    cd.lens = lens
    cam.location = pos
    cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
    if view == "under":
        cam.rotation_euler = (math.pi, 0, math.pi)
s = float(next((o[2:] for o in opts if o.startswith("s=")), .6))
sc.render.resolution_x, sc.render.resolution_y = round(W * s), round(H * s)
sc.render.resolution_percentage = 100
sc.render.filepath = os.path.abspath(out)
sc.view_settings.view_transform = "Standard"
below = Vector(pos).z < 0

if "mask" in opts or "clay" in opts:
    sc.render.engine = "BLENDER_WORKBENCH"
    sh = sc.display.shading
    if "mask" in opts:
        sh.light, sh.color_type, sh.single_color = "FLAT", "SINGLE", (1, 1, 1)
        w = bpy.data.worlds.new("w")
        w.color = (0, 0, 0)
        sc.world = w
    else:
        sh.light, sh.color_type, sh.show_cavity, sh.show_shadows = "STUDIO", "SINGLE", True, True
        sh.single_color = (.7, .7, .68)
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
area((-.35, -.25, .5 * k), .25, 2.6)
area((.45, .3, .4 * k), .3, 1.2)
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
