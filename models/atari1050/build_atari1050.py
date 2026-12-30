"""Build the Atari 1050. Run through build.sh:
  blender -b --python-exit-code 1 -P build_atari1050.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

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


class Part:
    def __init__(s):
        s.bm = bmesh.new()
        s.uv = s.bm.loops.layers.uv.new("UVMap")

    def face(s, pts, chart=None, towards=None):
        """A face of points in mm. Without a chart it takes the side of the case it looks at."""
        f = s.bm.faces.new([s.bm.verts.new(p) for p in pts])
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

    def lathe(s, at, out, profile, seg, charts, cap):
        """Turn (radius, how far out) about the axis `out` through `at`; the last ring is closed by a cap."""
        at, out = Vector(at), Vector(out)
        u = out.orthogonal().normalized()
        v = out.cross(u)
        ring = lambda r, h: [at + out * h + (u * math.cos(a) + v * math.sin(a)) * r for a in (2 * math.pi * i / seg for i in range(seg))]
        rings = [ring(*p) for p in profile]
        for k in range(len(rings) - 1):
            for i in range(seg):
                j = (i + 1) % seg
                q = [rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i]]
                mid = sum(q, Vector()) / 4
                s.face(q, charts[k], mid - (at + out * out.dot(mid - at)) + out * .5)
        s.face(rings[-1], cap, out)

    def box(s, lo, hi, charts, skip=()):
        """charts: one for each of -x +x -y +y -z +z."""
        x0, y0, z0 = lo
        x1, y1, z1 = hi
        c = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
        for k, (idx, n) in enumerate((((0, 1, 3, 2), (-1, 0, 0)), ((4, 5, 7, 6), (1, 0, 0)), ((0, 1, 5, 4), (0, -1, 0)), ((2, 3, 7, 6), (0, 1, 0)),
                                      ((0, 2, 6, 4), (0, 0, -1)), ((1, 3, 7, 5), (0, 0, 1)))):
            if k not in skip:
                s.face([c[i] for i in idx], charts[k], Vector(n))

    def done(s, name, at=(0, 0, 0), sharp=40, merge=True):
        bm = s.bm
        if merge:
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        at = Vector(at)
        me.transform(Matrix.Scale(0.001, 4) @ Matrix.Translation(-at))
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        me.set_sharp_from_angle(angle=math.radians(sharp))
        ob = bpy.data.objects.new(name, me)
        ob.location = (at - MID) / 1000
        bpy.context.collection.objects.link(ob)
        return ob


# ---------------------------------------------------------------- the case

X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))


def tube(p, rings, chart=None, skip=()):
    """Join sections of the same number of points; the ends stay open."""
    m = len(rings[0])
    for a, b in zip(rings, rings[1:]):
        c = (sum(a, Vector()) + sum(b, Vector())) / (2 * m)
        for i in range(m):
            j = (i + 1) % m
            if i in skip:
                continue
            q = []
            for v in (a[i], a[j], b[j], b[i]):
                if not q or (v - q[-1]).length > 1e-6:
                    q.append(v)
            if len(q) > 1 and (q[0] - q[-1]).length < 1e-6:
                q.pop()
            if len(q) < 3:
                continue
            mid = sum(q, Vector()) / len(q)
            p.face(q, chart(q) if callable(chart) else chart, mid - Vector((c.x, mid.y, c.z)))


def rect(x0, x1, z0, z1, y):
    return [Vector((x0, y, z0)), Vector((x1, y, z0)), Vector((x1, y, z1)), Vector((x0, y, z1))]


def funnel(p, a, b, chart, towards):
    """Four faces from one rectangle to another, seen from `towards`."""
    for i in range(4):
        j = (i + 1) % 4
        p.face([a[i], a[j], b[j], b[i]], chart, towards)


def holed(p, outline, hole, chart, towards):
    """A flat face with a hole in it."""
    bm = p.bm
    o = [bm.verts.new(q) for q in outline]
    h = [bm.verts.new(q) for q in hole]
    edges = [bm.edges.new((v[i], v[(i + 1) % len(v)])) for v in (o, h) for i in range(len(v))]
    for f in bmesh.ops.triangle_fill(bm, edges=edges, use_beauty=True)["geom"]:
        if isinstance(f, bmesh.types.BMFace):
            f.normal_update()
            if f.normal.dot(towards) < 0:
                f.normal_flip()
                f.normal_update()
            p.paint(f, chart)


def comb(p, pt, out, along, u0, u1, slots, down):
    """The cut edge between the top and a side from u0 to u1, with slots (from, to) cut through it.
    pt(u, in, down) is a point that far in from the side's face and below the top."""
    c, over = L.CHAMFER_TOP, L.VENT[0]
    cuts = [u0] + [v for s in slots for v in s] + [u1]
    for k in range(len(cuts) - 1):
        a, b = cuts[k], cuts[k + 1]
        if b - a < 1e-6:
            continue
        if k % 2 == 0:  # a tooth
            p.face([pt(a, over, 0), pt(b, over, 0), pt(b, c, 0), pt(a, c, 0)], None, Z)
            p.face([pt(a, c, 0), pt(b, c, 0), pt(b, 0, c), pt(a, 0, c)], None, Z + out)
            p.face([pt(a, 0, c), pt(b, 0, c), pt(b, 0, down), pt(a, 0, down)], None, out)
        else:
            p.face([pt(a, over, 0), pt(b, over, 0), pt(b, over, down), pt(a, over, down)], "vent", out)
            p.face([pt(a, over, down), pt(b, over, down), pt(b, 0, down), pt(a, 0, down)], "vent", Z)
            for u, way in ((a, along), (b, -along)):
                p.face([pt(u, over, 0), pt(u, c, 0), pt(u, 0, c), pt(u, 0, down), pt(u, over, down)], "case", way)


