"""Build the Amiga 1010. Run through build.sh:
  blender -b --python-exit-code 1 -P build_a1010.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
RECTS, _ = L.pack()
AO_SIZE = L.SIZE // 2
MID = Vector((0, L.D / 2, 0))  # the origin: on the table under the middle
SIDES = (("left", Vector((-1, 0, 0))), ("right", Vector((1, 0, 0))), ("front", Vector((0, -1, 0))), ("back", Vector((0, 1, 0))),
         ("top", Vector((0, 0, 1))), ("under", Vector((0, 0, -1))))
BIAS = {"top": .003, "under": .003, "front": .002, "back": .002, "left": 0, "right": 0}
X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))
HOLE = "hole"


class Part:
    def __init__(s):
        s.bm = bmesh.new()
        s.uv = s.bm.loops.layers.uv.new("UVMap")

    def face(s, pts, chart=None, towards=None):
        """A face of points in mm. Without a chart it takes the side of the case it looks at."""
        q = []
        for p in pts:
            p = Vector(p)
            if all((p - o).length > 1e-6 for o in q):
                q.append(p)
        if len(q) < 3:
            return None
        f = s.bm.faces.new([s.bm.verts.new(p) for p in q])
        f.normal_update()
        if towards is not None and f.normal.dot(towards) < 0:
            f.normal_flip()
            f.normal_update()
        s.paint(f, chart)
        return f

    def paint(s, f, chart=None):
        chart = chart or max(SIDES, key=lambda k: f.normal.dot(k[1]) + BIAS[k[0]])[0]
        r = RECTS[chart]
        for l in f.loops:
            l[s.uv].uv = r.uv(r.P / 2, r.Q / 2) if chart in L.FLATS else r.uv(*L.spot(chart, l.vert.co))

    def box(s, lo, hi, charts, skip=()):
        """charts: one for each of -x +x -y +y -z +z."""
        x0, y0, z0 = lo
        x1, y1, z1 = hi
        c = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
        for k, (idx, n) in enumerate((((0, 1, 3, 2), (-1, 0, 0)), ((4, 5, 7, 6), (1, 0, 0)), ((0, 1, 5, 4), (0, -1, 0)), ((2, 3, 7, 6), (0, 1, 0)),
                                      ((0, 2, 6, 4), (0, 0, -1)), ((1, 3, 7, 5), (0, 0, 1)))):
            if k not in skip:
                s.face([c[i] for i in idx], charts[k], Vector(n))

    def done(s, name, at=(0, 0, 0), merge=True):
        bm = s.bm
        if merge:
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        at = Vector(at)
        me.transform(Matrix.Scale(0.001, 4) @ Matrix.Translation(-at))
        ob = bpy.data.objects.new(name, me)
        ob.location = (at - MID) / 1000
        bpy.context.collection.objects.link(ob)
        return ob


def tube(p, rings, chart=None, towards=None):
    """Join sections of the same number of points; the ends stay open."""
    m = len(rings[0])
    for a, b in zip(rings, rings[1:]):
        c = (sum(a, Vector()) + sum(b, Vector())) / (2 * m)
        for i in range(m):
            j = (i + 1) % m
            q = [a[i], a[j], b[j], b[i]]
            mid = sum(q, Vector()) / 4
            p.face(q, chart, towards or mid - Vector((c.x, mid.y, c.z)))


def arc(cx, cz, r, a0, a1, n):
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), cz + r * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


def rounded(x0, x1, z0, z1, r, y, n=5, rb=None):
    """A rectangle with round corners, counter-clockwise seen from the front; rb for the lower corners."""
    rb = r if rb is None else rb
    pts = (arc(x1 - rb, z0 + rb, rb, -90, 0, n if rb > .01 else 1) + arc(x1 - r, z1 - r, r, 0, 90, n if r > .01 else 1)
           + arc(x0 + r, z1 - r, r, 90, 180, n if r > .01 else 1) + arc(x0 + rb, z0 + rb, rb, 180, 270, n if rb > .01 else 1))
    out = []
    for x, z in pts:
        v = Vector((x, y, z))
        if not out or (v - out[-1]).length > 1e-6:
            out.append(v)
    if (out[0] - out[-1]).length < 1e-6:
        out.pop()
    return out


def holed(p, outline, hole, chart, towards):
    """A flat face with a hole in it."""
    bm = p.bm
    o = [bm.verts.new(q) for q in outline]
    h = [bm.verts.new(q) for q in hole]
    edges = [bm.edges.new((v[i], v[(i + 1) % len(v)])) for v in (o, h) for i in range(len(v))]
    n = 0
    for f in bmesh.ops.triangle_fill(bm, edges=edges, use_beauty=True)["geom"]:
        if isinstance(f, bmesh.types.BMFace):
            f.normal_update()
            if f.normal.dot(towards) < 0:
                f.normal_flip()
                f.normal_update()
            p.paint(f, chart)
            n += 1
    assert n >= len(o) + len(h), "the fill took the hole"


# ---------------------------------------------------------------- the bezel

def inside(b, x, z):
    return b[0] < x < b[1] and b[2] < z < b[3]


def cell(cx, cz):
    """What the face is at a point: (depth or a function of x and z, chart). HOLE is open."""
    col, rec, slot, pk, gr = L.COLUMN, L.RECESS, L.SLOT, L.POCKET, L.GROOVE
    lip = lambda x, z: rec[4] * (z - rec[2]) / (slot[2] - rec[2])
    if inside(L.BUTTON_HOLE, cx, cz):
        return L.BUTTON_HOLE[4], "dark"
    if inside(col, cx, cz):
        if inside(pk, cx, cz):
            if slot[2] < cz < slot[3]:
                return L.MOUTH, HOLE
            if L.POCKET_OPEN[0] < cz < L.POCKET_OPEN[1]:
                return L.MOUTH, "dark"
            return pk[4], "front"
        if slot[2] < cz < slot[3]:
            return L.MOUTH, HOLE
        # Its sides and its top slope in; where the groove and the slot's band run into it they stay open
        around = lip if rec[2] < cz < slot[2] else (lambda x, z: gr[4]) if gr[2] < cz < gr[3] else (lambda x, z: 0.0)
        slope = lambda x, z: col[4] * min(1.0, max(0.0, min(x - col[0], col[1] - x, col[3] - z) / L.COLUMN_CUT))
        return (lambda x, z: max(slope(x, z), around(x, z))), "front"
    if inside(L.LED, cx, cz):
        return L.LED[4], "dark"
    if inside(gr, cx, cz):
        return gr[4], "front"
    if inside(rec, cx, cz):
        if inside(slot, cx, cz):
            return L.MOUTH, HOLE
        if cz < slot[2]:
            return lip, "front"
        return rec[4], "front"
    return 0.0, "front"


def front(p):
    hw, f = L.HW, L.FILLET
    z0, z1 = L.FOOT, L.H
    col, cut = L.COLUMN, L.COLUMN_CUT
    m = f + 5.2
    xs = sorted({-hw + m, hw - m, *L.GROOVE[:2], *L.RECESS[:2], *L.SLOT[:2], *col[:2], col[0] + cut, col[1] - cut, *L.POCKET[:2], *L.BUTTON_HOLE[:2], *L.LED[:2]})
    zs = sorted({z0 + m, z1 - m, *L.GROOVE[2:4], *L.BUTTON_HOLE[2:4], *L.POCKET[2:4], *L.POCKET_OPEN, L.RECESS[2], *L.SLOT[2:4], col[3] - cut, col[3]})
    nx, nz = len(xs) - 1, len(zs) - 1
    cells = {(i, k): cell((xs[i] + xs[i + 1]) / 2, (zs[k] + zs[k + 1]) / 2) for i in range(nx) for k in range(nz)}
    corners = {(xs.index(col[0]), zs.index(col[3] - cut)): 1, (xs.index(col[1] - cut), zs.index(col[3] - cut)): -1}  # the channel's cut corners

    def at(c, x, z):
        d = cells[c][0] if c in cells else 0.0
        return Vector((x, d(x, z) if callable(d) else d, z))

    for (i, k), (d, chart) in cells.items():
        a, b, c, e = (xs[i], zs[k]), (xs[i + 1], zs[k]), (xs[i + 1], zs[k + 1]), (xs[i], zs[k + 1])
        if (i, k) in corners:
            s = corners[(i, k)]
            o, far, t0 = (b, e, 180) if s > 0 else (a, c, 0)
            n = 3
            pts = [(o[0] + cut * math.cos(math.radians(t0 + (90 - t0) * j / n)), o[1] + cut * math.sin(math.radians(t0 + (90 - t0) * j / n))) for j in range(n + 1)]
            for u, v in zip(pts, pts[1:]):  # a round corner: the slope runs from the rim down to the floor's corner
                p.face([Vector((o[0], col[4], o[1])), Vector((u[0], 0, u[1])), Vector((v[0], 0, v[1]))], chart, -Y)
                p.face([Vector((q[0], 0, q[1])) for q in (far, u, v)], "front", -Y)
            continue
        if chart != HOLE:
            p.face([at((i, k), *q) for q in (a, b, c, e)], chart, -Y)
    # Walls where neighbours differ in depth
    def wall(ca, cb, q0, q1, way):
        a0, a1, b0, b1 = at(ca, *q0), at(ca, *q1), at(cb, *q0), at(cb, *q1)
        if abs(a0.y - b0.y) < 1e-6 and abs(a1.y - b1.y) < 1e-6:
            return
        deeper_b = a0.y + a1.y < b0.y + b1.y
        deep = cells[cb if deeper_b else ca][1]
        chart = "dark" if deep in (HOLE, "dark") else "wall"
        p.face([a0, a1, b1, b0], chart, way if deeper_b else -way)

    for i in range(nx):
        for k in range(nz):
            if i + 1 < nx:
                top = (i + 1, k) in corners and corners[(i + 1, k)] > 0 or (i, k) in corners and corners[(i, k)] < 0
                if not top:
                    wall((i, k), (i + 1, k), (xs[i + 1], zs[k]), (xs[i + 1], zs[k + 1]), X)
            if k + 1 < nz:
                if (i, k) not in corners:
                    wall((i, k), (i, k + 1), (xs[i], zs[k + 1]), (xs[i + 1], zs[k + 1]), Z)
    # The slot, from its mouth
    s = L.SLOT
    a = [Vector((x, L.MOUTH, z)) for x, z in ((s[0], s[2]), (s[1], s[2]), (s[1], s[3]), (s[0], s[3]))]
    b = [Vector((v.x, s[4], v.z)) for v in a]
    for i in range(4):
        j = (i + 1) % 4
        q = [a[i], a[j], b[j], b[i]]
        p.face(q, "dark", Vector(((s[0] + s[1]) / 2, 0, (s[2] + s[3]) / 2)) - Vector(((q[0].x + q[1].x) / 2, 0, (q[0].z + q[1].z) / 2)))
    p.face(b, "dark", -Y)
    # The frame about the grid, the rounded edge, the sides and the gap behind
    edge = ([Vector((x, 0, zs[0])) for x in xs] + [Vector((xs[-1], 0, z)) for z in zs[1:]] + [Vector((x, 0, zs[-1])) for x in reversed(xs[:-1])]
            + [Vector((xs[0], 0, z)) for z in reversed(zs[1:-1])])
    ring = lambda i, y: rounded(-hw + i, hw - i, z0 + i, z1 - i, max(L.FACE_R - i, .4), y, 6)
    rings = [ring(f * (1 - math.sin(t)), f * (1 - math.cos(t))) for t in (math.radians(v) for v in (0, 30, 60, 90))]
    holed(p, rings[0], edge, "front", -Y)
    gw, gd = L.GAP
    tube(p, rings + [ring(0, L.BEZEL - gw)])
    tube(p, [ring(0, L.BEZEL - gw), ring(gd, L.BEZEL - gw)], "wall", Y)
    tube(p, [ring(gd, L.BEZEL - gw), ring(gd, L.BEZEL)], "wall")
    tube(p, [ring(gd, L.BEZEL), ring(0, L.BEZEL)], "wall", -Y)


# ---------------------------------------------------------------- the shells

def shell(p, x, z0, z1, y0, y1, top_r, bottom_r, rear_r):
    """A closed box along y, its long edges and its rear end rounded."""
    def sec(y, off):
        return rounded(-x + off, x - off, z0 + (off if bottom_r else 0), z1 - (off if top_r else 0), max(top_r - off, .5) if top_r else 0, y, 5,
                       max(bottom_r - off, .5) if bottom_r else 0)

    rings = [sec(y0, 0), sec(y1 - rear_r, 0)]
    rings += [sec(y1 - rear_r * (1 - math.sin(t)), rear_r * (1 - math.cos(t))) for t in (math.radians(v) for v in (22.5, 45, 67.5, 90))]
    tube(p, rings)
    for f in p.bm.faces:  # where the shells meet nothing is seen, and it would share texels with the top and the underside
        if all(abs(v.co.z - L.SEAM) < 1e-6 for v in f.verts):
            p.paint(f, "wall")
    p.face(rings[0], "wall", -Y)
    p.face(rings[-1], None, Y)


def cutter(boxes, charts):
    p = Part()
    for lo, hi in boxes:
        p.box(lo, hi, charts)
    return p.done("cutter", MID, merge=False)


def cut(ob, tool, least):
    """Cut the tool out of the object, and check that the cut is there."""
    before = len(ob.data.polygons)
    mod = ob.modifiers.new("cut", "BOOLEAN")
    mod.operation, mod.object, mod.solver = "DIFFERENCE", tool, "EXACT"
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier=mod.name)
    bpy.data.objects.remove(tool)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    y = (L.BEZEL - MID.y) / 1000  # the end behind the bezel is open, for the disk
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if all(abs(v.co.y - y) < 1e-7 for v in f.verts)], context="FACES")
    bm.to_mesh(ob.data)
    after = len(ob.data.polygons)
    bm.free()
    print("CUT", ob.name, before, "->", after)
    assert after >= before + least, "the cut failed"


def shells():
    hw = L.HW
    y0 = L.BEZEL
    p = Part()
    shell(p, hw, L.SEAM, L.H, y0, L.D, L.TOP_R, 0, L.REAR_R)
    upper = p.done("upper", MID)
    first, pitch, n, w = L.VENTS
    over, down = L.VENT
    cut(upper, cutter([((first + i * pitch - w / 2, L.D - over, L.H - down), (first + i * pitch + w / 2, L.D + 1, L.H + 1)) for i in range(n)], ("vent",) * 6), n * 6)
    p = Part()
    shell(p, hw - L.STEP, L.FOOT, L.SEAM, y0, L.D - L.STEP, 0, L.BOTTOM_R, L.REAR_R - 1)
    lower = p.done("lower", MID)
    a, b, c, e, deep = L.PORT
    cut(lower, cutter([((a, L.D - L.STEP - deep, c), (b, L.D + 1, e))], ("dark", "dark", "back", "back", "dark", "dark")), 6)
    return [upper, lower]


def extras(p):
    # The feet
    s, c = L.FOOT_SIZE
    h = s / 2
    for x, y in L.FEET:
        o = [(h - c, -h), (h, -h + c), (h, h - c), (h - c, h), (-h + c, h), (-h, h - c), (-h, -h + c), (-h + c, -h)]
        a = [Vector((x + u, y + v, L.FOOT + .2)) for u, v in o]
        b = [Vector((x + u, y + v, 0)) for u, v in o]
        for i in range(8):
            j = (i + 1) % 8
            q = [a[i], a[j], b[j], b[i]]
            p.face(q, "foot", sum(q, Vector()) / 4 - Vector((x, y, L.FOOT / 2)))
        p.face(b, "foot", -Z)
    # The cable's grommet and a stub of the cable
    a, b, c, e, out = L.GROMMET
    y = L.D - L.STEP - .5
    ring = lambda i, yy: rounded(a + i, b - i, c + i, e - i, 1.5, yy, 2)
    rings = [ring(0, y), ring(0, L.D + out - 1), ring(1, L.D + out)]
    tube(p, rings, "grommet")
    cx, cz, r, stub = L.CABLE
    n = 12
    circ = lambda rr, yy: [Vector((cx + rr * math.cos(2 * math.pi * i / n), yy, cz + rr * math.sin(2 * math.pi * i / n))) for i in range(n)]
    holed(p, rings[-1], circ(r + 1.2, L.D + out), "grommet", Y)
    tube(p, [circ(r + 1.2, L.D + out), circ(r + .4, L.D + out + 1.5), circ(r + .4, L.D + out + 3)], "grommet")
    tube(p, [circ(r + .4, L.D + out + 3), circ(r, L.D + out + 3)], "grommet", Y)
    tube(p, [circ(r, L.D + out + 3), circ(r, L.D + out + stub)], "cable")
    p.face(circ(r, L.D + out + stub), "cable", Y)


def button():
    p = Part()
    a, b, c, e = L.BUTTON
    out, deep = L.BUTTON_OUT, L.BUTTON_IN
    ring = lambda i, y: rounded(a + i, b - i, c + i, e - i, 1.2 - i * .5, y, 3)
    rings = [ring(.7, -out), ring(.2, -out + .5), ring(0, -out + 1.0), ring(0, deep)]
    tube(p, rings, "button")
    p.face(rings[0], "button", -Y)
    return p.done("Button_Eject", ((a + b) / 2, -out, (c + e) / 2))


def light():
    p = Part()
    a, b, c, e, _ = L.LED
    y = L.LED_FACE
    g = .12
    p.box((a + g, y, c + g), (b - g, L.LED[4] - .1, e - g), ("led_drive",) * 6, skip=(3,))
    return p.done("Led_Drive", ((a + b) / 2, y, (c + e) / 2))


def smooth(ob, sharp=35):
    me = ob.data
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.set_sharp_from_angle(angle=math.radians(sharp))
    mod = ob.modifiers.new("wn", "WEIGHTED_NORMAL")
    mod.mode, mod.weight, mod.keep_sharp = "FACE_AREA", 100, True
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier=mod.name)


def bake_ao(obs):
    sc = bpy.context.scene
    bpy.ops.object.select_all(action="DESELECT")
    dup = []
    for o in obs:
        d = o.copy()
        d.data = o.data.copy()
        sc.collection.objects.link(d)
        d.select_set(True)
        dup.append(d)
        o.hide_render = True
    others = [o for o in sc.objects if o.type == "MESH" and o not in obs and o not in dup]
    for o in others:
        o.hide_render = True
    bpy.context.view_layer.objects.active = dup[0]
    if len(dup) > 1:
        bpy.ops.object.join()
    j = dup[0]
    img = bpy.data.images.new("ao", AO_SIZE, AO_SIZE, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    j.data.materials.append(mat)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 96
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.03
    sc.render.bake.margin = 4
    bpy.ops.object.bake(type="AO")
    a = np.zeros(AO_SIZE * AO_SIZE * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO_SIZE, AO_SIZE, 4)[..., 0])
    bpy.data.objects.remove(j)
    bpy.data.images.remove(img)
    for o in obs + others:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    p = Part()
    front(p)
    bezel = p.done("Drive", MID)
    p = Part()
    extras(p)
    extra = p.done("extra", MID)
    parts = shells()
    bpy.ops.object.select_all(action="DESELECT")
    for o in (bezel, extra, *parts):
        o.select_set(True)
    bpy.context.view_layer.objects.active = bezel
    bpy.ops.object.join()
    drive = bezel
    obs = [drive, button(), light()]
    for o in obs:
        smooth(o)
    root = bpy.data.objects.new("A1010", None)
    root.empty_display_size = .05
    bpy.context.collection.objects.link(root)
    for o in obs:
        o.parent = root
    for name, y in zip(("Disk_Slot", "Disk"), L.DISK_Y):
        e = bpy.data.objects.new(name, None)
        e.empty_display_type, e.empty_display_size = "ARROWS", .03
        e.location = (Vector((L.DISK_X, y, L.DISK_Z)) - MID) / 1000
        e.parent = root
        bpy.context.collection.objects.link(e)
    bpy.context.view_layer.update()
    print("TRIS", [(o.name, len(o.data.polygons)) for o in obs], sum(len(o.data.polygons) for o in obs))
    bake_ao([drive])
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material(name, glow=None):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(file, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", file), check_existing=True)
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("a1010_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("a1010_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("a1010_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.get("glTF Material Output") or bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    if not grp.interface.items_tree:
        grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    if glow:
        bsdf.inputs["Emission Color"].default_value = (*glow, 1)
        bsdf.inputs["Emission Strength"].default_value = 1.0
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mats = {"Led_Drive": material("A1010_Led_Drive", (.95, .04, .02))}
    plain = material("A1010")
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(mats.get(o.name, plain))
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "a1010.glb"), export_format="GLB", export_tangents=True, export_animations=False,
                              export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "a1010.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
