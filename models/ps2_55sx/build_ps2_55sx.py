"""Build the PS/2 Model 55 SX. Run through build.sh:
  blender -b --python-exit-code 1 -P build_ps2_55sx.py -- geo|final <workdir>"""

import json
import math
import os
import struct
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
LED_COLOR = {"LED_Power": (.2, 1.0, .1), "LED_Disk": (1.0, .55, .05)}
X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))


class Part:
    def __init__(s):
        s.bm = bmesh.new()
        s.uv = s.bm.loops.layers.uv.new("UVMap")

    def face(s, pts, chart=None, towards=None):
        f = s.bm.faces.new([s.bm.verts.new(p) for p in pts])
        f.normal_update()
        if towards is not None and f.normal.dot(towards) < 0:
            f.normal_flip()
            f.normal_update()
        s.paint(f, chart)
        return f

    def paint(s, f, chart=None):
        chart = chart or max(SIDES, key=lambda k: f.normal.dot(k[1]))[0]
        r = RECTS[chart]
        for l in f.loops:
            l[s.uv].uv = r.uv(r.P / 2, r.Q / 2) if chart in L.FLATS else r.uv(*L.spot(chart, l.vert.co))

    def circle(s, at, out, r, h, seg):
        at, out = Vector(at), Vector(out)
        u = out.orthogonal().normalized()
        v = out.cross(u)
        return [at + out * h + (u * math.cos(a) + v * math.sin(a)) * r for a in (2 * math.pi * i / seg for i in range(seg))]

    def lathe(s, at, out, profile, seg, charts, cap, inward=False):
        """Turn (radius, how far out) about the axis `out` through `at`; the last ring is closed by a cap."""
        at, out = Vector(at), Vector(out)
        rings = [s.circle(at, out, r, h, seg) for r, h in profile]
        for k in range(len(rings) - 1):
            for i in range(seg):
                j = (i + 1) % seg
                q = [rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i]]
                mid = sum(q, Vector()) / 4
                rad = mid - (at + out * out.dot(mid - at))
                s.face(q, charts[k], (-rad if inward else rad) + out * .5 * rad.length)
        if cap:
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

    def fill(s, outer, inner, chart, towards):
        """The flat ring between two outlines."""
        bm = s.bm
        edges = []
        for loop in (outer, inner):
            vs = [bm.verts.new(q) for q in loop]
            edges += [bm.edges.new((vs[i], vs[(i + 1) % len(vs)])) for i in range(len(vs))]
        made = [f for f in bmesh.ops.triangle_fill(bm, edges=edges, use_beauty=True)["geom"] if isinstance(f, bmesh.types.BMFace)]
        assert made
        for f in made:
            f.normal_update()
            if f.normal.dot(towards) < 0:
                f.normal_flip()
                f.normal_update()
            s.paint(f, chart)

    def done(s, name, at=(0, 0, 0), sharp=40):
        bm = s.bm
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


def field(p, metal, region, boxes, to, nu, nd, chart, wall):
    """A face made of cells, each as deep as the last box over it. A box: u0, u1, v0, v1, depth, its floor's chart
    (None: the face's, "skip": left open, "metal": the face's, in the metal part) and its walls' chart.
    Returns the region's outline with every grid line's point on it."""
    u0, u1, v0, v1 = region
    us = sorted({u0, u1, *(c for b in boxes for c in b[:2] if u0 < c < u1)})
    vs = sorted({v0, v1, *(c for b in boxes for c in b[2:4] if v0 < c < v1)})

    def cell(i, j):
        if not (0 <= i < len(us) - 1 and 0 <= j < len(vs) - 1):
            return 0.0, None, wall
        u, v = (us[i] + us[i + 1]) / 2, (vs[j] + vs[j + 1]) / 2
        out = (0.0, None, wall)
        for a, b, c, e, depth, floor, w in boxes:
            if a < u < b and c < v < e:
                out = (depth, floor, w or wall)
        return out

    for i in range(len(us) - 1):
        for j in range(len(vs) - 1):
            d, floor, _ = cell(i, j)
            a, b, c, e = us[i], us[i + 1], vs[j], vs[j + 1]
            if floor != "skip":
                (metal if floor == "metal" else p).face([to(a, c, d), to(b, c, d), to(b, e, d), to(a, e, d)], chart if floor in (None, "metal") else floor, nd)
            for (ni, nj), (q, r), n in (((i + 1, j), ((b, c), (b, e)), nu), ((i, j + 1), ((a, e), (b, e)), Z), ((i - 1, j), ((a, c), (a, e)), -nu),
                                        ((i, j - 1), ((a, c), (b, c)), -Z)):
                d2, floor2, w2 = cell(ni, nj)
                if d2 > d + 1e-6 and floor != "skip":  # the wall is seen from the deeper side
                    p.face([to(*q, d), to(*r, d), to(*r, d2), to(*q, d2)], w2, n)
    return [to(u, v0, 0) for u in us] + [to(u1, v, 0) for v in vs[1:]] + [to(u, v1, 0) for u in reversed(us[:-1])] + [to(u0, v, 0) for v in reversed(vs[1:-1])]