def case(p):
    c, (over, down) = L.CHAMFER_TOP, L.VENT
    hw, y0, y1, H = L.HW, L.BAND_D, L.D, L.H
    first, pitch, n, w = L.VENTS
    side_slots = [(first + i * pitch - w / 2, first + i * pitch + w / 2) for i in range(n)]
    first, pitch, n, w, bz = L.BACK_VENTS
    back_slots = [(-hw + first + i * pitch - w / 2, -hw + first + i * pitch + w / 2) for i in range(n)]
    # The top, and its edges with their slots
    p.face([(-hw + over, y0, H), (hw - over, y0, H), (hw - over, y1 - over, H), (-hw + over, y1 - over, H)], None, Z)
    for sx in (1, -1):
        comb(p, lambda u, i, d: Vector((sx * (hw - i), u, H - d)), X * sx, Y, y0, y1 - over, side_slots, down)
        # The corner at the back
        a, b = hw - over, hw - c
        q = lambda x, y, z: Vector((sx * x, y, z))
        p.face([q(a, y1 - over, H), q(b, y1 - over, H), q(b, y1 - c, H), q(a, y1 - c, H)], None, Z)
        p.face([q(b, y1 - over, H), q(hw, y1 - over, H - c), q(hw, y1 - c, H - c), q(b, y1 - c, H)], None, Z + X * sx)
        p.face([q(a, y1 - c, H), q(b, y1 - c, H), q(b, y1, H - c), q(a, y1, H - c)], None, Z + Y)
        p.face([q(b, y1 - c, H), q(hw, y1 - c, H - c), q(b, y1, H - c)], None, Z + Y + X * sx)
        p.face([q(hw, y1 - c, H - c), q(hw, y1, H - c), q(b, y1, H - c)], None, Z)
        p.face([q(hw, y1 - over, H - c), q(hw, y1, H - c), q(hw, y1, H - down), q(hw, y1 - over, H - down)], None, X * sx)
        p.face([q(a, y1, H - c), q(hw, y1, H - c), q(hw, y1, bz), q(a, y1, bz)], None, Y)
        # The upper shell's side, and the ledge over the lower
        p.face([q(hw, y0, L.SEAM), q(hw, y1, L.SEAM), q(hw, y1, H - down), q(hw, y0, H - down)], None, X * sx)
        p.face([q(hw - L.STEP, y0, L.SEAM), q(hw, y0, L.SEAM), q(hw, y1, L.SEAM), q(hw - L.STEP, y1 - L.STEP, L.SEAM)], "vent", -Z)
    comb(p, lambda u, i, d: Vector((u, y1 - i, H - d)), Y, X, -hw + over, hw - over, back_slots, H - bz)
    p.face([(-hw, y1, L.SEAM), (hw, y1, L.SEAM), (hw, y1, bz), (-hw, y1, bz)], None, Y)
    p.face([(-hw + L.STEP, y1 - L.STEP, L.SEAM), (hw - L.STEP, y1 - L.STEP, L.SEAM), (hw, y1, L.SEAM), (-hw, y1, L.SEAM)], "vent", -Z)
    # The lower shell, cut along the bottom and at the back, and the recess for the sockets
    lw, b = hw - L.STEP, L.CHAMFER_BOTTOM
    sec = [(lw - b, L.FOOT), (lw, L.FOOT + b), (lw, L.SEAM), (-lw, L.SEAM), (-lw, L.FOOT + b), (-lw + b, L.FOOT)]
    cut = L.BACK_CHAMFER
    ya, yb = y1 - L.STEP - cut, y1 - L.STEP
    rings = [[Vector((x, y, z)) for x, z in sec] for y in (y0, ya)]
    rings.append([Vector((x - (cut if z == L.FOOT else 0) * (-1 if x > 0 else 1), yb, max(z, L.FOOT + cut))) for x, z in sec])
    tube(p, rings, skip=(2,))
    r0, r1, r2, r3 = L.RECESS
    side, edge, deep = L.RECESS_IN
    mouth = rect(hw - r1, hw - r0, r2, r3, yb)  # wound as the outline, or the fill takes the hole
    floor = rect(hw - r1 + side, hw - r0 - side, r2 + edge, r3 - edge, yb - deep)
    out = rings[-1]
    holed(p, out, mouth, "back", Y)
    funnel(p, mouth, floor, "back", Y)
    p.face(floor, "back", Y)


