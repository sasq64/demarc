"""Render a1010.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [off] [pressed] [disk=0..1] [media=floppy35.glb] [nonormal] [grey] [s=1] [n=48] [cam=x,y,z,tx,ty,tz,lens] [res=WxH]
`disk` puts media/floppy35.glb in, from the slot's mouth (0) to all the way in (1)."""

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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "a1010.glb"))
sc = bpy.context.scene
for m in bpy.data.materials:
    b = m.node_tree.nodes.get("Principled BSDF")
    if "off" in opts:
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
    if "nonormal" in opts or "grey" in opts:
        for l in list(b.inputs["Normal"].links):
            m.node_tree.links.remove(l)
if "pressed" in opts:
    bpy.data.objects["Button_Eject"].location.y += L.BUTTON_TRAVEL / 1000
if opt("disk") is not None:
    t = float(opt("disk"))
    a, b = bpy.data.objects["Disk_Slot"], bpy.data.objects["Disk"]
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=opt("media") or os.path.join(HERE, "../media/floppy35.glb"))
    root = next(o for o in set(bpy.data.objects) - before if o.parent is None)
    bpy.context.view_layer.update()
    root.location = a.matrix_world.translation.lerp(b.matrix_world.translation, t)

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
Y = -L.D / 2000
pos, tgt, cd.lens = {
    "hero": ((-.22, Y - .36, .24), (.0, Y + .08, .025), 50),
    "right": ((.25, Y - .34, .22), (.0, Y + .08, .025), 50),
    "front": ((0, Y - .9, .035), (0, Y, .035), 110),
    "close": ((.0, Y - .3, .06), (0, Y, .035), 70),
    "low": ((-.1, Y - .3, .045), (0, Y, .035), 60),
    "above": ((0, Y - .22, .34), (0, Y + .03, .0), 50),
    "rear": ((.24, -Y + .32, .22), (.0, -Y - .08, .025), 50),
    "back": ((0, -Y + .9, .035), (0, -Y, .035), 110),
    "top": ((0, 0, 1.0), (0, .001, 0), 85),
    "under": ((0, 0, -1.0), (0, .001, 0), 85),
    "side": ((-.9, 0, .035), (0, 0, .035), 85),
    "sidelow": ((.5, Y - .12, .16), (0, 0, .03), 60),
}[view]
if opt("cam"):
    v = [float(x) for x in opt("cam").split(",")]
    pos, tgt, cd.lens = v[:3], v[3:6], v[6]
cam.location = pos
turn = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y")
if view == "under":  # the front nearest
    turn = turn @ Quaternion((0, 0, 1), math.pi)
cam.rotation_euler = turn.to_euler()
s = float(opt("s") or 1)
rx, ry = (int(v) for v in opt("res").split("x")) if opt("res") else (1400, 1000)
sc.render.resolution_x, sc.render.resolution_y = int(rx * s), int(ry * s)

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
