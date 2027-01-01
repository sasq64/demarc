"""Render dice.glb re-imported, or the High collection of dice.blend.
  blender -b -t 5 -P render.py -- <out.png> <view> [grey] [nonormal] [high] [s=1]
Views: row (three-quarter from above), rake (low, a raking light), back (the row from behind),
d4 d6 d8 d10 d12 d20 (close), sheet_d4 .. sheet_d20 (a copy a face, that face up and upright,
in layout.py's order, from straight above)."""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
MM = 0.001
if "high" in opts:
    bpy.ops.wm.open_mainfile(filepath=os.path.join(HERE, "dice.blend"))
    for o in list(bpy.data.collections["Low"].objects):
        bpy.data.objects.remove(o)
    obs = {n: bpy.data.objects[n + "_High"] for n in L.DICE}
    for n, o in obs.items():
        o.location = Vector(L.place(n)) * MM
else:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "dice.glb"))
    obs = {n: bpy.data.objects[n] for n in L.DICE}
sc = bpy.context.scene

if "grey" in opts:
    grey = bpy.data.materials.new("grey")
    grey.use_nodes = True
    grey.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.5, .5, .5, 1)
    grey.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.35
    for o in obs.values():
        for i in range(len(o.data.materials)):
            o.data.materials[i] = grey
if "nonormal" in opts:
    for m in bpy.data.materials:
        for l in list(m.node_tree.links):
            if l.to_socket.name == "Normal":
                m.node_tree.links.remove(l)

wide, ortho = (1800, 700), None
if view.startswith("sheet_"):
    name = view[6:].upper()
    d, o = L.die(name), obs[name]
    for other in obs.values():
        if other is not o:
            bpy.data.objects.remove(other)
    n = len(d.faces)
    cols = {4: 2, 6: 3, 8: 4, 10: 5, 12: 4, 20: 5}[n]
    rows = math.ceil(n / cols)
    pitch = 27.0
    for i, f in enumerate(d.faces):
        c = o if i == 0 else o.copy()
        if i:
            sc.collection.objects.link(c)
        R = Matrix((f["u"], f["v"], f["n"])).to_4x4()
        at = Vector(((i % cols - (cols - 1) / 2) * pitch, ((rows - 1) / 2 - i // cols) * pitch, 2 * d.rho)) * MM
        c.matrix_world = Matrix.Translation(at) @ R @ Matrix.Translation(-Vector(f["c"]) * MM)
    pos, tgt, lens = (0, 0, 0.5), (0, 0, 0), 50
    ortho = rows * pitch * MM
    wide = (int(1400 * cols / rows) if cols / rows < 1.4 else 1800, int(1800 * rows / cols) if cols / rows >= 1.4 else 1400)
    floor_z = -0.03
else:
    floor_z = 0
    x = {n: L.place(n)[0] * MM for n in L.DICE}
    if view in ("row", "rake", "back"):
        pos, tgt, lens = {"row": ((0, -0.30, 0.21), (0, 0, 0.006), 72), "rake": ((0.02, -0.36, 0.075), (0, 0, 0.008), 68),
                          "back": ((0, 0.30, 0.21), (0, 0, 0.006), 72)}[view]
    else:
        cx = x[view.upper()]
        pos, tgt, lens = (cx + 0.03, -0.12, 0.085), (cx, 0, 0.008), 110
        wide = (1000, 900)

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end, cd.lens = 0.005, 10, lens
if ortho:
    cd.type, cd.ortho_scale = "ORTHO", ortho * max(1, wide[0] / wide[1])
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 1))
sc.render.resolution_x, sc.render.resolution_y = int(wide[0] * s), int(wide[1] * s)

w = bpy.data.worlds.new("w")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
w.node_tree.nodes["Background"].inputs[1].default_value = 0.06 if view == "rake" else 0.3
sc.world = w


def area(p, t, size, e):
    l = bpy.data.lights.new("a", "AREA")
    l.size, l.energy = size, e
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = p
    o.rotation_euler = (Vector(t) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


if view == "rake":
    area((-0.5, -0.25, 0.10), (0, 0, 0.01), 0.08, 6)
elif ortho:
    area((-0.3, -0.25, 0.25), (0, 0, 0), 0.15, 2.5)
    area((0.3, 0.1, 0.4), (0, 0, 0), 0.5, 1.5)
else:
    area((-0.25, -0.3, 0.4), (0, 0, 0.01), 0.3, 3.5)
    area((0.4, -0.2, 0.2), (0, 0, 0.01), 0.5, 1.2)
bpy.ops.mesh.primitive_plane_add(size=4, location=(0, 0, floor_z - 0.00002))
m = bpy.data.materials.new("floor")
m.use_nodes = True
m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.55, .53, .5, 1)
m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.7
bpy.context.object.data.materials.append(m)
sc.render.engine = "CYCLES"
sc.cycles.samples = 48
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
