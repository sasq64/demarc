"""Build the magazine holder. Run through build.sh:
  blender -b --python-exit-code 1 -P build_magholder.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.geometry import tessellate_polygon

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
RECTS, _ = L.pack()
NAME = "magholder"
X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))


class Part:
    def __init__(s):
        s.bm = bmesh.new()
        s.uv = s.bm.loops.layers.uv.new("UVMap")

    def face(s, pts, chart, towards):
        f = s.bm.faces.new([s.bm.verts.new(p) for p in pts])
        f.normal_update()
        if f.normal.dot(towards) < 0:
            f.normal_flip()
        for l in f.loops:
            if chart in L.FLATS:
                l[s.uv].uv = RECTS[chart].uv(L.FLAT_CHART[0] / 2, L.FLAT_CHART[1] / 2)
            else:
                l[s.uv].uv = RECTS[chart].uv(*L.spot(chart, l.vert.co))
        return f

    def done(s, name):
        bm = s.bm
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        me.transform(Matrix.Scale(0.001, 4))
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        me.set_sharp_from_angle(angle=math.radians(40))
        ob = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(ob)
        return ob


def side(sign):
    return lambda u, v, d: (sign * (L.HW - d * L.T), u - L.HD, v)


def low_end(u, v, d):
    return (u - L.HW, L.HD - d * L.T, v)


def wall(p, panel, to3d, out, charts, holes):
    """A wall of two sheets, T apart. With `holes` the slots are open and lined; without, the wall is its outline."""
    solids, slots, rims = panel
    if not holes:
        us = sorted({u for a, b in rims for u, _ in (a, b)})
        top = dict(q for r in rims for q in r)
        kinks = [u for i, u in enumerate(us) if 0 < i < len(us) - 1 and
                 abs((top[u] - top[us[i - 1]]) * (us[i + 1] - u) - (top[us[i + 1]] - top[u]) * (u - us[i - 1])) > 1e-6]
        ends = [us[0]] + kinks + [us[-1]]
        solids = [[(us[0], 0.0), (us[-1], 0.0)] + [(u, top[u]) for u in reversed(ends)]]
        rims = [((a, top[a]), (b, top[b])) for a, b in zip(ends, ends[1:])]
        slots = []
    for poly in solids:
        for d, chart, n in ((0, charts[0], out), (1, charts[1], -out)):
            p.face([to3d(u, v, d) for u, v in poly], chart, n)
    for a, b in rims:
        p.face([to3d(*a, 0), to3d(*b, 0), to3d(*b, 1), to3d(*a, 1)], "plastic", Z)
    for u0, u1, v0, tl, tr in slots:
        q = [(u0, v0), (u1, v0), (u1, tr), (u0, tl)]
        mid = sum((Vector(to3d(*c, .5)) for c in q), Vector()) / 4
        for a, b in zip(q, q[1:] + q[:1]):
            f = [to3d(*a, 0), to3d(*b, 0), to3d(*b, 1), to3d(*a, 1)]
            p.face(f, "reveal", mid - sum((Vector(c) for c in f), Vector()) / 4)


def holed(p, y, chart, towards):
    """The tall end's sheet with the finger hole."""
    hx, hz, r = L.HOLE
    loops = [[(-L.HW, 0), (L.HW, 0), (L.HW, L.H), (-L.HW, L.H)],
             [(hx + r * math.cos(a), hz + r * math.sin(a)) for a in (-2 * math.pi * i / L.HOLE_SEG for i in range(L.HOLE_SEG))]]
    flat = [c for l in loops for c in l]
    for t in tessellate_polygon([[Vector((x, z, 0)) for x, z in l] for l in loops]):
        p.face([(flat[i][0], y, flat[i][1]) for i in t], chart, towards)
    return loops[1]


def shell():
    p = Part()
    for sign in (-1, 1):
        wall(p, L.side_panel(), side(sign), X * sign, ("plastic", "in_side"), True)
    wall(p, L.low_panel(), low_end, Y, ("plastic", "in_low"), True)
    y0, y1 = -L.HD, -L.HD + L.T
    ring = holed(p, y0, "plastic", -Y)
    holed(p, y1, "in_tall", Y)
    for (xa, za), (xb, zb) in zip(ring, ring[1:] + ring[:1]):
        f = [(xa, y0, za), (xb, y0, zb), (xb, y1, zb), (xa, y1, za)]
        p.face(f, "reveal", Vector((L.HOLE[0], 0, L.HOLE[1])) - Vector((xa + xb, 0, za + zb)) / 2)
    floor_and_top(p)
    return p.done("Shell")


def floor_and_top(p):
    y0, y1 = -L.HD, -L.HD + L.T
    p.face([(-L.HW, y0, L.H), (L.HW, y0, L.H), (L.HW, y1, L.H), (-L.HW, y1, L.H)], "plastic", Z)
    p.face([(-L.HW, -L.HD, 0), (L.HW, -L.HD, 0), (L.HW, L.HD, 0), (-L.HW, L.HD, 0)], "plastic", -Z)
    p.face([(-L.HW, -L.HD, L.T), (L.HW, -L.HD, L.T), (L.HW, L.HD, L.T), (-L.HW, L.HD, L.T)], "floor", Z)