def panel(p, dish):
    """The brown front and the band: a frame about the face, with the bezel sunk into it."""
    c, bev = L.CHAMFER_TOP, L.PANEL_BEVEL
    hw, z0, H = L.HW, L.PANEL_Z, L.H
    def sec(step):
        """The panel's section, with the lower shell's step in its sides."""
        r = [(hw - step, z0), (hw - step, L.SEAM), (hw, L.SEAM), (hw, H - c), (hw - c, H)]
        return r + [(-x, z) for x, z in reversed(r)]

    x0, x1, _, z1 = L.FACE
    r = [(x1, z0), (x1, L.SEAM), (x1, L.SEAM), (x1, z1 - 4), (x1 - 4, z1)]
    face = [Vector((x, 0, z)) for x, z in r + [(-x, z) for x, z in reversed(r)]]
    rings = [face] + [[Vector((x, y, z)) for x, z in sec(s)] for y, s in ((bev, 0), (L.PANEL_D, L.STEP), (L.BAND_D, L.STEP))]
    tube(p, rings[:3])

    def band(q):
        z = sum(v.z for v in q) / len(q)
        if all(abs(v.z - L.SEAM) < 1e-6 for v in q):
            return "vent"
        return "band" if z > H - .1 else "silver" if z > H - c - .1 else None

    tube(p, rings[2:], band)
    # Under its ledge the panel slopes back to the table
    lo = [(hw - 10, L.FOOT), (hw - 3, L.FOOT + 7), (hw - 1, z0), (-hw + 1, z0), (-hw + 3, L.FOOT + 7), (-hw + 10, L.FOOT)]
    c0 = [Vector((x, 3 + (z0 - z) * .5, z)) for x, z in lo]
    c1 = [Vector((x, L.BAND_D, z)) for x, z in lo]
    cm = [Vector((x, L.PANEL_D, z)) for x, z in lo]  # under it the brown ends straight
    tube(p, [c0, cm, c1], skip=(0, 2, 4, 5))
    tube(p, [c0, cm], "brown", skip=(1, 2, 3))
    tube(p, [cm, c1], "case", skip=(1, 2, 3))
    p.face(c0, "brown", -Y)
    # The face, the sloping lip, the bezel with the groove, and the slot
    a, b, e, f, deep = L.INSET
    lip = rect(a - L.LIP, b + L.LIP, e - L.LIP, f + L.LIP, 0)
    inset = rect(a, b, e, f, deep)
    holed(p, face[:1] + face[3:7] + face[9:], lip, "front", -Y)
    funnel(p, lip, inset, "brown", -Y)
    g, s = L.GROOVE, L.SLOT
    gd = deep + g[4]
    slot = rect(*s[:4], gd)
    cx, cz, rx, rz, dd = L.DIMPLE
    depth = lambda x, z: dd * max(0, 1 - ((x - cx) / rx) ** 2 - ((z - cz) / rz) ** 2)
    n, rims = 10, []
    for up in (False, True):
        zc, sz = (g[3], s[3]) if up else (g[2], s[2])
        t = math.asin((zc - cz) / rz)
        a0 = math.pi - t if up else -math.pi - t
        rim = [Vector((cx + rx * math.cos(a), deep, cz + rz * math.sin(a))) for a in (a0 + (t - a0) * i / n for i in range(n + 1))]
        chord = [Vector((x, deep + depth(x, zc), zc)) for x in (rim[0].x + (rim[-1].x - rim[0].x) * i / n for i in range(n + 1))]
        mid = [Vector((m.x, deep + depth(m.x, m.z), m.z)) for m in ((r + c) / 2 for r, c in zip(rim, chord))]
        edge = [Vector((c.x, gd, sz)) for c in chord]
        for i in range(n):
            for u, v in ((rim, mid), (mid, chord)):
                q = []
                for w in (u[i], u[i + 1], v[i + 1], v[i]):
                    if all((w - o).length > 1e-6 for o in q):
                        q.append(w)
                if len(q) > 2:
                    dish.face(q, "dimple", -Y)
            dish.face([chord[i], chord[i + 1], edge[i + 1], edge[i]], "black", -Y)
        p.face([Vector((g[0], deep, zc)), rim[0], edge[0], Vector((s[0], gd, sz))], "black", -Y)
        p.face([rim[-1], Vector((g[1], deep, zc)), Vector((s[1], gd, sz)), edge[-1]], "black", -Y)
        rims.append(rim)
    mouth = rect(*g[:4], deep)
    for i in (1, 3):
        j = (i + 1) % 4
        p.face([mouth[i], mouth[j], slot[j], slot[i]], "black", -Y)
    holed(p, inset, mouth[:1] + rims[0] + mouth[1:3] + rims[1][::-1] + mouth[3:], "front", -Y)
    end = rect(*s[:4], s[4])
    for i in range(4):
        j = (i + 1) % 4
        q = [slot[i], slot[j], end[j], end[i]]
        p.face(q, "dark", Vector((s[0] + s[1], 0, s[2] + s[3])) / 2 - Vector((q[0].x + q[1].x, 0, q[0].z + q[1].z)) / 2)
    p.face(end, "dark", -Y)


