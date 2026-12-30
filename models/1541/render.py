"""Render 1541.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [shut] [off] [disk=0..1] [flat] [s=1]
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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "1541.glb"))
sc = bpy.context.scene
for o in bpy.data.objects:
    o.animation_data_clear()
latch = bpy.data.objects["Latch"]
latch.rotation_mode = "QUATERNION"
latch.rotation_quaternion = Quaternion((0, 1, 0), L.SHUT) if "shut" in opts else Quaternion()
for m in bpy.data.materials:
    b = m.node_tree.nodes.get("Principled BSDF")
    if "off" in opts or (m.name == "1541_Led_Drive" and "busy" not in opts):
        b.inputs["Emission Strength"].default_value = 0
    elif "Led" in m.name:
        b.inputs["Emission Strength"].default_value = 6
    if "flat" in opts:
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

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
Y = -L.D / 2000
pos, tgt, cd.lens = {
    "hero": ((-.4, Y - .36, .5), (.0, Y + .17, .02), 50),  # as the studio photo of the front
    "front": ((0, Y - .9, .05), (0, Y, .05), 85),
    "low": ((-.1, Y - .3, .06), (.0, Y, .05), 50),  # as the photo from the table
    "badge": ((-.02, Y - .26, .09), (-.02, Y, .068), 50),
    "lever": ((-.1, Y - .2, .12), (-.01, Y, .04), 50),
    "rear": ((-.4, -Y + .36, .5), (.0, -Y - .17, .02), 50),
    "back": ((.06, -Y + .5, .1), (0, -Y, .048), 60),
    "top": ((0, 0, 1.2), (0, .001, 0), 60),
    "under": ((.1, Y - .3, -.7), (0, 0, 0), 50),
    "side": ((-.9, 0, .12), (0, 0, .05), 70),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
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
sc.cycles.samples = 48
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
