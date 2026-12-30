"""Render diskbox35.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [open] [real|empty] [n=40] [flat] [nolid] [s=1]
Closed it has the stand-in, open the real disks (instances of ../media/floppy35.glb at the slots, tinted as
minimarc does); `real` and `empty` choose otherwise. `n` is how many disks, `flat` leaves the normal map out."""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
opt = lambda k: next((o[len(k) + 1:] for o in opts if o.startswith(k + "=")), None)
n = int(opt("n") or L.CAPACITY)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "diskbox35.glb"))
sc = bpy.context.scene
for o in bpy.data.objects:
    o.animation_data_clear()
lid = bpy.data.objects["Lid"]
lid.rotation_mode = "QUATERNION"
lid.rotation_quaternion = Quaternion((1, 0, 0), -L.OPEN) if "open" in opts else Quaternion()
lid.hide_render = "nolid" in opts
label = bpy.data.objects["Label"]
label.rotation_mode, label.rotation_quaternion, label.hide_render = "QUATERNION", lid.rotation_quaternion, lid.hide_render
real = ("open" in opts or "real" in opts) and "empty" not in opts
standin = bpy.data.objects["Standin"]
if real or "empty" in opts:
    standin.hide_render = True
else:  # the first n disks, as minimarc draws the first n * K triangles
    bm = bmesh.new()
    bm.from_mesh(standin.data)
    bm.faces.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index >= n * L.K], context="FACES")
    bm.to_mesh(standin.data)
if real:
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "../media/floppy35.glb"))
    new = set(bpy.data.objects) - before
    root = next(o for o in new if o.parent is None)
    first, last = (bpy.data.objects[k].matrix_world.copy() for k in ("Slot_First", "Slot_Last"))
    shell = next(o for o in new if o.name.startswith("Shell"))
    lin = lambda c: ((c + .055) / 1.055) ** 2.4 if c > .04045 else c / 12.92
    tints = []
    for c in L.PLASTICS:
        mat = shell.data.materials[0].copy()
        nt = mat.node_tree
        bsdf = next(k for k in nt.nodes if k.type == "BSDF_PRINCIPLED")
        link = next(l for l in nt.links if l.to_socket.name == "Base Color")
        mix = nt.nodes.new("ShaderNodeMix")
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        mix.inputs[0].default_value = 1
        mix.inputs[7].default_value = (*(lin(v / 255) for v in c), 1)
        nt.links.new(link.from_socket, mix.inputs[6])
        nt.links.new(mix.outputs[2], bsdf.inputs["Base Color"])
        tints.append(mat)
    for i in range(n):
        r = root if i == 0 else root.copy()
        if i:
            sc.collection.objects.link(r)
        for c in [o for o in new if o.parent is root] if i else ():
            d = c.copy()
            d.parent = r
            sc.collection.objects.link(d)
            c = d
        r.rotation_mode = "QUATERNION"
        r.rotation_quaternion = first.to_quaternion()
        r.location = first.translation.lerp(last.translation, i / (L.CAPACITY - 1))
    bpy.context.view_layer.update()
    shells = sorted((o for o in bpy.data.objects if o.name.startswith("Shell")), key=lambda o: -o.matrix_world.translation.y)
    for i, o in enumerate(shells):
        o.data = o.data.copy()
        o.data.materials[0] = tints[L.variant(i)]
for m in bpy.data.materials:
    if "flat" in opts and m.node_tree:
        for l in [l for l in m.node_tree.links if l.to_socket.name == "Normal"]:
            m.node_tree.links.remove(l)

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
up = .05 if "open" in opts else 0
pos, tgt, cd.lens = {
    "hero": ((-.3, -.42, .34), (.0, .0, .05 + up), 50),
    "photo": ((-.17, -.5, .36), (.01, .02, .085 + up), 50),  # as the photo of the open box
    "front": ((0, -.8, .1), (0, 0, .055 + up), 85),
    "side": ((-.9, 0, .06), (0, 0.02, .055 + up), 85),
    "rear": ((.3, .45, .3), (.0, .0, .05 + up), 50),
    "top": ((0, -.02, .8), (0, 0, 0), 60),
    "lock": ((-.06, -.26, .12), (0, -.09, .05), 60),
    "arm": ((-.12, -.52, .36), (0, 0, .05), 80),  # at arm's length on a desk
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(opt("s") or 1)
sc.render.resolution_x, sc.render.resolution_y = int(1200 * s), int(1000 * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = .5
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


sg = -1 if view == "rear" else 1
area((-.8 * sg, -1.0 * sg, 1.2), (0, 0, .05), .9, 22)
area((1.1 * sg, -.4 * sg, .8), (0, 0, .05), 1.0, 10)
bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0, -.0003))
m = bpy.data.materials.new("floor")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.7, .7, .7, 1)
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.transparent_max_bounces = 16
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
