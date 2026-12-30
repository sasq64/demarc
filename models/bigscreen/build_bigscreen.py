"""Build the big screen: blender -b --python-exit-code 1 -P build_bigscreen.py
A projection screen in a black frame, hung in a goalpost of box truss. Writes bigscreen.blend and bigscreen.glb."""

import math
import os
import random
import sys

import bpy
import numpy as np
from mathutils import Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

rnd = random.Random(4)
X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))
PTS, UVS = [], []


def face(pts, swatch):
    """Four corners against the clock from outside, on a random part of the swatch."""
    l, t, r, b = L.SWATCHES[swatch]
    w, h = (r - l) * 0.4, (b - t) * 0.4
    l, t = l + 0.02 + rnd.random() * (r - l - w - 0.04), t + 0.02 + rnd.random() * (b - t - h - 0.04)
    uv = [(l, 1 - t - h), (l + w, 1 - t - h), (l + w, 1 - t), (l, 1 - t)]
    for i in (0, 1, 2, 0, 2, 3):
        PTS.append(Vector(pts[i]))
        UVS.append(uv[i])


def box(x0, x1, y0, y1, z0, z1, swatch, sides="xXyYzZ"):
    corners = {
        "Z": ((x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)), "z": ((x0, y1, z0), (x1, y1, z0), (x1, y0, z0), (x0, y0, z0)),
        "y": ((x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)), "Y": ((x1, y1, z0), (x0, y1, z0), (x0, y1, z1), (x1, y1, z1)),
        "x": ((x0, y1, z0), (x0, y0, z0), (x0, y0, z1), (x0, y1, z1)), "X": ((x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)),
    }
    for s in sides:
        face(corners[s], swatch)


def tube(a, b, radius, sides, swatch, up=Z):
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    s = up.cross(d)
    s = s.normalized() if s.length > 1e-4 else X.copy()
    t = d.cross(s)
    ring = [s * radius * math.cos(i * 2 * math.pi / sides) + t * radius * math.sin(i * 2 * math.pi / sides) for i in range(sides)]
    for i in range(sides):
        p, q = ring[i], ring[(i + 1) % sides]
        face((a + p, a + q, b + q, b + p), swatch)


def truss(a, b):
    """Four chords of 50 mm tube and a zigzag of 25 mm on each side."""
    a, b = Vector(a), Vector(b)
    d, length = (b - a).normalized(), (b - a).length
    s = Z.cross(d)
    s = s.normalized() if s.length > 1e-4 else X.copy()
    t, h = d.cross(s), L.TRUSS / 2
    for cs, ct in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        tube(a + s * cs * h + t * ct * h, b + s * cs * h + t * ct * h, 0.025, 6, "alu")
    bays = round(length / L.TRUSS)
    for side, (c0, c1) in enumerate((((-1, -1), (1, -1)), ((1, -1), (1, 1)), ((1, 1), (-1, 1)), ((-1, 1), (-1, -1)))):
        for i in range(bays):
            p0, p1 = (c0, c1) if (i + side) % 2 else (c1, c0)
            tube(a + d * (length * i / bays) + s * p0[0] * h + t * p0[1] * h, a + d * (length * (i + 1) / bays) + s * p1[0] * h + t * p1[1] * h,
                 0.0125, 4, "alu", up=s if side % 2 == 0 else t)


