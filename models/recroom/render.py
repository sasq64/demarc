"""Render the rec room: recroom.blend with its lights, in Cycles.
  blender -b -t 8 -P render.py -- <out dir> <view>[,<view>] [realtime] [room=1] [floor=1] ... [s=48] [ev=0] [w=960]
With `realtime` it is recroom.glb as an engine draws it: base colour times the lightmaps, each times its light's colour."""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import plan as P

a = sys.argv[sys.argv.index("--") + 1:]
out, views, opts = a[0], a[1].split(","), a[2:]
opt = lambda k, d: next((float(o[len(k) + 1:]) for o in opts if o.startswith(k + "=")), d)

VIEWS = {  # from, to, lens
    "seat": (P.SEAT, (P.SEAT[0], P.ROOM[3], 1.0), 14),
    "seat_back": (P.SEAT, (1.0, -2.6, 1.0), 14),
    "sofa": (P.SOFA_SEAT, (P.ROOM[0], P.SOFA_SEAT[1], 0.9), 16),
    "corner": ((3.6, 2.4, 1.65), (-2.0, -1.6, 0.7), 16),
    "stair": ((0.3, 0.9, 1.65), (2.6, -2.6, 0.9), 16),
    "foot": ((P.STAIR_X0 - 0.4, -2.1, 1.65), (-3.0, 0.8, 0.8), 16),
    "lounge": ((-0.3, 1.9, 1.65), (-3.0, -1.6, 0.6), 16),
    "table": ((0.6, 2.3, 1.65), (2.4, 0.2, 0.7), 18),
    "north": ((0.4, -1.2, 1.65), (-0.45, 2.6, 1.2), 16),
}

LIGHT_MAX = 4.0
UNLIT = {"Screen", "bulb"}
GLOW = 2.5  # how bright a lit shade is in Cycles

if "realtime" in opts:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "recroom.glb"))
    sc = bpy.context.scene
    maps = [(bpy.data.images.load(os.path.join(HERE, "textures", f"recroom_light_{n}.png")), [opt(n, 1.0) * c for c in color])
            for n, color in P.LIGHT_COLORS.items()]
    for mat in bpy.data.materials:
        if mat.name.split(".")[0] in UNLIT or not mat.node_tree:
            continue
        nt = mat.node_tree
        bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
        base = bsdf.inputs["Base Color"]
        uv = nt.nodes.new("ShaderNodeUVMap")
        uv.uv_map = "Lightmap"
        total = None
        for img, gain in maps:
            t = nt.nodes.new("ShaderNodeTexImage")
            t.image = img
            nt.links.new(uv.outputs[0], t.inputs[0])
            m = nt.nodes.new("ShaderNodeVectorMath")
            m.operation = "MULTIPLY"
            m.inputs[1].default_value = [g * LIGHT_MAX for g in gain]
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
        if base.is_linked:
            nt.links.new(base.links[0].from_socket, mul.inputs[0])
        else:
            mul.inputs[0].default_value = base.default_value[:3]
        nt.links.new(total, mul.inputs[1])
        em = nt.nodes.new("ShaderNodeEmission")
        nt.links.new(mul.outputs[0], em.inputs[0])
        nt.links.new(em.outputs[0], next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL").inputs[0])
    for o in bpy.data.objects:
        if o.type == "MESH" and len(o.data.uv_layers) > 1:
            o.data.uv_layers[1].name = "Lightmap"
    w = bpy.data.worlds.new("dark")
    sc.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0, 0, 0, 1)
else:
    bpy.ops.wm.open_mainfile(filepath=os.path.join(HERE, "recroom.blend"))
    sc = bpy.context.scene
    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        if o.name.split(".")[0].endswith("_Glow"):
            m = o.data.materials[0].copy()
            o.data.materials[0] = m
            bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
            m.node_tree.links.new(bsdf.inputs["Base Color"].links[0].from_socket, bsdf.inputs["Emission Color"])
            bsdf.inputs["Emission Strength"].default_value = GLOW
        elif o.name.split(".")[0] == "Screen":
            m = bpy.data.materials.new("screen_on")
            m.use_nodes = True
            bsdf = m.node_tree.nodes["Principled BSDF"]
            bsdf.inputs["Base Color"].default_value = (0, 0, 0, 1)
            bsdf.inputs["Emission Color"].default_value = (0.11, 0.09, 0.55, 1)
            bsdf.inputs["Emission Strength"].default_value = 1.5
            o.data.materials.clear()
            o.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = int(opt("s", 48))
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard" if "realtime" in opts else "AgX"
sc.view_settings.exposure = opt("ev", 0.0)
sc.render.resolution_x = int(opt("w", 960))
sc.render.resolution_y = int(opt("w", 960) * 0.625)
for v in views:
    at, to, lens = VIEWS[v]
    cam = bpy.data.cameras.new(v)
    cam.lens, cam.clip_start = lens, 0.05
    ob = bpy.data.objects.new(v, cam)
    sc.collection.objects.link(ob)
    ob.location = at
    ob.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    sc.camera = ob
    sc.render.filepath = os.path.join(out, v + ".png")
    bpy.ops.render.render(write_still=True)