def pod(p):
    a, b, c, e = L.POD
    p.box((a, L.POD_D[0], c), (b, L.POD_D[1], e), ("brown", "brown", "front", "brown", "brown", "brown"), skip=(3,))
    a, b, c, e = L.SWITCH
    p.box((a + .6, L.POD_D[0] - 2.2, c + .8), (a + (b - a) * .55, L.POD_D[0], e - .8), ("knob", "knob", "knob", None, "knob", "knob"), skip=(3,))


def feet(p):
    for x, y in L.FEET:
        p.lathe((x, y, L.FOOT + .5), (0, 0, -1), ((L.FOOT_R, 0), (L.FOOT_R, L.FOOT), (L.FOOT_R - .5, L.FOOT + .5)), 12, ("rubber", "rubber"), "rubber")


def latch():
    """About its pivot in the bezel, open: the arm points to the right."""
    p = Part()
    floor = L.INSET[4]
    length, half, out = L.ARM
    px, pz = L.PIVOT
    top = floor - out
    # The bar, and on it the pad with the pointed end
    def bar(y, i):
        t, cut = L.TAIL, 2.5  # the tail's corners are cut, or they would sweep through the lip
        pts = ((-t + i, -half + cut), (-t + cut, -half + i), (length - i, -half + i), (length - i, half - i), (-t + cut, half - i), (-t + i, half - cut))
        return [Vector((px + x, y, pz + z)) for x, z in pts]
    rings = [bar(floor - .2, 0), bar(top + .8, 0), bar(top, .8)]
    tube(p, rings, "lever")
    p.face(rings[-1], "lever", -Y)
    g0, g1, _, up = L.GRIP
    r0, r1 = L.RIDGE
    def ridge(y, i):
        pts = ((g0 + L.HUB[0] + 1, r0 + i), (g1 - 3 - i, r0 + i), (g1 - i * 2, r1 - i), (g0 + L.HUB[0] + 1 + i * 3, r1 - i))
        return [Vector((px + x, y, pz + z)) for x, z in pts]
    rings = [ridge(top, 0), ridge(top - up, .6)]
    tube(p, rings, "lever")
    p.face(rings[-1], "grip", -Y)
    h, hh = L.HUB
    sq = [Vector((px + x, top, pz + z)) for x, z in ((-h, -h), (h, -h), (h, h), (-h, h))]
    for i in range(4):
        p.face([sq[i], sq[(i + 1) % 4], Vector((px, top - hh, pz))], "lever", -Y)
    return p.done("Latch", (px, 0, pz))