def rounded(x0, x1, z0, z1, r, seg, y):
    out = []
    for cx, cz, a0 in ((x1 - r, z1 - r, 0), (x0 + r, z1 - r, 90), (x0 + r, z0 + r, 180), (x1 - r, z0 + r, 270)):
        for i in range(seg + 1):
            a = math.radians(a0 + 90 * i / seg)
            out.append(Vector((cx + r * math.cos(a), y, cz + r * math.sin(a))))
    return out


def cover(p):
    def profile(inset):
        hw, top, r = L.COVER_HW - inset, L.COVER_TOP - inset, L.COVER_R - inset
        pts = [(hw, L.COVER_LOW)]
        for i in range(7):
            a = math.radians(90 * i / 6)
            pts.append((hw - r + r * math.cos(a), top - r + r * math.sin(a)))
        pts += [(hw * .5, top), (0, top)]
        return pts + [(-x, z) for x, z in reversed(pts[:-1])]

    out, inn = profile(0), profile(L.COVER_T)
    for a, b, c, e in zip(out, out[1:], inn, inn[1:]):
        n = Vector((b[1] - a[1], 0, a[0] - b[0]))
        p.face([(a[0], L.BEZEL_D - 1, a[1]), (b[0], L.BEZEL_D - 1, b[1]), (b[0], L.D, b[1]), (a[0], L.D, a[1])], None, n)
        p.face([(c[0], L.REAR_Y, c[1]), (e[0], L.REAR_Y, e[1]), (e[0], L.D, e[1]), (c[0], L.D, c[1])], "plastic", -n)
        p.face([(a[0], L.D, a[1]), (b[0], L.D, b[1]), (e[0], L.D, e[1]), (c[0], L.D, c[1])], "plastic", Y)
    for sx in (-1, 1):  # the sides' lower edges, turned in
        p.face([(sx * L.COVER_HW, L.BEZEL_D, L.COVER_LOW), (sx * L.COVER_HW, L.D, L.COVER_LOW), (sx * L.BASE[1], L.D, L.COVER_LOW),
                (sx * L.BASE[1], L.BEZEL_D, L.COVER_LOW)], "plastic", -Z)
    x0, x1, y0, y1, z0, z1 = L.BASE
    p.box((x0, y0, z0), (x1, y1, z1), ("plastic", "plastic", "plastic", "plastic", None, None), skip=(3, 5))  # its back is the rear panel
    for x, y in L.FEET:
        p.lathe((x, y, L.FOOT_H), -Z, ((L.FOOT_R, 0), (L.FOOT_R, L.FOOT_H - 1), (L.FOOT_R - 1, L.FOOT_H)), 20, ("rubber", "rubber"), "rubber")


