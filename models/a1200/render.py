"""Render a1200.glb re-imported, so what is judged is what ships.
  blender -b -P render.py -- <out.png> <view> [press] [leds] [off] [dark] [eevee] [file.blend] [s=scale] [crop=x0,y0,x1,y1]"""

import json
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
opt = lambda k, d: next((o[len(k) + 1:] for o in opts if o.startswith(k + "=")), d)
bpy.ops.wm.read_factory_settings(use_empty=True)
src = next((o for o in opts if o.endswith(".blend")), None)
if src:
    bpy.ops.wm.open_mainfile(filepath=src)
    m = bpy.data.materials.new("clay")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.5, .5, .5, 1)
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(m)
            o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
else:
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "a1200.glb"))
if "press" in opts:
    for i, o in enumerate(x for x in bpy.data.objects if x.name.startswith("Key_")):
        if i % 3 == 0:
            o.location.z -= 0.004
for m in bpy.data.materials:
    if m.name.startswith("LED_") and ("leds" in opts or "off" in opts):
        b = m.node_tree.nodes["Principled BSDF"]
        b.inputs["Emission Color"].default_value = (*m["emissive_on"], 1)
        b.inputs["Emission Strength"].default_value = 3.0 if "leds" in opts else 0

sc = bpy.context.scene
cams = json.load(open(os.path.join(HERE, "photo_cameras.json")))
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
W, H = 1600, 900
if view in cams:
    c = cams[view]
    W, H = c["size"]
    cd.sensor_width, cd.lens = 36, c["f"] / max(W, H) * 36
    cam.matrix_world = Matrix.Translation([v / 1000 for v in c["pos"]]) @ Matrix(c["rot"]).to_4x4()
else:
    pos, tgt, lens = {
        "user": ((0.0, -0.34, 0.45), (0, 0.10, 0.04), 32),
        "hero": ((-0.33, -0.42, 0.36), (-0.01, 0.105, 0.03), 40),
        "close": ((-0.13, -0.09, 0.27), (-0.12, 0.09, 0.05), 45),
        "logo": ((0.12, 0.0, 0.25), (0.13, 0.165, 0.06), 45),
        "right": ((0.62, 0.02, 0.17), (0.22, 0.17, 0.03), 60),
        "left": ((-0.60, -0.02, 0.17), (-0.20, 0.13, 0.03), 55),
        "rear": ((0.10, 0.72, 0.16), (0.0, 0.2, 0.025), 45),
        "ports": ((-0.07, 0.50, 0.07), (-0.10, 0.22, 0.022), 45),
        "under": ((0.05, -0.05, -0.75), (0, 0.12, 0), 45),
        "pad": ((0.17, -0.07, 0.16), (0.16, 0.075, 0.05), 45),
        "side": ((-3.0, 0.12, 0.04), (0, 0.12, 0.04), 330),
    }[view]
    cd.lens = lens
    cam.location = pos
    cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(opt("s", 0.6))
sc.render.resolution_x, sc.render.resolution_y = int(W * s), int(H * s)
crop = opt("crop", None)
if crop:
    x0, y0, x1, y1 = map(float, crop.split(","))
    r = sc.render
    r.use_border = r.use_crop_to_border = True
    r.border_min_x, r.border_max_x, r.border_min_y, r.border_max_y = x0 / W, x1 / W, 1 - y1 / H, 1 - y0 / H

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, .97, .93, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.03 if "dark" in opts else 0.42
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


k = .06 if "dark" in opts else 1
if view in ("U", "under"):
    area((0.4, -0.4, -1), (0, 0.1, 0), 0.6, 12)
else:
    sg = -1 if view in ("B", "rear", "ports") else 1
    area((-0.35 * sg, 0.55 if sg > 0 else 0.9, 1.1), (0, 0.1, 0), 0.35, 11 * k)
    area((0.9, -0.4, 0.9), (0, 0.1, 0), 0.7, 5 * k)
    bpy.ops.mesh.primitive_plane_add(size=6, location=(0, 0, -.0002))
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.32, .19, .09, 1)
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .6
    bpy.context.object.data.materials.append(m)
if "eevee" in opts:
    sc.render.engine = "BLENDER_EEVEE"
else:
    sc.render.engine = "CYCLES"
    sc.cycles.samples = int(opt("n", 40))
    sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