w, h = L.PICTURE[0] / 2, L.PICTURE[1] / 2
e, depth = L.BORDER, L.DEPTH
# The frame around the opening: no back, as the app draws its picture in the hole.
box(-w - e, -w, 0, depth, -h - e, h + e, "black", "xXyY")
box(w, w + e, 0, depth, -h - e, h + e, "black", "xXyY")
box(-w, w, 0, depth, h, h + e, "black", "yYzZ")
box(-w, w, 0, depth, -h - e, -h, "black", "yYzZ")
ty = L.TRUSS_Y
for side in (-1, 1):
    x = side * L.POST
    truss((x, ty, L.FLOOR + L.PLATE[2]), (x, ty, L.BEAM + L.TRUSS / 2))
    pw, pd, ph = L.PLATE
    box(x - pw / 2, x + pw / 2, ty - pd / 2, ty + pd / 2, L.FLOOR, L.FLOOR + ph, "steel", "xXyYZ")
    # Sandbags on the plate would be too much; straps hold the frame to the upright.
    for z in np.linspace(-h, h, 7):
        tube((side * (w + e), depth / 2, z), (x - side * L.TRUSS / 2, ty - L.TRUSS / 2, z + 0.1), 0.012, 3, "strap")
truss((-L.POST + L.TRUSS / 2, ty, L.BEAM), (L.POST - L.TRUSS / 2, ty, L.BEAM))
for x in np.linspace(-w, w, 9):
    tube((x, depth / 2, h + e), (x, ty - L.TRUSS / 2, L.BEAM - L.TRUSS / 2), 0.012, 3, "strap")

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene


def mesh(name, pts, uvs, mat):
    n = len(pts)
    me = bpy.data.meshes.new(name)
    me.vertices.add(n)
    me.vertices.foreach_set("co", np.array([tuple(p) for p in pts], np.float32).ravel())
    me.loops.add(n)
    me.loops.foreach_set("vertex_index", np.arange(n, dtype=np.int32))
    me.polygons.add(n // 3)
    me.polygons.foreach_set("loop_start", np.arange(0, n, 3, dtype=np.int32))
    me.polygons.foreach_set("loop_total", np.full(n // 3, 3, np.int32))
    me.update(calc_edges=True)
    me.uv_layers.new(name="UVMap").data.foreach_set("uv", np.array(uvs, np.float32).ravel())
    me.materials.append(mat)
    o = bpy.data.objects.new(name, me)
    sc.collection.objects.link(o)
    return o


mat = bpy.data.materials.new("bigscreen")
mat.use_nodes = True
nt = mat.node_tree
b = nt.nodes["Principled BSDF"]


def tex(file, space):
    n = nt.nodes.new("ShaderNodeTexImage")
    n.image = bpy.data.images.load(os.path.join(HERE, "textures", file))
    n.image.colorspace_settings.name = space
    return n


col, orm, nrm = tex("bigscreen_basecolor.png", "sRGB"), tex("bigscreen_orm.png", "Non-Color"), tex("bigscreen_normal.png", "Non-Color")
nt.links.new(col.outputs[0], b.inputs["Base Color"])
sep = nt.nodes.new("ShaderNodeSeparateColor")
nt.links.new(orm.outputs[0], sep.inputs[0])
nt.links.new(sep.outputs["Green"], b.inputs["Roughness"])
nt.links.new(sep.outputs["Blue"], b.inputs["Metallic"])
nm = nt.nodes.new("ShaderNodeNormalMap")
nt.links.new(nrm.outputs[0], nm.inputs["Color"])
nt.links.new(nm.outputs[0], b.inputs["Normal"])
grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
g = nt.nodes.new("ShaderNodeGroup")
g.node_tree = grp
nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])

plain = bpy.data.materials.new("Screen")
plain.use_nodes = True
plain.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.5, 0.5, 0.5, 1)
plain.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
mesh("Bigscreen", PTS, UVS, mat)
quad = [(-w, 0, -h), (w, 0, -h), (w, 0, h), (-w, 0, h)]
mesh("Screen", [Vector(quad[i]) for i in (0, 1, 2, 0, 2, 3)], [((quad[i][0] + w) / (2 * w), (quad[i][2] + h) / (2 * h)) for i in (0, 1, 2, 0, 2, 3)], plain)
print("triangles", len(PTS) // 3)
bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "bigscreen.glb"), export_apply=True, export_tangents=True)
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "bigscreen.blend"))