def bezel(p):
    z0, z1 = L.BEZEL_Z
    e, n = L.BEZEL_EDGE, 5
    rings = []
    for i in range(n + 1):
        t = math.radians(90 * i / n)
        ins = e * (1 - math.sin(t))
        rings.append(rounded(-L.HW + ins, L.HW - ins, z0 + ins, z1 - ins, L.BEZEL_R - ins, 8, e * (1 - math.cos(t))))
    rings.append(rounded(-L.HW, L.HW, z0, z1, L.BEZEL_R, 8, L.BEZEL_D))
    m = len(rings[0])
    mid = Vector((0, 8, (z0 + z1) / 2))
    for a, b in zip(rings, rings[1:]):
        for i in range(m):
            j = (i + 1) % m
            q = [a[i], a[j], b[j], b[i]]
            c = sum(q, Vector()) / 4 - mid
            p.face(q, None, Vector((c.x / L.HW, -.3, c.z / (z1 - z0) * 2)))
    hw, lo, hi = L.COVER_HW - 4, L.COVER_LOW + 2, L.COVER_TOP - 4  # behind the bezel, round the cover's end
    p.fill(rings[-1], [Vector((-hw, L.BEZEL_D, lo)), Vector((hw, L.BEZEL_D, lo)), Vector((hw, L.BEZEL_D, hi)), Vector((-hw, L.BEZEL_D, hi))], "plastic", Y)
    ps = L.panels()
    cx = L.DRIVE_X
    boxes = [(L.PANEL_X[0] - .5, L.PANEL_X[4] + .5, L.ROW[0], L.ROW[2], L.TRAY, None, None)]
    boxes += [(*q, L.PANEL_OUT, None, None) for q in ps]
    boxes += [(*L.TAB, L.PANEL_OUT, None, None), (*L.FINGER, None, None), (*L.SLOT, "dark", "dark"), (*L.BUTTON, L.BUTTON_HOLE, "black", "black"),
              (*L.SWITCH_POCKET, None, None)]
    hole = field(p, None, L.FIELD, boxes, lambda u, v, d: Vector((u, d, v)), X, -Y, "front", "plastic")
    p.fill(rings[0], hole, "front", -Y)


def rear(p, metal):
    to = lambda u, v, d: Vector((L.HW - u, L.REAR_Y - d, v))
    fx, fz, fr, fd = L.FAN
    sq = (fx - fr - 1.5, fx + fr + 1.5, fz - fr - 1.5, fz + fr + 1.5)
    boxes = [(*L.VOLT, None, "black"), (*L.INLET, None, "black"), (*sq, 0.0, "skip", None), (*L.SLOTS, None, "grey"), (*L.KBD, None, "grey"),
             (*L.PLATE, "metal", "grey")]
    field(p, metal, L.REAR_FIELD, boxes, to, -X, Y, "back", "grey")
    # The fan: a round well with a guard of rings
    us = sorted({sq[0], sq[1], *(c for b in boxes for c in b[:2] if sq[0] < c < sq[1])})
    vs = sorted({sq[2], sq[3], *(c for b in boxes for c in b[2:4] if sq[2] < c < sq[3])})
    outline = [to(u, sq[2], 0) for u in us] + [to(sq[1], v, 0) for v in vs[1:]] + [to(u, sq[3], 0) for u in reversed(us[:-1])] + [to(sq[0], v, 0) for v in reversed(vs[1:-1])]
    at, seg = to(fx, fz, 0), 40
    p.fill(outline, p.circle(at, Y, fr, 0, seg), "back", Y)
    p.lathe(at, -Y, ((fr, 0), (fr, fd)), seg, ("black",), None, inward=True)
    p.face(p.circle(at, -Y, fr, fd, seg), "back", Y)
    for r in L.FAN_RINGS:
        p.lathe(at, Y, ((r + 1.4, -2.0), (r + 1.4, -.6), (r + .8, 0)), seg, ("black", "black"), None)
        p.lathe(at, Y, ((r - 1.4, -2.0), (r - 1.4, -.6), (r - .8, 0)), seg, ("black", "black"), None, inward=True)
        ring = [p.circle(at, Y, q, 0, seg) for q in (r - .8, r + .8)]
        for i in range(seg):
            j = (i + 1) % seg
            p.face([ring[0][i], ring[0][j], ring[1][j], ring[1][i]], "black", Y)
    p.lathe(at, Y, ((L.FAN_HUB, -3.0), (L.FAN_HUB, -.8), (L.FAN_HUB - 1.0, 0)), seg, ("black", "black"), "black")
    for k in range(4):
        a = math.radians(45 + 90 * k)
        d, c = Vector((math.cos(a), 0, math.sin(a))), Vector((-math.sin(a), 0, math.cos(a)))
        q = [at + d * (L.FAN_HUB - .5) + c * 1.6, at + d * (fr + .2) + c * 1.6, at + d * (fr + .2) - c * 1.6, at + d * (L.FAN_HUB - .5) - c * 1.6]
        p.face([v - Y * .3 for v in q], "black", Y)
        for i in (0, 2):
            p.face([q[i] - Y * .3, q[i + 1] - Y * .3, q[i + 1] - Y * 2.0, q[i] - Y * 2.0], "black", c if i == 0 else -c)
    # The ports, on the bare plate
    py = L.REAR_Y - L.PLATE[4]
    for x, z in L.PS2:
        c = Vector((L.HW - x, py, z))
        metal.lathe(c, Y, ((L.PS2_R + 1.2, 0), (L.PS2_R + 1.2, 1.2), (L.PS2_R, 1.6)), 20, ("metal", "metal"), "back")
    for name, (x, z, hw) in L.DSUB.items():
        c = Vector((L.HW - x, py, z))
        h, fl = L.DSUB_H, hw + L.FLANGE
        metal.box(c + Vector((-fl, 0, -6.2)), c + Vector((fl, 1.0, 6.2)), ("metal", "metal", None, "back", "metal", "metal"), skip=(2,))
        cut, lean = 1.6, 2.0
        shape = [(-hw + cut, h), (hw - cut, h), (hw, h - cut), (hw - lean, -h + cut), (hw - lean - cut, -h), (-hw + lean + cut, -h), (-hw + lean, -h + cut),
                 (-hw, h - cut)]
        a = [c + Vector((sx, 1.0, sz)) for sx, sz in shape]
        b = [v + Y * (L.DSUB_OUT - 1.0) for v in a]
        for i in range(8):
            j = (i + 1) % 8
            q = [a[i], a[j], b[j], b[i]]
            metal.face(q, "metal", sum(q, Vector()) / 4 - c - Y * 3)
        metal.face(b, "back", Y)
        for sx in (-1, 1):
            metal.lathe(c + Vector((sx * (hw + 3.6), 1.0, 0)), Y, ((2.6, 0), (2.6, 4.2)), 6, ("metal",), "metal")


