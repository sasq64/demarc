"""Render magholder.glb re-imported, so what is judged is what ships.
  blender -b -t 5 -P render.py -- <out.png> hero|end|side|top|low|far [color=red,blue] [empty] [n=13] [lod=far] [flat] [grey] [s=1]
`color` is one or more of red, blue, black, white, green, yellow, grey or r/g/b (sRGB, 0..255): a holder for each,
side by side, `Shell` multiplied by it as minimarc does. `n` is how many magazines of the stand-in, `empty` none.
`lod=far` draws `Shell_Far` in place of `Shell`; the view `far` does so by itself, from 2 m. `flat` leaves the
normal map out, `grey` the textures."""

import os
import sys

import bmesh
import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

a = sys.argv[sys.argv.index("--") + 1:]
out, view, opts = a[0], a[1], a[2:]
opt = lambda k: next((o[len(k) + 1:] for o in opts if o.startswith(k + "=")), None)
n = 0 if "empty" in opts else int(opt("n") or L.CAPACITY)
far = view == "far" or opt("lod") == "far"
NAMED = {"red": (200, 38, 34), "blue": (28, 88, 190), "black": (30, 30, 32), "white": (245, 245, 243), "green": (40, 140, 70),
         "yellow": (235, 190, 30), "grey": (150, 150, 150)}
colors = [NAMED[c] if c in NAMED else tuple(float(v) for v in c.split("/"))
          for c in (opt("color") or ("red,black,white,blue,green" if view == "far" else "red")).split(",")]
pitch = (L.W + 3) / 1000 if view == "far" else .11

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "magholder.glb"))
sc = bpy.context.scene
obs = {o.name: o for o in bpy.data.objects}
standin = obs["Standin"]
bm = bmesh.new()  # the first n magazines, as minimarc draws the first n * K triangles
bm.from_mesh(standin.data)
bm.faces.ensure_lookup_table()
bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index >= n * L.K], context="FACES")
bm.to_mesh(standin.data)
obs["Shell" if far else "Shell_Far"].hide_render = True
shell = obs["Shell_Far" if far else "Shell"]
lin = lambda c: ((c + .055) / 1.055) ** 2.4 if c > .04045 else c / 12.92
for m in bpy.data.materials:
    nt = m.node_tree
    if "flat" in opts or "grey" in opts:
        for l in [l for l in nt.links if l.to_socket.name == "Normal"]:
            nt.links.remove(l)
    if "grey" in opts:
        for l in [l for l in nt.links if l.to_socket.name == "Base Color"]:
            nt.links.remove(l)


BASE = shell.data.materials[0]


def tinted(c):
    mat = BASE.copy()
    nt = mat.node_tree
    bsdf = next(k for k in nt.nodes if k.type == "BSDF_PRINCIPLED")
    link = next((l for l in nt.links if l.to_socket.name == "Base Color"), None)
    if link:
        mix = nt.nodes.new("ShaderNodeMix")
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        mix.inputs[0].default_value = 1
        mix.inputs[7].default_value = (*(lin(v / 255) for v in c), 1)
        nt.links.new(link.from_socket, mix.inputs[6])
        nt.links.new(mix.outputs[2], bsdf.inputs["Base Color"])
    return mat


x0 = -pitch * (len(colors) - 1) / 2
for i, c in enumerate(colors):
    for o in (shell, standin, obs["Label"]):
        d = o if i == 0 else o.copy()
        if i:
            d.parent = None
            sc.collection.objects.link(d)
        d.location = (x0 + pitch * i, 0, 0)
        if o is shell:
            d.data = o.data.copy()
            d.data.materials[0] = tinted(c)

cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam
cd.clip_start, cd.clip_end = 0.01, 50
pos, tgt, cd.lens = {
    "hero": ((.52, -.62, .42), (0, 0, .14), 50),  # the tall end and a side, as the photo's red one
    "low": ((.5, .66, .42), (0, 0, .13), 50),  # from the low end, as the photo's blue one
    "end": ((0, -1.1, .18), (0, 0, .155), 85),
    "side": ((-1.3, 0, .16), (0, 0, .155), 85),
    "top": ((0, -.06, 1.1), (0, 0, 0), 110),
    "far": ((.35, -2.0, .45), (0, -.1, .15), 135),  # in a bookcase, from 2 m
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


sg = -1 if view == "low" else 1
area((-.9, -1.2 * sg, 1.4), (0, 0, .15), .9, 40)
area((1.3, -.5 * sg, .9), (0, 0, .15), 1.0, 22)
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
