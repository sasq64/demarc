"""The PC with the 1084 on top and the Model M in front, to check scale.
  blender -b -t 5 -P render_setup.py -- <out.png> [three|front|side] [s=1]"""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[sys.argv.index("--") + 1:]
out, opts = a[0], a[1:]
view = next((o for o in opts if "=" not in o), "three")
s = float(next((o[2:] for o in opts if o.startswith("s=")), 1))
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene


def load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, path))
    new = set(bpy.data.objects) - before
    for o in new:
        o.animation_data_clear()
    bpy.context.view_layer.update()
    return [o for o in new if o.parent is None], new


def box(objs):
    pts = [o.matrix_world @ Vector(c) for o in objs if o.type == "MESH" for c in o.bound_box]
    return (Vector([min(p[i] for p in pts) for i in range(3)]),
            Vector([max(p[i] for p in pts) for i in range(3)]))


def move(roots, d):
    for r in roots:
        r.location += d
    bpy.context.view_layer.update()


pc_r, pc = load("ps2_55sx.glb")
lo, hi = box(pc)
mon_r, mon = load("../1084/1084.glb")
mlo, mhi = box(mon)
move(mon_r, Vector(((lo.x + hi.x - mlo.x - mhi.x) / 2, lo.y + 0.02 - mlo.y, hi.z - mlo.z)))
kb_r, kb = load("../modelm/modelm.glb")
klo, khi = box(kb)
move(kb_r, Vector(((lo.x + hi.x - klo.x - khi.x) / 2, lo.y - 0.07 - khi.y, -klo.z)))
klo, khi = box(kb)
mlo, mhi = box(mon)
print("PC %s, monitor %s, keyboard %s, mm" % tuple(
    " x ".join("%.0f" % (1000 * v) for v in (h - l)) for l, h in ((lo, hi), (mlo, mhi), (klo, khi))))

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
Y = klo.y
pos, tgt, cd.lens = {
    "three": ((-.75, Y - .85, .75), (0, -.12, .2), 50),
    "front": ((0, Y - 1.8, .25), (0, 0, .24), 85),
    "side": ((-2.2, -.1, .25), (0, -.1, .24), 85),
}[view]
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
sc.render.resolution_x, sc.render.resolution_y = int(1400 * s), int(1000 * s)
if view in ("front", "side"):
    cd.type = "ORTHO"
    cd.ortho_scale = 0.9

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


area((-1.2, -1.5, 1.8), (0, 0, .2), 1.2, 70)
area((1.6, -.6, 1.2), (0, 0, .2), 1.4, 30)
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
