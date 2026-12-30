"""Render nightstand.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [grey] [nonormal] [s=0.6] [pull=a,b,c] [cam=file.json:name]
Views: front side three_quarter top open handle corner low back, and p1..p9 after the reference photos.
pull= is how far each drawer is out in mm; cam= takes a solved camera (a 4x4 world matrix and f in pixels of 473)."""

import json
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
opt = lambda k, d=None: next((o[len(k) + 1:] for o in opts if o.startswith(k + "=")), d)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "nightstand.glb"))

T = L.TRAVEL
# position, target (m), lens (mm on a 36 mm wide sensor), pulls (mm), portrait
VIEWS = {
    "front": ((0, -2.2, 0.45), (0, 0, 0.3), 85, (0, 0, 0), 0),
    "side": ((2.2, 0, 0.45), (0, 0, 0.3), 85, (0, 0, 0), 0),
    "back": ((-1.2, 1.9, 0.9), (0, 0, 0.3), 75, (0, 0, 0), 0),
    "three_quarter": ((1.25, -1.6, 0.95), (0, 0, 0.3), 75, (0, 0, 0), 0),
    "top": ((0, -0.5, 2.2), (0, -0.02, 0.3), 50, (0, 0, 0), 0),
    "open": ((0.05, -1.74, 1.68), (0, -0.2, 0.37), 80, (155, 215, 265), 1),
    "handle": ((-0.2, -0.36, 0.56), (-0.01, -0.22, 0.52), 50, (0, 0, 0), 1),
    "corner": ((0.52, -0.52, 0.2), (0.29, -0.2, 0.16), 50, (0, 0, 0), 1),
    "low": ((0.9, -1.3, 0.12), (0, 0, 0.3), 50, (0, 0, 0), 0),
    "p1": ((1.05, -1.31, 0.76), (0, 0, 0.3), 39, (0, 0, 0), 1),
    "p2": ((-0.69, -0.56, 1.34), (0, 0, 0.4), 62, (0, 0, 0), 1),
    "p3": ((1.4, -0.8, 1.7), (0, 0, 0.35), 90, (0, 0, 0), 1),
    "p4": ((1.04, -1.06, 0.375), (0, 0, 0.3), 40, (0, 0, 0), 1),
    "p5": ((-0.02, -1.74, 1.68), (0, -0.2, 0.4), 86, (155, 215, 265), 1),
    "p6": ((0.22, -0.50, 0.90), (-0.12, -0.34, 0.55), 39, (250, 0, 0), 1),
    "p7": ((0.25, -0.40, 0.58), (-0.04, -0.12, 0.47), 39, (0, 0, 0), 1),
    "p8": ((-0.38, -0.38, 1.10), (0.05, -0.27, 0.57), 39, (130, 0, 0), 1),
    "p9": ((0.42, -0.56, 0.30), (0.30, -0.16, 0.20), 57, (0, 0, 0), 1),
}
pos, tgt, lens, pull, portrait = VIEWS[view]
if opt("pull"):
    pull = [float(v) for v in opt("pull").split(",")]
for i, d in enumerate(pull):
    assert 0 <= d <= T
    bpy.data.objects["Drawer_%d" % (i + 1)].location.y -= d / 1000

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
cd.sensor_fit, cd.sensor_width, cd.lens = "HORIZONTAL", 36, lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(opt("s", 0.6))
sc.render.resolution_x, sc.render.resolution_y = (int(946 * s), int(1186 * s)) if portrait else (int(1600 * s), int(1200 * s))
CAMS = json.load(open(os.path.join(HERE, "photo_cams.json")))  # solved from the photos' corners
if opt("cam") or view in CAMS:
    f, name = (opt("cam") or "photo_cams.json:" + view).split(":")
    c = json.load(open(os.path.join(HERE, f)))[name]
    cam.matrix_world = Matrix(c["matrix"])
    cd.lens = c["f"] / 473 * 36
    cd.shift_x, cd.shift_y = c.get("shift", (0, 0))
    sc.render.resolution_x, sc.render.resolution_y = int(946 * s), int(1186 * s)

if "grey" in opts or "nonormal" in opts:
    for m in bpy.data.materials:
        nt = m.node_tree
        b = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
        names = ("Base Color", "Roughness", "Metallic", "Normal") if "grey" in opts else ("Normal",)
        for n in names:
            for l in list(b.inputs[n].links):
                nt.links.remove(l)
        if "grey" in opts:
            b.inputs["Base Color"].default_value = (.6, .6, .6, 1)
            b.inputs["Roughness"].default_value = .5

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, .98, .95, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.3
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


area((1.2, -1.8, 2.2), (0, 0, 0.4), 1.5, 45)
area((-1.8, -1.0, 1.6), (0, 0, 0.3), 1.5, 18)
for at, turn, c in (((0, 0, -0.0005), (0, 0, 0), (.80, .77, .68)), ((0, 0.28, 0), (1.5708, 0, 0), (.86, .84, .80))):
    bpy.ops.mesh.primitive_plane_add(size=12, location=at, rotation=turn)
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*c, 1)
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .9
    bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = int(opt("n", 48))
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
