"""Render the party hall.
  blender -b -t 8 -P render.py -- <out.png> <view> [realtime] [wash=1] [screens=1] [big=1] [ev=0] [s=1] [samples=96] [haze=0]
Without `realtime` it is party.blend with its lights, in Cycles. With it, it is party.glb drawn as an engine
would: base colour times the lightmaps, no lights; the big screen's own lightmap takes the picture's mean colour."""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan as P

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
opt = lambda k, d: next((float(o[len(k) + 1:]) for o in opts if o.startswith(k + "=")), d)
LIGHT_MAX = 4.0
BIG = Vector(P.SCREEN[0])

VIEWS = {  # from, to, lens
    "seat": (P.SEAT, BIG - Vector((0, 0, 2.5)), 15),
    "screen": (P.SEAT, BIG, 28),
    "left": (P.SEAT, (-18, 9, 1), 15),
    "right": (P.SEAT, (18, 6, 1), 15),
    "behind": (P.SEAT, (3, -20, 1), 15),
    "down": (P.SEAT, (0.2, 6, 0.5), 15),
    "floor": (P.FLOOR_VIEW, BIG - Vector((0, 0, 1.5)), 18),
    "table": ((-7.2, 5.2, 1.45), (1.5, 19, 5.0), 20),
    "balcony": ((-13, -21, 9.5), (2, 14, 2.0), 18),
    "arena": ((17, -20, 8.5), (-8, 6, 0.5), 18),
    "tower": ((7.5, -7.5, 4.2), (-0.5, 0.5, 2.2), 22),
    "stage": ((-6, 6, 3.5), (2, 19.6, 6.0), 18),
    "rev18": ((18, -21, 7.5), (-7, 8, 1.0), 16),
    "assembly": ((10, -15, 5.5), (-5, -2, 0.5), 24),
    "top": ((0, 0, 70), (0, 0.01, 0), 35),
}

if "realtime" in opts:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "party.glb"))
    sc = bpy.context.scene
    import numpy as np
    pic = bpy.data.images.load(os.path.join(HERE, "textures", "big_picture.png"))
    px = np.empty(pic.size[0] * pic.size[1] * 4, np.float32)
    pic.pixels.foreach_get(px)  # linear already
    mean = px.reshape(-1, 4)[:, :3].mean(0)
    maps = [(bpy.data.images.load(os.path.join(HERE, "textures", f"party_light_{n}.png")), opt(n, 1.0)) for n in ("wash", "screens", "big")]
    for o in bpy.data.objects:
        if o.type == "MESH" and len(o.data.uv_layers) > 1:
            o.data.uv_layers[1].name = "Lightmap"
    for mat in list(bpy.data.materials):
        nt = mat.node_tree
        bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
        base = bsdf.inputs["Base Color"].links[0].from_socket
        em = nt.nodes.new("ShaderNodeEmission")
        if mat.name.split(".")[0] == "glow":
            nt.links.new(base, em.inputs[0])
        else:
            uv = nt.nodes.new("ShaderNodeUVMap")
            uv.uv_map = "Lightmap"
            total = None
            for img, gain in maps:
                t = nt.nodes.new("ShaderNodeTexImage")
                t.image = img
                nt.links.new(uv.outputs[0], t.inputs[0])
                m = nt.nodes.new("ShaderNodeVectorMath")
                m.operation = "MULTIPLY"
                tint = mean if img.name.startswith("party_light_big") else (1, 1, 1)
                m.inputs[1].default_value = [gain * LIGHT_MAX * c for c in tint]
                nt.links.new(t.outputs[0], m.inputs[0])
                if total:
                    s = nt.nodes.new("ShaderNodeVectorMath")
                    nt.links.new(total, s.inputs[0])
                    nt.links.new(m.outputs[0], s.inputs[1])
                    total = s.outputs[0]
                else:
                    total = m.outputs[0]
            mul = nt.nodes.new("ShaderNodeVectorMath")
            mul.operation = "MULTIPLY"
            nt.links.new(base, mul.inputs[0])
            nt.links.new(total, mul.inputs[1])
            nt.links.new(mul.outputs[0], em.inputs[0])
        nt.links.new(em.outputs[0], next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL").inputs[0])
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(os.path.dirname(HERE), "bigscreen", "bigscreen.glb"))
    for o in set(bpy.data.objects) - before:
        o.matrix_world = Matrix.Translation(BIG) @ o.matrix_world
        mat = bpy.data.materials.new("flat")
        mat.use_nodes = True
        nt = mat.node_tree
        em = nt.nodes.new("ShaderNodeEmission")
        if o.name.startswith("Screen"):
            t = nt.nodes.new("ShaderNodeTexImage")
            t.image = bpy.data.images.load(os.path.join(HERE, "textures", "big_picture.png"))
            nt.links.new(t.outputs[0], em.inputs[0])
            em.inputs[1].default_value = opt("big", 1.0)
        else:
            em.inputs[0].default_value = (0.004, 0.004, 0.005, 1)
        nt.links.new(em.outputs[0], next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL").inputs[0])
        o.data.materials.clear()
        o.data.materials.append(mat)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 16
    sc.cycles.max_bounces = 0
    sc.cycles.transparent_max_bounces = 8
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[1].default_value = 0
    sc.world = w
else:
    bpy.ops.wm.open_mainfile(filepath=os.path.join(HERE, "party.blend"))
    sc = bpy.context.scene
    sc.cycles.samples = int(opt("samples", 96))
    for o in bpy.data.objects:
        if o.type == "LIGHT":
            o.data.energy *= opt("wash", 1.0)
    glow = bpy.data.materials["glow"].node_tree.nodes["Principled BSDF"].inputs["Emission Strength"]
    glow.default_value *= opt("screens", 1.0)
    if "screen_on" in bpy.data.materials:
        bpy.data.materials["screen_on"].node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value *= opt("big", 1.0)
    haze = opt("haze", 0.0)
    if haze:  # the smoke of a party, which no lightmap has
        nt = sc.world.node_tree
        v = nt.nodes.new("ShaderNodeVolumeScatter")
        v.inputs["Density"].default_value = haze
        v.inputs["Anisotropy"].default_value = 0.5
        nt.links.new(v.outputs[0], nt.nodes["World Output"].inputs["Volume"])

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
pos, tgt, cd.lens = VIEWS[view]
cd.clip_start, cd.clip_end = 0.02, 300
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = opt("s", 1.0)
sc.render.resolution_x, sc.render.resolution_y = int(1280 * s), int(800 * s)
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "AgX"
sc.view_settings.exposure = opt("ev", 0.0)
sc.render.image_settings.file_format = "PNG"
sc.render.image_settings.color_mode, sc.render.image_settings.color_depth = "RGB", "8"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