def lights():
    out = []
    for name, (x, z, r), y in (("Led_Power", L.POWER_LED, L.POD_D[0]), ("Led_Drive", L.DRIVE_LED, L.INSET[4])):
        p = Part()
        p.lathe((x, y, z), (0, -1, 0), ((r, -.2), (r, .4), (r * .82, 1.0), (r * .5, 1.4)), 14, (name.lower(),) * 3, name.lower())
        out.append(p.done(name, (x, y, z), sharp=80))
    return out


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
    others = [o for o in sc.objects if o.type == "MESH" and o not in obs and o not in dup]  # the lever would leave its shadow where it is open
    for o in others:
        o.hide_render = True
    bpy.context.view_layer.objects.active = dup[0]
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
    sc.world.light_settings.distance = 0.04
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
    case(p)
    drive = p.done("Drive", MID)
    p, q = Part(), Part()
    panel(p, q), pod(p), feet(p)
    extra = p.done("extra", MID, merge=False)
    dish = q.done("dish", MID)
    bpy.ops.object.select_all(action="DESELECT")
    for o in (drive, extra, dish):
        o.select_set(True)
    bpy.context.view_layer.objects.active = drive
    bpy.ops.object.join()
    obs = [drive, latch(), *lights()]
    root = bpy.data.objects.new("A1050", None)
    root.empty_display_size = .05
    bpy.context.collection.objects.link(root)
    for o in obs:
        o.parent = root
    # Where a disk is: models/media/floppy525.glb's node goes here, turned so that its label comes last
    for name, y in zip(("Disk_Slot", "Disk"), L.DISK_Y):
        e = bpy.data.objects.new(name, None)
        e.empty_display_type, e.empty_display_size = "ARROWS", .03
        e.location = (Vector((L.DISK_X, y, L.DISK_Z)) - MID) / 1000
        e.rotation_mode = "QUATERNION"
        e.rotation_quaternion = Quaternion((0, 0, 1), math.pi)
        e.parent = root
        bpy.context.collection.objects.link(e)
    bpy.context.view_layer.update()
    print("TRIS", [(o.name, len(o.data.polygons)) for o in obs])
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

    nt.links.new(tex("1050_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("1050_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("1050_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
    sc = bpy.context.scene
    sc.render.fps = 60
    sc.frame_start, sc.frame_end = 0, 15
    mats = {"Led_Power": material("1050_Led_Power", (.95, .04, .02)), "Led_Drive": material("1050_Led_Drive", (.95, .04, .02))}
    plain = material("1050")
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(mats.get(o.name, plain))
    o = bpy.data.objects["Latch"]
    o.rotation_mode = "QUATERNION"
    for f, q in ((0, Quaternion()), (15, Quaternion((0, 1, 0), L.SHUT))):
        o.rotation_quaternion = q
        o.keyframe_insert("rotation_quaternion", frame=f)
    act = o.animation_data.action
    act.name = "Latch_Shut"
    tr = o.animation_data.nla_tracks.new()
    tr.name = "Latch_Shut"
    tr.strips.new("Latch_Shut", 0, act).name = "Latch_Shut"
    o.animation_data.action = None
    o.rotation_quaternion = Quaternion()
    sc.frame_set(0)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "atari1050.glb"), export_format="GLB", export_tangents=True, export_animations=True,
                              export_animation_mode="NLA_TRACKS", export_force_sampling=False, export_yup=True, export_image_format="AUTO",
                              export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "atari1050.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
