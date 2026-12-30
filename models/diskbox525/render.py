"""Render diskbox525.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> <view> [open] [n=0..100] [real] [flat] [nolid] [s=1]
`n` is how many disks are in it (all, without it). They are the stand-in's first n, or with `real` that many of
media/floppy525.glb at the slots. Views: hero front side rear top low inside."""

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
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "diskbox525.glb"))
sc = bpy.context.scene
for o in bpy.data.objects:
    o.animation_data_clear()
lid = bpy.data.objects["Lid"]
lid.rotation_mode = "QUATERNION"
lid.rotation_quaternion = Quaternion((1, 0, 0), -L.OPEN) if "open" in opts else Quaternion()
lid.hide_render = "nolid" in opts
if "flat" in opts:
    for m in bpy.data.materials:
        b = m.node_tree.nodes.get("Principled BSDF")
        for l in list(b.inputs["Normal"].links):
            m.node_tree.links.remove(l)
n = int(opt("n") or L.CAPACITY)
stand = bpy.data.objects["Standin"]
if "real" in opts:
    stand.hide_render = True
    first, last = (bpy.data.objects[k].matrix_world.copy() for k in ("Slot_First", "Slot_Last"))
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "../media/floppy525.glb"))
    new = set(bpy.data.objects) - before
    root = next(o for o in new if o.parent is None)
    kids = [o for o in new if o.parent is root]
    for i in range(n):
        r = root if i == 0 else root.copy()
        if i:
            sc.collection.objects.link(r)
            for k in kids:
                c = k.copy()
                c.parent = r
                sc.collection.objects.link(c)
        r.rotation_mode = "QUATERNION"
        r.rotation_quaternion = first.to_quaternion()
        r.location = first.translation.lerp(last.translation, i / (L.CAPACITY - 1))
    if n == 0:
        for o in new:
            o.hide_render = True
else:
    me = stand.data  # the first n disks are the first n * K triangles
    assert len(me.polygons) == L.CAPACITY * L.K
    if n == 0:
        stand.hide_render = True
    elif n < L.CAPACITY:
        import bmesh
        bm = bmesh.new()
        bm.from_mesh(me)
        bm.faces.ensure_lookup_table()
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index >= n * L.K], context="FACES")
        bm.to_mesh(me)

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, cd.lens = {
    "hero": ((-.40, -.52, .40), (.0, .0, .06), 50),
    "front": ((0, -1.0, .16), (0, 0, .07), 85),
    "low": ((.30, -.55, .16), (.0, -.03, .07), 50),
    "side": ((-1.1, 0, .09), (0, 0, .075), 85),
    "rear": ((.42, .55, .36), (.0, .0, .06), 50),
    "top": ((0, -.02, 1.0), (0, 0, 0), 70),
    "inside": ((-.12, -.42, .42), (.0, -.03, .04), 50),
    "lock": ((-.10, -.36, .16), (.0, -.16, .06), 60),
}[view]
if "open" in opts and view in ("hero", "side", "rear", "low"):
    tgt = (tgt[0], tgt[1] + .03, tgt[2] + .06)
    cd.lens *= .78
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(opt("s") or 1)
sc.render.resolution_x, sc.render.resolution_y = int(1200 * s), int(900 * s)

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


sg = -1 if view == "rear" else 1
area((-.8 * sg, -1.0 * sg, 1.2), (0, 0, .05), .9, 22)
area((1.1 * sg, -.4 * sg, .8), (0, 0, .05), 1.0, 10)
bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0, -.0003))
m = bpy.data.materials.new("floor")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.7, .7, .7, 1)
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 48
sc.cycles.use_denoising = True
sc.cycles.transparent_max_bounces = 16
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
