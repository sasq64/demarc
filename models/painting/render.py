"""Render painting.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> front|three|corner|lamp|under [lit] [grey] [nonormal]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

out, view, *flags = sys.argv[sys.argv.index("--") + 1:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "painting.glb"))
sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start = 0.01
# The painting's middle is 1.40 over the floor: eyes at 1.65 are 0.25 over it.
pos, tgt, cd.lens = {
    "front": ((0, -3.0, 0.25), (0, 0, 0.05), 42),
    "three": ((1.35, -1.5, 0.25), (-0.1, 0, 0.05), 30),
    "corner": ((0.62, -0.42, 0.28), (0.8, 0, 0.45), 50),
    "lamp": ((0.32, -0.6, 0.5), (0.0, -0.08, 0.62), 50),
    "under": ((0.25, -0.35, 0.3), (0.0, -0.13, 0.66), 40),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
sc.render.resolution_x, sc.render.resolution_y = 960, 640
lit = "lit" in flags
w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 0.9, 0.8, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.03 if lit else 0.3
sc.world = w
if not lit:
    l = bpy.data.lights.new("a", "AREA")
    l.energy, l.size = 90, 1.5
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = (-1.6, -2.2, 1.3)
    o.rotation_euler = (Vector((0, 0, 0)) - o.location).to_track_quat("-Z", "Y").to_euler()
bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0.0005, 0), rotation=(1.5708, 0, 0))
wall = bpy.data.materials.new("wall")
wall.use_nodes = True
wall.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.147, 0.054, 0.019, 1)  # 6b4226
wall.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.6
bpy.context.object.data.materials.append(wall)
mat = bpy.data.materials["Painting"]
nt = mat.node_tree
bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
if "grey" in flags:
    for name in ("Base Color", "Roughness", "Metallic", "Normal"):
        for link in list(bsdf.inputs[name].links):
            nt.links.remove(link)
    bsdf.inputs["Base Color"].default_value = (0.5, 0.5, 0.5, 1)
    bsdf.inputs["Roughness"].default_value = 0.6
    bsdf.inputs["Metallic"].default_value = 0
if "nonormal" in flags:
    for link in list(bsdf.inputs["Normal"].links):
        nt.links.remove(link)
if lit:
    bulb = Vector(L.BULB) / 1000
    l = bpy.data.lights.new("bulb", "AREA")  # the tube: a line of light that the hood shades
    l.shape, l.size, l.size_y, l.spread = "RECTANGLE", L.TUBE_LEN / 1000, 0.016, 3.14159
    l.energy, l.color = 9, (1.0, 0.82, 0.62)
    o = bpy.data.objects.new("bulb", l)
    sc.collection.objects.link(o)
    o.location = bulb
    o.rotation_euler = Vector(L.HOOD_OPEN).to_track_quat("-Z", "Z").to_euler()
    glow = bpy.data.objects["Painting_Glow"]
    glow.visible_shadow = False
    on = mat.copy()
    b = next(n for n in on.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Emission Color"].default_value = (1.0, 0.85, 0.65, 1)
    b.inputs["Emission Strength"].default_value = 6
    glow.data.materials[0] = on
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
