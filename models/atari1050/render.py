"""Render atari1050.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [shut] [busy] [off] [disk=0..1] [flat] [grey] [s=1]
`disk` puts media/floppy525.glb in, from the slot's mouth (0) to all the way in (1)."""

import math
import os
import sys

import bpy
from mathutils import Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
opt = lambda k: next((o[len(k) + 1:] for o in opts if o.startswith(k + "=")), None)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "atari1050.glb"))
sc = bpy.context.scene
for o in bpy.data.objects:
    o.animation_data_clear()
latch = bpy.data.objects["Latch"]
latch.rotation_mode = "QUATERNION"
latch.rotation_quaternion = Quaternion((0, 1, 0), L.SHUT) if "shut" in opts else Quaternion()
for m in bpy.data.materials:
    b = m.node_tree.nodes.get("Principled BSDF")
    if "off" in opts or (m.name == "1050_Led_Drive" and "busy" not in opts):
        b.inputs["Emission Strength"].default_value = 0
    elif "Led" in m.name:
        b.inputs["Emission Strength"].default_value = 6
    if "grey" in opts:
        for k in ("Base Color", "Roughness", "Metallic"):
            for l in list(b.inputs[k].links):
                m.node_tree.links.remove(l)
        b.inputs["Base Color"].default_value = (.6, .6, .6, 1)
        b.inputs["Roughness"].default_value = .6
        b.inputs["Metallic"].default_value = 0
    if "flat" in opts or "grey" in opts:
        for l in list(b.inputs["Normal"].links):
            m.node_tree.links.remove(l)
if opt("disk") is not None:
    t = float(opt("disk"))
    a, b = bpy.data.objects["Disk_Slot"], bpy.data.objects["Disk"]
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "../media/floppy525.glb"))
    root = next(o for o in set(bpy.data.objects) - before if o.parent is None)
    bpy.context.view_layer.update()
    root.rotation_mode = "QUATERNION"
    root.rotation_quaternion = b.matrix_world.to_quaternion()
    root.location = a.matrix_world.translation.lerp(b.matrix_world.translation, t)

if view == "pair":
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "../atari800xl/atari800xl.glb"))
    root = next(o for o in set(bpy.data.objects) - before if o.parent is None)
    root.location = (-L.HW / 1000 - .03 - .1875, -L.D / 2000 + .109, 0)

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
Y = -L.D / 2000
pos, tgt, cd.lens = {
    "hero": ((-.3, Y - .42, .3), (.0, Y + .1, .03), 50),  # as the photos from the front left
    "right": ((.38, Y - .34, .36), (.0, Y + .12, .02), 50),  # as the museum's photo from the front right
    "front": ((0, Y - .9, .045), (0, Y, .045), 85),
    "low": ((-.06, Y - .26, .14), (-.01, Y, .04), 50),  # as the photo of the front panel
    "above": ((0, Y - .42, .62), (0, Y + .13, .0), 50),  # as the photo from above the front
    "rear": ((-.4, -Y + .36, .4), (.0, -Y - .12, .02), 50),
    "back": ((0, -Y + .62, .07), (0, -Y, .045), 70),  # as the straight photo of the back
    "top": ((0, 0, 1.2), (0, .001, 0), 60),
    "under": ((0, Y - .12, -.75), (0, Y + .16, 0), 50),  # as the photo of the underside: the front nearest
    "close": ((-.04, Y - .4, .17), (0, Y, .045), 50),  # a seated eye, 40 cm off
    "pair": ((-.18, Y - .6, .42), (-.17, Y + .08, .02), 32),  # with the 800XL to its left
    "side": ((-.9, 0, .1), (0, 0, .045), 70),
}[view]
cam.location = pos
turn = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y")
if view == "under":  # the front nearest, as one holds it
    turn = turn @ Quaternion((0, 0, 1), math.pi)
cam.rotation_euler = turn.to_euler()
s = float(opt("s") or 1)
sc.render.resolution_x, sc.render.resolution_y = int(1400 * s), int(1000 * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = .45
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


sg = -1 if view in ("rear", "back") else 1
area((-.8 * sg, -1.0 * sg, 1.2), (0, 0, .05), .9, 22)
area((1.1 * sg, -.4 * sg, .8), (0, 0, .05), 1.0, 10)
if view == "under":
    area((.3, -.6, -1.2), (0, 0, 0), .8, 25)
else:
    bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0, -.0003))
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.7, .7, .7, 1)
    bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = int(opt("n") or 48)
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
