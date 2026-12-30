"""Render a model's .glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <model> front|back|hero|low [tint=r,g,b] [clear] [flat] [s=1]
front and back look straight at it, 8 pixels a mm. `tint` colours the Shell as minimarc is to, `clear` makes it
clear plastic, `flat` leaves the normal map out."""

import math
import os
import sys

import bpy
from mathutils import Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, model, view, opts = a[0], a[1], a[2], a[3:]
PX, MARGIN = 8, 4
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, model + ".glb"))
sc = bpy.context.scene
w, h, t = (v / 1000 for v in L.SIZES[model])
s = float(next((o[2:] for o in opts if o.startswith("s=")), 1))
tint = next((tuple(float(v) for v in o[5:].split(",")) for o in opts if o.startswith("tint=")), None)

for mat in bpy.data.materials:
    nt = mat.node_tree
    if "flat" in opts:
        for link in [l for l in nt.links if l.to_socket.name == "Normal"]:
            nt.links.remove(link)
shell = bpy.data.objects.get("Shell")
if shell and (tint or "clear" in opts):
    mat = shell.data.materials[0].copy()
    shell.data.materials[0] = mat
    nt = mat.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    if "clear" in opts:
        for link in [l for l in nt.links if l.to_socket.name == "Base Color"]:
            nt.links.remove(link)
        bsdf.inputs["Base Color"].default_value = (*(tint or (1, 1, 1)), 1)
        bsdf.inputs["Transmission Weight"].default_value = 1
        bsdf.inputs["Roughness"].default_value = 0.05
        for link in [l for l in nt.links if l.to_socket.name == "Roughness"]:
            nt.links.remove(link)
    else:
        link = next(l for l in nt.links if l.to_socket.name == "Base Color")
        mix = nt.nodes.new("ShaderNodeMix")
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        mix.inputs[0].default_value = 1
        mix.inputs[7].default_value = (*tint, 1)
        nt.links.new(link.from_socket, mix.inputs[6])
        nt.links.new(mix.outputs[2], bsdf.inputs["Base Color"])

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.005, 50
middle = Vector((0, 0, t / 2))
if view in ("front", "back"):
    cd.type = "ORTHO"
    W, H = round((w * 1000 + 2 * MARGIN) * PX), round((h * 1000 + 2 * MARGIN) * PX)
    cd.ortho_scale = max(W, H) / PX / 1000
    cam.location = (0, 0, 1 if view == "front" else -1)
    cam.rotation_euler = (0, 0 if view == "front" else math.pi, 0)
    below = view == "back"
else:
    W, H = 1400, 1000
    d = max(w, h) * 2.6
    pos = Vector((-0.45 * d, -0.75 * d, 0.5 * d)) if view == "hero" else Vector((0.3 * d, -0.9 * d, 0.16 * d))
    cd.lens = 70
    cam.location = pos
    cam.rotation_euler = (middle - pos).to_track_quat("-Z", "Y").to_euler()
    below = False
sc.render.resolution_x, sc.render.resolution_y = round(W * s), round(H * s)
sc.render.resolution_percentage = 100
sc.render.filepath = os.path.abspath(out)
sc.view_settings.view_transform = "Standard"

wd = bpy.data.worlds.new("w")
wd.use_nodes = True
wd.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
wd.node_tree.nodes["Background"].inputs[1].default_value = 0.5
sc.world = wd


def area(p, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (middle - Vector(p)).to_track_quat("-Z", "Y").to_euler()


k = -1 if below else 1
area((-0.3, 0.25, 0.3 * k), 0.25, 3.0)
area((0.4, -0.3, 0.35 * k), 0.3, 1.2)
if view in ("hero", "low"):
    bpy.ops.mesh.primitive_plane_add(size=4, location=(0, 0, -0.0002))
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.75, 0.75, 0.75, 1)
    bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 48
sc.cycles.use_denoising = True
bpy.ops.render.render(write_still=True)