def switch():
    """The lever on its pivot, on: it points out of the bezel and up."""
    p = Part()
    px, py, pz = L.SWITCH_PIVOT
    a = math.radians(L.SWITCH_ON)
    r, n = L.SWITCH_T / 2, 6
    prof = [(-3.0, -r), (L.SWITCH_LEN - r, -r)]
    prof += [(L.SWITCH_LEN - r + r * math.cos(t), r * math.sin(t)) for t in (math.radians(-90 + 180 * i / n) for i in range(1, n))]
    prof += [(L.SWITCH_LEN - r, r), (-3.0, r)]
    pt = lambda s, t, x: Vector((px + x, py - s * math.cos(a) - t * math.sin(a), pz + s * math.sin(a) - t * math.cos(a)))
    hw = L.SWITCH_W / 2
    for (s0, t0), (s1, t1) in zip(prof, prof[1:]):
        q = [pt(s0, t0, -hw), pt(s1, t1, -hw), pt(s1, t1, hw), pt(s0, t0, hw)]
        p.face(q, "white", sum(q, Vector()) / 4 - pt(L.SWITCH_LEN / 2 - 2, 0, 0))
    for sx in (-1, 1):
        p.face([pt(s, t, sx * hw) for s, t in prof], "white", X * sx)
    return p.done("Power_Switch", L.SWITCH_PIVOT)


def button():
    x0, x1, z0, z1 = L.BUTTON
    g, b = L.BUTTON_GAP, .6
    p = Part()
    y0 = L.BUTTON_OUT
    p.box((x0 + g, y0 + b, z0 + g), (x1 - g, y0 + L.BUTTON_LEN, z1 - g), ("blue",) * 6, skip=(2, 3))
    out = [(x0 + g, z0 + g), (x1 - g, z0 + g), (x1 - g, z1 - g), (x0 + g, z1 - g)]
    inn = [(x0 + g + b, z0 + g + b), (x1 - g - b, z0 + g + b), (x1 - g - b, z1 - g - b), (x0 + g + b, z1 - g - b)]
    mid = Vector(((x0 + x1) / 2, y0 + 4, (z0 + z1) / 2))
    for i in range(4):
        j = (i + 1) % 4
        q = [Vector((out[i][0], y0 + b, out[i][1])), Vector((out[j][0], y0 + b, out[j][1])), Vector((inn[j][0], y0, inn[j][1])), Vector((inn[i][0], y0, inn[i][1]))]
        p.face(q, "blue", sum(q, Vector()) / 4 - mid)
    p.face([(x, y0, z) for x, z in inn], "blue", -Y)
    return p.done("Button_Eject", ((x0 + x1) / 2, y0, (z0 + z1) / 2))