def far():
    p = Part()
    for sign in (-1, 1):
        wall(p, L.side_panel(), side(sign), X * sign, ("side", "far_in_side"), False)
    wall(p, L.low_panel(), low_end, Y, ("low", "far_in_low"), False)
    for y, chart, n in ((-L.HD, "tall", -Y), (-L.HD + L.T, "in_tall", Y)):
        p.face([(-L.HW, y, 0), (L.HW, y, 0), (L.HW, y, L.H), (-L.HW, y, L.H)], chart, n)
    floor_and_top(p)
    return p.done("Shell_Far")


def label():
    x0, x1, z0, z1 = L.LABEL
    y = (-L.HD - L.LIFT) / 1000
    me = bpy.data.meshes.new("Label")
    me.from_pydata([(x0 / 1000, y, z0 / 1000), (x1 / 1000, y, z0 / 1000), (x1 / 1000, y, z1 / 1000), (x0 / 1000, y, z1 / 1000)], [], [(0, 1, 2), (0, 2, 3)])
    layer = me.uv_layers.new(name="UVMap")
    for l, uv in zip(layer.data, ((0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1))):
        l.uv = uv
    me.update()
    ob = bpy.data.objects.new("Label", me)
    bpy.context.collection.objects.link(ob)
    return ob


def standin():
    """CAPACITY boxes of K triangles, in the magazines' order: front cover, spine, top, fore-edge, back cover."""
    hx, hy, t = L.MAG[0] / 2, L.MAG[1] / 2, L.MAG[2]
    verts, tris, uvs = [], [], []
    pages = RECTS["pages"]
    for i in range(L.CAPACITY):
        front, back, spine = RECTS[f"cover{L.cover(i)}"], RECTS[f"cover{L.cover(i, True)}"], RECTS[f"spine{i}"]
        quads = (  # own coordinates, counter-clockwise seen from outside; and each corner's uv
            ([(-hx, -hy, t), (hx, -hy, t), (hx, hy, t), (-hx, hy, t)], lambda x, y, z: front.uv(x + hx, y + hy)),
            ([(-hx, hy, 0), (-hx, -hy, 0), (-hx, -hy, t), (-hx, hy, t)], lambda x, y, z: spine.uv(z, y + hy)),
            ([(hx, hy, 0), (-hx, hy, 0), (-hx, hy, t), (hx, hy, t)], lambda x, y, z: pages.uv(z, x + hx)),
            ([(hx, -hy, 0), (hx, hy, 0), (hx, hy, t), (hx, -hy, t)], lambda x, y, z: pages.uv(z, y + hy)),
            ([(hx, -hy, 0), (-hx, -hy, 0), (-hx, hy, 0), (hx, hy, 0)], lambda x, y, z: back.uv(hx - x, y + hy)),
        )
        for q, uv in quads:
            n = len(verts)
            verts += [Vector(L.mag_point(i, *c)) / 1000 for c in q]
            tris += [(n, n + 1, n + 2), (n, n + 2, n + 3)]
            uvs += [uv(*q[k]) for k in (0, 1, 2, 0, 2, 3)]
    me = bpy.data.meshes.new("Standin")
    me.from_pydata(verts, [], tris)
    layer = me.uv_layers.new(name="UVMap")
    for l, uv in zip(layer.data, uvs):
        l.uv = uv
    me.update()
    ob = bpy.data.objects.new("Standin", me)
    bpy.context.collection.objects.link(ob)
    return ob


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    obs = [shell(), far(), standin(), label()]
    root = bpy.data.objects.new("MagHolder", None)
    root.empty_display_size = .05
    bpy.context.collection.objects.link(root)
    slot = bpy.data.materials.new("slot0")
    for o in obs:
        o.parent = root
        o.data.materials.append(slot)
    turn = Matrix([L.MAG_X, L.MAG_Y, L.MAG_Z]).transposed().to_quaternion()
    for name, i in (("Slot_First", 0), ("Slot_Last", L.CAPACITY - 1)):
        e = bpy.data.objects.new(name, None)
        e.empty_display_type, e.empty_display_size = "ARROWS", .03
        e.location = Vector(L.slot(i)) / 1000
        e.rotation_mode = "QUATERNION"
        e.rotation_quaternion = turn
        e.parent = root
        bpy.context.collection.objects.link(e)
    bpy.context.view_layer.update()
    print("TRIS", [(o.name, len(o.data.polygons)) for o in obs])
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def texture(nt, file, cs):
    nd = nt.nodes.new("ShaderNodeTexImage")
    nd.image = bpy.data.images.load(os.path.join(HERE, "textures", file), check_existing=True)
    nd.image.colorspace_settings.name = cs
    return nd


def material():
    mat = bpy.data.materials.new(NAME)
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    nt.links.new(texture(nt, NAME + "_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = texture(nt, NAME + "_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(texture(nt, NAME + "_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    mat.use_backface_culling = True
    return mat


def label_material():
    mat = bpy.data.materials.new(NAME + "_label")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    nt.links.new(texture(nt, NAME + "_label.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.75
    mat.use_backface_culling = True
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    plain, paper = material(), label_material()
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials[0] = paper if o.name == "Label" else plain
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, NAME + ".glb"), export_format="GLB", export_tangents=True, export_animations=False,
                              export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, NAME + ".blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
