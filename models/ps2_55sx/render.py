"""Render ps2_55sx.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [off] [busy] [switch=off] [pressed] [disk=0..1] [flat] [grey] [s=1]
      [cam=x,y,z,rx,ry,rz,lens_mm,sensor_mm res=WxH]
`disk` puts media/floppy35.glb in, from the slot's mouth (0) to all the way in (1). `cam` is a camera in Blender's
axes (metres, radians), for laying a render over a photo."""

import math
import os
import sys

import bpy
from mathutils import Euler, Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
opt = lambda k: next((o[len(k) + 1:] for o in opts if o.startswith(k + "=")), None)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "ps2_55sx.glb"))
sc = bpy.context.scene
if opt("switch") == "off":
    o = bpy.data.objects["Power_Switch"]
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = Quaternion((1, 0, 0), math.radians(2 * L.SWITCH_ON))
if "pressed" in opts:
    bpy.data.objects["Button_Eject"].location.y += L.BUTTON_TRAVEL / 1000
grey = None
if "grey" in opts:
    grey = bpy.data.materials.new("grey")
    grey.use_nodes = True
    grey.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.6, .6, .6, 1)
for m in list(bpy.data.materials):
    if m is grey:
        continue
    b = m.node_tree.nodes.get("Principled BSDF")
    lit = m.name == "LED_Power" or (m.name == "LED_Disk" and "busy" in opts)
    if "off" in opts or (m.name.startswith("LED") and not lit):
        b.inputs["Emission Strength"].default_value = 0
    elif lit:
        b.inputs["Emission Color"].default_value = {"LED_Power": (.2, 1, .1, 1), "LED_Disk": (1, .55, .05, 1)}[m.name]
        b.inputs["Emission Strength"].default_value = 6
        e = b.inputs["Emission Color"]
        for l in list(e.links):
            m.node_tree.links.remove(l)
    if "flat" in opts:
        for l in list(b.inputs["Normal"].links):
            m.node_tree.links.remove(l)
if grey:
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(grey)
if opt("disk") is not None:
    t = float(opt("disk"))
    a, b = bpy.data.objects["Disk_Slot"], bpy.data.objects["Disk"]
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "../media/floppy35.glb"))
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
s = float(opt("s") or 1)
sc.render.resolution_x, sc.render.resolution_y = int(1400 * s), int(1000 * s)
if opt("cam"):
    v = [float(c) for c in opt("cam").split(",")]
    cam.location, cam.rotation_euler = v[:3], Euler(v[3:6])
    cd.lens, cd.sensor_width = v[6], v[7]
    cd.sensor_fit = "HORIZONTAL"
    sc.render.resolution_x, sc.render.resolution_y = (int(c) for c in opt("res").split("x"))
else:
    pos, tgt, cd.lens = {
        "hero": ((-.42, Y - .55, .42), (.0, Y + .17, .03), 50),
        "front": ((0, Y - 1.1, .16), (0, Y, .05), 85),
        "drive": ((-.05, Y - .3, .13), (.03, Y, .065), 50),
        "low": ((.2, Y - .5, .04), (.0, Y, .05), 50),
        "rear": ((.42, -Y + .55, .42), (.0, -Y - .17, .03), 50),
        "back": ((0, -Y + 1.1, .16), (0, -Y, .05), 85),
        "ports": ((-.1, -Y + .32, .1), (-.09, -Y, .045), 50),
        "top": ((0, 0, 1.6), (0, .001, 0), 60),
        "under": ((.2, Y - .4, -.9), (0, 0, 0), 50),
        "left": ((-1.2, 0, .16), (0, 0, .05), 85),
        "right": ((1.2, 0, .16), (0, 0, .05), 85),
    }[view]
    cam.location = pos
    cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = .35
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


sg = -1 if view in ("rear", "back", "ports") else 1
area((-.9 * sg, -1.2 * sg, 1.3), (0, 0, .05), 1.0, 24)
area((1.2 * sg, -.5 * sg, .8), (0, 0, .05), 1.0, 9)
if view == "under":
    area((.3, -.6, -1.2), (0, 0, 0), .8, 40)
else:
    bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0, -.0003))
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.5, .5, .5, 1)
    bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = int(opt("n") or 48)
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
