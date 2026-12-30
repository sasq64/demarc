"""Render rq2102.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [open[=0..1]] [key=Play,...] [handle=0..1] [tape[=0..1]] [grey] [nonormal] [s=1] [samples=96]
`tape` puts media/cassette.glb in: 1 is loaded, less is on its way out of the open door."""

import math
import os
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
opt = lambda k: next((o[len(k) + 1:] if "=" in o else "1" for o in opts if o.split("=")[0] == k), None)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "rq2102.glb"))
sc = bpy.context.scene
for o in bpy.data.objects:
    o.animation_data_clear()
    o.rotation_mode = "QUATERNION"
lid = bpy.data.objects["Lid"]
lid.rotation_quaternion = Quaternion()
turn = L.LID_OPEN * float(opt("open") or 0)
# the root is turned by the importer: pose in the nodes' own axes, which are Blender's
lid.rotation_quaternion = Quaternion((1, 0, 0), turn)
for k in (opt("key") or "").split(","):
    if k:
        bpy.data.objects["Key_" + k].rotation_quaternion = Quaternion((1, 0, 0), L.KEY_PRESS)
if opt("handle"):
    bpy.data.objects["Handle"].location.y -= float(opt("handle")) * L.HANDLE_OUT / 1000
for m in bpy.data.materials:
    b = m.node_tree.nodes.get("Principled BSDF")
    if "nonormal" in opts or "grey" in opts:
        for l in list(b.inputs["Normal"].links):
            m.node_tree.links.remove(l)
    if "grey" in opts and m.name != "window":
        for n in ("Base Color", "Roughness", "Metallic"):
            for l in list(b.inputs[n].links):
                m.node_tree.links.remove(l)
        b.inputs["Base Color"].default_value = (.5, .5, .5, 1)
        b.inputs["Roughness"].default_value = .6
if opt("tape") is not None:
    t = float(opt("tape"))
    slot = bpy.data.objects["Tape_Slot"]
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "../media/cassette.glb"))
    root = next(o for o in set(bpy.data.objects) - before if o.parent is None)
    bpy.context.view_layer.update()
    hinge = Vector((0, *L.HINGE)) / 1000
    m = Matrix.Translation(hinge) @ Matrix.Rotation(turn, 4, "X") @ Matrix.Translation(-hinge)
    slide = Matrix.Translation(Vector((0, -(1 - t) * L.TAPE_OUT / 1000, 0)))
    root.matrix_world = m @ slide @ Matrix.Translation(Vector(L.TAPE_AT) / 1000)

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, cd.lens = {
    "hero": ((.14, -.42, .40), (0, -.01, .02), 50),
    "top": ((0, 0, 1.1), (0, .001, 0), 85),
    "front": ((0, -.8, .12), (0, 0, .03), 85),
    "low": ((-.30, -.38, .12), (0, -.02, .025), 60),
    "side": ((-1.0, 0, .05), (0, 0, .026), 110),
    "right": ((1.0, 0, .05), (0, 0, .026), 110),
    "rear": ((.18, .5, .32), (0, 0, .02), 50),
    "keys": ((.0, -.30, .22), (0, -.085, .04), 60),
    "door": ((-.22, -.30, .22), (0, -.04, .05), 50),
    "open": ((.0, -.33, .21), (0, -.06, .05), 50),  # as the photo with the door open
    "under": ((.05, -.2, -.6), (0, 0, 0), 50),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(opt("s") or 1)
sc.render.resolution_x, sc.render.resolution_y = int(1400 * s), int(1000 * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = .42
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


sg = -1 if view in ("rear",) else 1
area((-.7 * sg, -.9 * sg, 1.1), (0, 0, .03), .9, 26)
area((1.0 * sg, -.3 * sg, .8), (0, 0, .03), 1.0, 12)
if view == "under":
    area((.3, -.6, -1.2), (0, 0, 0), .8, 30)
else:
    bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0, -.0003))
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.75, .75, .75, 1)
    bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = int(opt("samples") or 96)
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
