"""Render the room.
  blender -b -t 5 -P render.py -- <out.png> <view> [realtime] [lamp=1] [street=1] [read=1] [night=1] [s=1] [ev=0] [open=1]
Without `realtime` it is room.blend with its lights, in Cycles. With it, it is
room.glb drawn as an engine would: base colour times the lightmaps, each times its light's colour, no lights.
`open` is how far out the drawers are, as a share of their way."""

import math
import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan as P

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
opt = lambda k, d: next((float(o[len(k) + 1:]) for o in opts if o.startswith(k + "=")), d)
LIGHT_MAX = 4.0
UNLIT = {"glass", "street", "bulb"}

VIEWS = {  # from, to, lens
    "seat": (P.SEAT, (0.55, 1.8, 1.0), 14),
    "read": (P.READ_SEAT, (0.5, 0.6, 0.9), 14),
    "screen": (P.SEAT, (0.75, 1.8, 0.95), 24),
    "left": (P.SEAT, (-1.2, 1.8, 1.1), 16),
    "door": ((0.8, -1.6, 1.6), (-0.3, 1.8, 0.9), 14),
    "bed": ((-0.9, -1.2, 1.3), (1.0, 1.6, 0.8), 14),
    "window": ((0.6, -0.4, 1.5), (-1.3, 1.5, 1.0), 16),
    "corner": ((1.3, -1.6, 1.7), (-1.0, 0.6, 0.7), 14),
    "desk": ((-0.6, 0.2, 1.5), (0.8, 1.6, 0.85), 20),
    "nightstand": ((0.5, -0.5, 1.4), (-0.3, -1.6, 0.45), 20),
    "drawers": ((0.95, 0.45, 1.25), (1.25, 1.0, 0.45), 20),
}

if "realtime" in opts:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "room.glb"))
    sc = bpy.context.scene
    maps = [(bpy.data.images.load(os.path.join(HERE, "textures", f"room_light_{n}.png")), [opt(n, 1.0) * c for c in color])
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
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 16
    sc.cycles.max_bounces = 0
    sc.cycles.transparent_max_bounces = 8
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[1].default_value = 0
    sc.world = w
else:
    bpy.ops.wm.open_mainfile(filepath=os.path.join(HERE, "room.blend"))
    sc = bpy.context.scene
    sc.cycles.samples = int(opt("samples", 160))
    for n in P.LIGHT_COLORS:
        o = bpy.data.objects["Light_" + n.capitalize()]
        o.data.energy *= opt(n, 1.0)

root = lambda o: root(o.parent) if o.parent else o
for o in bpy.data.objects:
    far = P.DRAWERS.get(root(o).name.split(".")[0])
    if far and o.name.startswith("Drawer_") and opt("open", 0.0):
        bpy.context.view_layer.update()
        way = (o.matrix_world.to_3x3() @ Vector(P.DRAWER_WAY)).normalized()
        o.matrix_world.translation += way * far * opt("open", 0.0)

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
pos, tgt, cd.lens = VIEWS[view]
cd.clip_start, cd.clip_end = 0.02, 200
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
