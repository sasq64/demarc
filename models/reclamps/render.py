"""Render reclamps.glb re-imported, by a wall, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> all|pendant|under|table|floor|stair [lit] [grey] [bare] [s=1]
`lit` puts a warm point light at each bulb's place and makes the glow nodes glow; the shades then
shut the light in as real ones do. With `bare` they throw no shadow, as in the room's bake."""

import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "reclamps.glb"))
bpy.context.view_layer.update()
lit, grey = "lit" in opts, "grey" in opts
P = {n: Vector(L.STAND[n]) for n in L.NODES}

sc = bpy.context.scene
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
p, t, f = P["Pendant"], P["Table_Lamp"], P["Floor_Lamp"]
w = P["Stair_Light"]
pos, tgt, lens, aspect = {
    "all": ((0.1, 4.6, 1.5), (0.1, 0, 1.12), 34, 0.75),
    "pendant": ((p.x + 0.5, 1.9, 1.55), (p.x, p.y, 1.5), 40, 1.0),
    "under": ((p.x + 0.45, 1.0, 1.0), (p.x, p.y, 1.42), 40, 1.0),  # from a chair at the table
    "table": ((t.x + 0.35, 1.7, 1.05), (t.x, t.y, 0.78), 50, 1.0),
    "floor": ((f.x + 0.5, 3.2, 1.3), (f.x, f.y, 0.85), 50, 1.25),
    "shade": ((f.x + 0.3, 1.5, 1.75), (f.x, f.y, 1.4), 50, 1.0),
    "stair": ((w.x + 0.45, 0.75, w.z - 0.1), (w.x, 0.06, w.z), 60, 1.0),
}[view]
cd.lens = lens
cam.location = pos
cam.rotation_euler = (Vector(tgt) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
s = float(next((o[2:] for o in opts if o.startswith("s=")), 1))
sc.render.resolution_x, sc.render.resolution_y = int(960 * s), int(960 * aspect * s)

wd = bpy.data.worlds.new("w")
wd.use_nodes = True
wd.node_tree.nodes["Background"].inputs[0].default_value = (1, 0.9, 0.8, 1)
wd.node_tree.nodes["Background"].inputs[1].default_value = 0.015 if lit else 0.12
sc.world = wd


def light(kind, at, to, size, e):
    l = bpy.data.lights.new("a", kind)
    l.energy = e
    if kind == "AREA":
        l.size, l.color = size, (1.0, 0.9, 0.78)
    else:
        l.shadow_soft_size, l.color = 0.03, (1.0, 0.62, 0.33)
    o = bpy.data.objects.new("a", l)
    sc.collection.objects.link(o)
    o.location = at
    o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()


def slab(name, box, color, rough=0.8):
    x0, x1, y0, y1, z0, z1 = box
    bpy.ops.mesh.primitive_cube_add(size=1, location=((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2), scale=(x1 - x0, y1 - y0, z1 - z0))
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    bpy.context.object.data.materials.append(m)


lamps = [o for o in bpy.data.objects if o.type == "MESH"]
base = bpy.data.materials["RecLamps"]
if grey:
    g = bpy.data.materials.new("grey")
    g.use_nodes = True
    g.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.6, .6, .6, 1)
    for o in lamps:
        o.data.materials[0] = g
if lit:
    glow = base.copy()
    nt = glow.node_tree
    b = nt.nodes["Principled BSDF"]
    tex = b.inputs["Base Color"].links[0].from_socket
    nt.links.new(tex, b.inputs["Emission Color"])
    b.inputs["Emission Strength"].default_value = 1.2
    for n, e in (("Pendant", 40), ("Table_Lamp", 25), ("Floor_Lamp", 40), ("Stair_Light", 10)):
        o = bpy.data.objects[n + "_Glow"]
        if not grey:
            o.data.materials[0] = glow
        o.visible_shadow = "bare" not in opts and n != "Stair_Light"
        light("POINT", o.matrix_world.translation, (0, 0, 0), 0, e)
else:
    light("AREA", (1.5, 3.0, 2.2), (0, 0, 1.0), 1.5, 90)
    light("AREA", (-2.0, 2.5, 1.2), (0, 0, 1.0), 1.5, 30)
    light("AREA", (0.3, 2.0, 0.2), (0.3, 0, 1.2), 1.0, 10)

slab("wall", (-3, 3, -0.02, -0.0005, 0, 2.25), (.25, .12, .06), 0.5)
slab("floor", (-3, 3, -0.02, 5, -0.02, 0), (.16, .09, .05), 1.0)
slab("ceiling", (-3, 3, -0.02, 5, 2.25, 2.27), (.7, .66, .58))
slab("end_table", (t.x - 0.25, t.x + 0.25, t.y - 0.25, t.y + 0.25, 0, t.z), (.28, .15, .07), 0.45)
slab("game_table", (p.x - 0.55, p.x + 0.55, p.y - 0.3, p.y + 1.1, 0.70, 0.74), (.28, .15, .07), 0.45)
sc.render.engine = "CYCLES"
sc.cycles.samples = 64
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.render.filepath = os.path.abspath(out)
bpy.ops.render.render(write_still=True)