def lights():
    out = []
    for name, (a, b, c, e), y, chart in (("LED_Power", L.LED_POWER, L.TRAY - .06, "led_power"), ("LED_Disk", L.LED_DISK, L.PANEL_OUT - .06, "led_disk")):
        p = Part()
        p.face([(a, y, c), (b, y, c), (b, y, e)], chart, -Y)
        p.face([(a, y, c), (b, y, e), (a, y, e)], chart, -Y)
        out.append(p.done(name, ((a + b) / 2, y, (c + e) / 2)))
    return out


def bake_ao(body, others):
    sc = bpy.context.scene
    for o in others:
        o.hide_render = True
    bpy.ops.object.select_all(action="DESELECT")
    body.select_set(True)
    bpy.context.view_layer.objects.active = body
    img = bpy.data.images.new("ao", AO_SIZE, AO_SIZE, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    body.data.materials.append(mat)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 64
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.05
    sc.render.bake.margin = 4
    bpy.ops.object.bake(type="AO")
    a = np.zeros(AO_SIZE * AO_SIZE * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO_SIZE, AO_SIZE, 4)[..., 0])
    body.data.materials.clear()
    bpy.data.images.remove(img)
    for o in others:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    p, metal = Part(), Part()
    cover(p), bezel(p), rear(p, metal)
    body = p.done("PS2_55SX_Body", MID)
    bare = metal.done("bare", MID)  # its own vertices: nothing painted shares them
    count = lambda o: len(o.data.polygons)
    print("TRIS body", count(body), "bare metal", count(bare))
    bpy.ops.object.select_all(action="DESELECT")
    for o in (body, bare):
        o.select_set(True)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.join()
    obs = [body, switch(), button(), *lights()]
    root = bpy.data.objects.new("PS2_55SX", None)
    root.empty_display_size = .05
    bpy.context.collection.objects.link(root)
    for o in obs:
        o.parent = root
    # Where a disk is: models/media/floppy35.glb's node goes here as it is, the shutter first and the label up
    for name, y in zip(("Disk_Slot", "Disk"), L.DISK_Y):
        e = bpy.data.objects.new(name, None)
        e.empty_display_type, e.empty_display_size = "ARROWS", .03
        e.location = (Vector((L.DISK_X, y, L.DISK_Z)) - MID) / 1000
        e.parent = root
        bpy.context.collection.objects.link(e)
    bpy.context.view_layer.update()
    print("TRIS", [(o.name, count(o)) for o in obs], sum(count(o) for o in obs))
    if "noao" in sys.argv:
        np.save(os.path.join(WORK, "ao.npy"), np.ones((AO_SIZE, AO_SIZE), np.float32))
    else:
        bake_ao(body, obs[1:])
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

    nt.links.new(tex("ps2_55sx_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("ps2_55sx_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("ps2_55sx_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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


def note_colors(path):
    """An LED that is off has no emissiveFactor: say what it is when on. And let the materials share their textures."""
    data = open(path, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + n])
    for m in doc["materials"]:
        if m["name"] in LED_COLOR:
            m["extras"] = {"emissive_on": LED_COLOR[m["name"]]}
    first = {}
    for m in doc["materials"]:
        for t in (m["normalTexture"], m["occlusionTexture"], *m["pbrMetallicRoughness"].values()):
            if isinstance(t, dict):
                t["index"] = first.setdefault(doc["textures"][t["index"]]["source"], t["index"])
    keep = sorted(first.values())
    assert keep == list(range(len(keep))), keep
    doc["textures"] = doc["textures"][:len(keep)]
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    rest = data[20 + n:]
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 20 + len(js) + len(rest)) + struct.pack("<I4s", len(js), b"JSON") + js + rest)


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mats = {"LED_Power": material("LED_Power", LED_COLOR["LED_Power"]), "LED_Disk": material("LED_Disk")}
    plain = material("PS2_55SX")
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(mats.get(o.name, plain))
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    glb = os.path.join(HERE, "ps2_55sx.glb")
    bpy.ops.export_scene.gltf(filepath=glb, export_format="GLB", export_tangents=True, export_animations=False, export_yup=True,
                              export_image_format="AUTO", export_cameras=False, export_lights=False)
    note_colors(glb)
    path = os.path.join(HERE, "ps2_55sx.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
