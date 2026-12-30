"""Build the four media, each to its own .blend and .glb.
  blender -b --python-exit-code 1 -P build_media.py [-- model ...]"""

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
from layout import C, F3, F5, K

DIRS = {"x-": (-1, 0, 0), "x+": (1, 0, 0), "y-": (0, -1, 0), "y+": (0, 1, 0), "z-": (0, 0, -1), "z+": (0, 0, 1)}


def area(loop):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(loop, loop[1:] + loop[:1])) / 2


def arc(cx, cy, r, a0, a1, n):
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), cy + r * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


class Model:
    """The meshes of one model, one a node, in mm."""

    def __init__(s, name):
        s.name, s.rects, s.nodes = name, L.pack(name)[0], {}

    def mesh(s, node):
        if node not in s.nodes:
            bm = bmesh.new()
            s.nodes[node] = (bm, bm.loops.layers.uv.new("UVMap"))
        return s.nodes[node]

    def paint(s, piece, faces):
        """UVs by the side each face looks to."""
        node, lo, parts = L.PIECES[s.name][piece]
        _, uv = s.mesh(node)
        flat = s.rects[piece, "flat"]
        for f in faces:
            f.normal_update()
            f.smooth = True
            k = max(DIRS, key=lambda k: f.normal.dot(DIRS[k]))
            r = s.rects[piece, k] if k in parts else None
            for l in f.loops:
                if r is None:
                    l[uv].uv = flat.uv(flat.P / 2, flat.Q / 2)
                else:
                    i, j = L.AXES[k[0]]
                    l[uv].uv = r.uv(min(max(l.vert.co[i] - lo[2 * i], 0), r.P), min(max(l.vert.co[j] - lo[2 * j], 0), r.Q))

    def face(s, bm, points, toward):
        f = bm.faces.new([bm.verts.new(p) for p in points])
        f.normal_update()
        if f.normal.dot(toward) < 0:
            f.normal_flip()
        return f

    def prism(s, piece, loops, z0, z1, top=True, bottom=True, skip=(), hole_walls=True):
        """An outline and its holes from z0 to z1; `skip` are edges of the outline left without a wall."""
        bm, _ = s.mesh(L.PIECES[s.name][piece][0])
        loops = [l if (area(l) > 0) == (i == 0) else l[::-1] for i, l in enumerate(loops)]
        flat = [p for l in loops for p in l]
        low = [bm.verts.new((x, y, z0)) for x, y in flat]
        high = low if z0 == z1 else [bm.verts.new((x, y, z1)) for x, y in flat]
        faces = []
        tris = tessellate_polygon([[Vector((x, y, 0)) for x, y in l] for l in loops])
        covered = sum(abs(area([flat[i] for i in t])) for t in tris)
        assert abs(covered - sum(area(l) for l in loops)) < 1e-3 * covered, (piece, "the cap is not whole")
        for t in tris:
            t = t if area([flat[i] for i in t]) > 0 else t[::-1]
            if top:
                faces.append(bm.faces.new([high[i] for i in t]))
            if bottom:
                faces.append(bm.faces.new([low[i] for i in reversed(t)]))
        first = 0
        for li, l in enumerate(loops):
            n = len(l)
            for k in range(n if z0 != z1 and (li == 0 or hole_walls) else 0):
                if li == 0 and k in skip:
                    continue
                a, b = first + k, first + (k + 1) % n
                faces.append(bm.faces.new([low[a], low[b], high[b], high[a]]))
            first += n
        s.paint(piece, faces)
        return faces

    def wall(s, piece, p0, p1, z0, z1):
        """Looks to the right of p0 to p1."""
        bm, _ = s.mesh(L.PIECES[s.name][piece][0])
        f = bm.faces.new([bm.verts.new(p) for p in ((*p0, z0), (*p1, z0), (*p1, z1), (*p0, z1))])
        s.paint(piece, [f])

    def label(s, node, loops):
        """A sheet whose UVs fill the square, upright for whoever reads it."""
        x0, x1, y0, y1, z, back = L.LABELS[s.name][node]
        bm, uv = s.mesh(node)
        z += -L.LIFT if back else L.LIFT
        loops = [l if (area(l) > 0) == (i == 0) else l[::-1] for i, l in enumerate(loops)]
        flat = [p for l in loops for p in l]
        verts = [bm.verts.new((x, y, z)) for x, y in flat]
        for t in tessellate_polygon([[Vector((x, y, 0)) for x, y in l] for l in loops]):
            t = t if (area([flat[i] for i in t]) > 0) != back else t[::-1]
            f = bm.faces.new([verts[i] for i in t])
            for l in f.loops:
                u = (l.vert.co.x - x0) / (x1 - x0)
                l[uv].uv = (1 - u if back else u, (l.vert.co.y - y0) / (y1 - y0))


def texture(nt, path, space):
    nd = nt.nodes.new("ShaderNodeTexImage")
    nd.image = bpy.data.images.load(path)
    nd.image.colorspace_settings.name = space
    return nd


def material(model):
    mat = bpy.data.materials.new(model)
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    tex = lambda kind, space: texture(nt, os.path.join(HERE, "textures", f"{model}_{kind}.png"), space)
    nt.links.new(tex("basecolor", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(tex("orm", "Non-Color").outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("normal", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def label_material(model, node):
    mat = bpy.data.materials.new(f"{model}_{node.lower()}")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    nt.links.new(texture(nt, os.path.join(HERE, "textures", f"{model}_{node.lower()}.png"), "sRGB").outputs[0], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.75
    return mat


def glass():
    mat = bpy.data.materials.new("glass")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.85, 0.88, 0.9, 1)
    bsdf.inputs["Roughness"].default_value = 0.08
    bsdf.inputs["Alpha"].default_value = 0.25
    mat.surface_render_method = "BLENDED"
    return mat


# ---------------------------------------------------------------- the models

def cassette(m):
    edge = L.rrect(-C.X, C.X, -C.Y, C.Y, 2.0)
    n = len(edge)
    notch = [(-C.BULGE_EDGE, -C.Y), (-C.BULGE_IN, C.BULGE_Y), (C.BULGE_IN, C.BULGE_Y), (C.BULGE_EDGE, -C.Y)]
    hubs = [L.circle(sx * C.HUB[0], C.HUB[1], C.HUB_HOLE, 24) for sx in (-1, 1)]
    w = C.WINDOW
    window = [(w[0], w[2]), (w[1], w[2]), (w[1], w[3]), (w[0], w[3])]
    m.prism("body", [edge + notch, *hubs, window], C.Z0, C.Z1, skip=(n, n + 1, n + 2))
    holes = [L.circle(sx * x, y, r, 12) for sx in (-1, 1) for x, y, r in C.HOLES]
    bulge = [notch[0], notch[3], notch[2], notch[1]]
    m.prism("bulge", [bulge, *holes], 0, C.T, skip=(1, 2, 3))
    for a, b in ((notch[3], notch[2]), (notch[2], notch[1]), (notch[1], notch[0])):
        m.wall("bulge", a, b, 0, C.Z0)
        m.wall("bulge", a, b, C.Z1, C.T)

    for sx, pack in zip((-1, 1), C.PACKS):
        x, y = sx * C.HUB[0], C.HUB[1]
        teeth = [(x + r * math.cos(i * math.pi / 6), y + r * math.sin(i * math.pi / 6)) for i in range(12) for r in ((C.HUB_IN, C.TEETH)[i % 2],)]
        m.prism("hub", [L.circle(x, y, C.HUB_OUT, 24), teeth], 2.9, 9.1)
        m.prism("pack", [L.circle(x, y, pack, 32), L.circle(x, y, C.HUB_OUT, 24)], *C.TAPE, hole_walls=False)
    rx, ry, rr = C.ROLLER
    for sx in (-1, 1):
        m.prism("roller", [L.circle(sx * rx, ry, rr, 12)], 3.0, 9.0)
    run = [(-C.HUB[0] - C.PACKS[0], C.HUB[1]), (-rx - rr, ry), (-rx, ry - rr), (rx, ry - rr), (rx + rr, ry), (C.HUB[0] + C.PACKS[1], C.HUB[1])]
    for a, b in zip(run, run[1:]):
        d = (Vector(b) - Vector(a)).normalized() * 0.12
        side = Vector((-d.y, d.x))
        quad = [tuple(Vector(a) + side), tuple(Vector(b) + side), tuple(Vector(b) - side), tuple(Vector(a) - side)]
        m.prism("pack", [quad], *C.TAPE)
    m.prism("pad", [[(-2.5, ry - rr + 0.3), (2.5, ry - rr + 0.3), (2.5, ry - rr + 1.8), (-2.5, ry - rr + 1.8)]], 4.3, 7.7)
    for x, y in C.SCREWS:
        m.prism("screw", [L.circle(x, y, C.SCREW_R, 8)], C.Z1 + L.LIFT, C.Z1 + L.LIFT, bottom=False)
    m.prism("screw", [L.circle(*C.SCREW_MID, C.SCREW_R, 8)], C.T + L.LIFT, C.T + L.LIFT, bottom=False)

    bm, _ = m.mesh("Window")
    for z, toward in ((C.Z1 - 0.4, (0, 0, 1)), (C.Z0 + 0.4, (0, 0, -1))):
        m.face(bm, [(x, y, z) for x, y in window], Vector(toward))
    l = C.LABEL
    sheet = [(l[0], l[2]), (l[1], l[2]), (l[1], l[3]), (l[0], l[3])]
    for node in ("Label", "Label_B"):
        m.label(node, [sheet, L.stadium(*C.LABEL_HOLE)])


def floppy525(m):
    x, r = F5.X, 1.0
    cut, y0, y1 = F5.NOTCH
    edge = [(-x + r, -x)]
    for cx in (-F5.RELIEF[0], F5.RELIEF[0]):
        edge += arc(cx, -x, F5.RELIEF[1], 180, 0, 4)
    edge += arc(x - r, -x + r, r, -90, 0, 2) + [(x, y0), (cut, y0), (cut, y1), (x, y1)]
    edge += arc(x - r, x - r, r, 0, 90, 2) + arc(-x + r, x - r, r, 90, 180, 2) + arc(-x + r, -x + r, r, 180, 270, 2)[:-1]
    holes = [L.circle(0, 0, F5.HUB, 32), L.stadium(*F5.SLOT), L.circle(*F5.INDEX, 12)]
    m.prism("jacket", [edge, *holes], 0, F5.T)
    for z, top in zip(F5.DISK_Z, (False, True)):
        m.prism("disk", [L.circle(0, 0, F5.DISK, 32), L.circle(0, 0, F5.DISK_HOLE, 32)], z, z, top=top, bottom=not top)
    l = F5.LABEL
    m.label("Label", [[(l[0], l[2]), (l[1], l[2]), (l[1], l[3]), (l[0], l[3])]])


def floppy35(m):
    x, y, r = F3.X, F3.Y, 1.5
    edge = arc(x - r, -y + r, r, -90, 0, 3) + [(x, y - F3.CUT), (x - F3.CUT, y)]
    edge += arc(-x + r, y - r, r, 90, 180, 3) + arc(-x + r, -y + r, r, 180, 270, 3)
    rect = lambda b: [(b[0], b[2]), (b[1], b[2]), (b[1], b[3]), (b[0], b[3])]
    m.prism("shell", [edge, rect(F3.PROTECT)], 0, F3.T)
    s = F3.SHUTTER
    m.prism("shutter", [rect(s), rect(F3.SHUTTER_WINDOW)], s[4], s[5])
    m.prism("hub", [L.circle(*F3.HUB, F3.HUB_R, 24)], -0.03, -0.03, top=False)
    m.label("Label", [rect(F3.LABEL)])


def cartridge(m):
    """Rings across it from the open end to the far one, where the corners and the two long edges are round."""
    def ring(y):
        near, far = y + K.Y, K.Y - y
        hw, lift = K.X, 0.0
        for d in (near, far):
            if d < K.ROUND:
                hw = K.X - K.ROUND + math.sqrt(max(0.0, K.ROUND ** 2 - (K.ROUND - d) ** 2))
        if far < K.END:
            lift = K.END - math.sqrt(max(0.0, K.END ** 2 - (K.END - far) ** 2))
        return [(-hw, y, lift), (hw, y, lift), (hw, y, K.T - lift), (-hw, y, K.T - lift)]

    steps = lambda r, n: [r * (1 - math.cos(math.radians(90 * i / n))) for i in range(n + 1)]
    ys = sorted({round(-K.Y + d, 4) for d in steps(K.ROUND, 3)} | {round(K.Y - d, 4) for d in steps(K.ROUND, 3) + steps(K.END, 5)})
    bm, _ = m.mesh("Shell")
    middle = Vector((0, 0, K.T / 2))
    rings = [[bm.verts.new(p) for p in ring(y)] for y in ys]
    faces = []
    for a, b in zip(rings, rings[1:]):
        for i in range(4):
            f = bm.faces.new([a[i], a[(i + 1) % 4], b[(i + 1) % 4], b[i]])
            f.normal_update()
            out = f.calc_center_median() - middle
            out.y = 0
            if f.normal.dot(out) < 0:
                f.normal_flip()
            faces.append(f)
    faces.append(m.face(bm, [v.co for v in rings[-1]], Vector((0, 1, 0))))
    mx, z0, z1, deep = K.MOUTH
    outer = [v.co.copy() for v in rings[0]]
    inner = [Vector((-mx, -K.Y, z0)), Vector((mx, -K.Y, z0)), Vector((mx, -K.Y, z1)), Vector((-mx, -K.Y, z1))]
    for i in range(4):
        j = (i + 1) % 4
        faces.append(m.face(bm, [outer[i], outer[j], inner[j], inner[i]], Vector((0, -1, 0))))
    m.paint("shell", faces)
    back = [p + Vector((0, deep, 0)) for p in inner]
    centre = Vector((0, -K.Y + deep / 2, (z0 + z1) / 2))
    mouth = [m.face(bm, back, Vector((0, -1, 0)))]
    for i in range(4):
        j = (i + 1) % 4
        mouth.append(m.face(bm, [inner[i], inner[j], back[j], back[i]], centre - (inner[i] + inner[j] + back[i] + back[j]) / 4))
    m.paint("mouth", mouth)
    p = K.PCB
    m.prism("pcb", [[(p[0], p[2]), (p[1], p[2]), (p[1], p[3]), (p[0], p[3])]], p[4], p[5])
    m.label("Label", [L.rrect(*K.LABEL, K.LABEL_R)])


BUILD = {"cassette": cassette, "floppy525": floppy525, "floppy35": floppy35, "cartridge": cartridge}


def build(name):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    m = Model(name)
    BUILD[name](m)
    root = bpy.data.objects.new(L.ROOTS[name], None)
    bpy.context.collection.objects.link(root)
    main, total = material(name), 0
    for node, (bm, _) in m.nodes.items():
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        me = bpy.data.meshes.new(node)
        bm.to_mesh(me)
        bm.free()
        me.transform(Matrix.Scale(0.001, 4))
        me.set_sharp_from_angle(angle=math.radians(35))
        me.materials.append(label_material(name, node) if node in L.LABELS[name] else glass() if node == "Window" else main)
        o = bpy.data.objects.new(node, me)
        o.parent = root
        bpy.context.collection.objects.link(o)
        total += len(me.polygons)
        print("TRIS", name, node, len(me.polygons))
    print("TRIS", name, total)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, name + ".glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, name + ".blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


for name in (sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []) or BUILD:
    build(name)
