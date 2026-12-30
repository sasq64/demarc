"""Build the room's shell and posters. Run through build_shell.sh:
  blender -b -t 5 --python-exit-code 1 -P build_shell.py -- geo|final <workdir>"""

import json
import math
import os
import random
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, geometry

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan
import shell_layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
UP = Vector((0, 0, 1))
# origin, direction to the right as seen from inside, length, wallpaper offset
WALLS = {
    "left": (Vector((L.X0, L.Y0, 0)), Vector((0, 1, 0)), L.Y1 - L.Y0, 0.0),
    "front": (Vector((L.X0, L.Y1, 0)), Vector((1, 0, 0)), L.X1 - L.X0, 3.6),
    "right": (Vector((L.X1, L.Y1, 0)), Vector((0, -1, 0)), L.Y1 - L.Y0, 6.6),
    "back": (Vector((L.X1, L.Y0, 0)), Vector((-1, 0, 0)), L.X1 - L.X0, 10.2),
}
TURN = {"front": 0, "left": 90, "right": -90, "back": 180}
POSTER_GRID = 6
SHEET_OFF = 0.002
STYLES = ("tape", "pins4", "pins2")


def P(wall, a, z, d=0.0):
    o, al = WALLS[wall][:2]
    return o + al * a + al.cross(UP) * d + UP * z


def along(wall, c):
    o, al = WALLS[wall][:2]
    return (Vector((c, c, 0)) - o).dot(al)


def R(name, sx, sy):
    x, y, w, h = L.REGIONS[name]
    return ((x + sx * w) / L.ATLAS, 1 - (y + sy * h) / L.ATLAS)


def strip(a0, a1, length):
    s = a0 % length
    if s + (a1 - a0) > length + 1e-6:
        s = 0.0
    return s / length


class Part:
    def __init__(s, name, mat):
        s.name, s.mat = name, mat
        s.v, s.f, s.uv, s.smooth, s.bake = [], [], [], [], []

    def face(s, pts, uvs, out=None, inside=None, smooth=False, bake=True):
        pts = [Vector(p) for p in pts]
        uvs = list(uvs)
        if out is None and inside is not None:
            out = sum(pts, Vector()) / len(pts) - Vector(inside)
        if out is not None and geometry.normal(pts).dot(out) < 0:
            pts.reverse()
            uvs.reverse()
        i = len(s.v)
        s.v += pts
        s.f.append(tuple(range(i, i + len(pts))))
        s.uv += uvs
        s.smooth.append(smooth)
        s.bake.append(bake)

    def build(s, origin=(0, 0, 0), matrix=None):
        o = Vector(origin)
        me = bpy.data.meshes.new(s.name)
        me.from_pydata([tuple(v - o) for v in s.v], [], s.f)
        me.uv_layers.new(name="UVMap").data.foreach_set("uv", [c for uv in s.uv for c in uv])
        me.polygons.foreach_set("use_smooth", s.smooth)
        me.attributes.new("bake", "BOOLEAN", "FACE").data.foreach_set("value", s.bake)
        me.materials.append(bpy.data.materials.get(s.mat) or bpy.data.materials.new(s.mat))
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
        bm.to_mesh(me)
        bm.free()
        ob = bpy.data.objects.new(s.name, me)
        bpy.context.collection.objects.link(ob)
        ob.matrix_world = matrix if matrix is not None else Matrix.Translation(o)
        return ob


def lines(length, edges=(), step=L.CELL):
    n = round(length / step)
    out = [length * i / n for i in range(n + 1)]
    out = [v for i, v in enumerate(out) if i in (0, n) or all(abs(v - e) > 0.12 for e in edges)]
    return sorted({round(v, 6) for v in out + list(edges)})


# ---------------------------------------------------------------- surfaces

def door_span():
    return L.X1 - L.DOOR_X1, L.X1 - L.DOOR_X0


def walls():
    p = Part("Walls", "wallpaper")
    (wx, _, _), _, (ww, wh) = plan.WINDOW
    a0 = wx - ww / 2 - L.X0
    wz = plan.WINDOW[0][2]
    d0, d1 = door_span()
    holes = {"front": (a0, a0 + ww, wz - wh / 2, wz + wh / 2), "back": (d0, d1, 0.0, L.DOOR_H)}
    for wall, (_, _, length, u0) in WALLS.items():
        h = holes.get(wall)
        al = lines(length, h[:2] if h else ())
        zl = lines(L.Z1, [v for v in h[2:] if 0 < v < L.Z1] if h else ())
        for i in range(len(al) - 1):
            for j in range(len(zl) - 1):
                ca, cz = (al[i] + al[i + 1]) / 2, (zl[j] + zl[j + 1]) / 2
                if h and h[0] < ca < h[1] and h[2] < cz < h[3]:
                    continue
                c = [(al[i], zl[j]), (al[i + 1], zl[j]), (al[i + 1], zl[j + 1]), (al[i], zl[j + 1])]
                p.face([P(wall, a, z) for a, z in c], [((u0 + a) / L.WALLPAPER_W, z / L.WALLPAPER_W) for a, z in c])
    return p.build()


def floor():
    p = Part("Floor", "floor")
    xs, ys = lines(L.X1 - L.X0), lines(L.Y1 - L.Y0)
    tw, tl = L.FLOOR_TILE
    for i in range(len(xs) - 1):
        for j in range(len(ys) - 1):
            c = [(xs[i], ys[j]), (xs[i + 1], ys[j]), (xs[i + 1], ys[j + 1]), (xs[i], ys[j + 1])]
            p.face([(L.X0 + x, L.Y0 + y, 0) for x, y in c], [(x / tw, y / tl) for x, y in c])
    return p.build()


def ceiling():
    p = Part("Ceiling", "paint")
    xs, ys = lines(L.X1 - L.X0), lines(L.Y1 - L.Y0)
    for i in range(len(xs) - 1):
        for j in range(len(ys) - 1):
            c = [(0, 0), (0, 1), (1, 1), (1, 0)]
            p.face([(L.X0 + xs[i + di], L.Y0 + ys[j + dj], L.Z1) for di, dj in c],
                   [R("ceiling", (i % 2 + di) / 2, (j % 2 + dj) / 2) for di, dj in c], bake=False)
    return p.build()


# ---------------------------------------------------------------- trim

def sweep(p, wall, runs, prof, region, length, inside_dz, step):
    """A profile of (depth, z) along the wall; runs are (a0, a1, mitre0, mitre1)."""
    seg = [math.dist(prof[k], prof[k + 1]) for k in range(len(prof) - 1)]
    t = [sum(seg[:k]) / sum(seg) for k in range(len(prof))]
    wl = WALLS[wall][2]
    for a0, a1, m0, m1 in runs:
        al = [a0] + [v for v in lines(wl, step=step) if a0 + 0.05 < v < a1 - 0.05] + [a1]
        for i in range(len(al) - 1):
            u0 = strip(al[i], al[i + 1], length)

            def at(a, k):
                d, z = prof[k]
                ae = a + d if (m0 and a == a0) else a - d if (m1 and a == a1) else a
                return P(wall, ae, z, d), R(region, u0 + (ae - al[i]) / length, 1 - t[k])

            mid = P(wall, (al[i] + al[i + 1]) / 2, prof[0][1] + inside_dz[1], inside_dz[0])
            for k in range(len(prof) - 1):
                q = [at(al[i], k), at(al[i + 1], k), at(al[i + 1], k + 1), at(al[i], k + 1)]
                p.face([v for v, _ in q], [uv for _, uv in q], inside=mid, bake=False)


def skirting(p):
    h, d = plan.SKIRTING
    prof = [(d, 0), (d, h - 0.010), (d - 0.006, h), (0, h)]
    d0, d1 = door_span()
    lap = L.CASING_W - L.CASING_LAP
    for wall, (_, _, length, _) in WALLS.items():
        runs = [(0, length, True, True)]
        if wall == "back":
            runs = [(0, d0 - lap, True, False), (d1 + lap, length, False, True)]
        sweep(p, wall, runs, prof, "skirting", L.SKIRT_LEN, (0.003, 0.03), L.CELL)
        sweep(p, wall, [(0, length, True, True)], [(0, L.Z1 - L.MOULD), (L.MOULD, L.Z1)], "moulding", L.MOULD_LEN,
              (0.002, L.MOULD - 0.002), 2 * L.CELL)


def casing(p):
    d0, d1 = door_span()
    w, dp, lap = L.CASING_W, L.CASING_D, L.CASING_LAP
    ao0, ao1, zo = d0 - (w - lap), d1 + (w - lap), L.DOOR_H + (w - lap)
    ai0, ai1, zi = d0 + lap, d1 - lap, L.DOOR_H - lap
    zs = [0, 0.5, 1.0, 1.5]
    left = [((ao0, z), (ai0, z), z) for z in zs] + [((ao0, zo), (ai0, zi), None)]
    right = [((ao1, z), (ai1, z), z) for z in zs] + [((ao1, zo), (ai1, zi), None)]
    am = (d0 + d1) / 2
    top = [((ao0, zo), (ai0, zi), None), ((am, zo), (am, zi), am), ((ao1, zo), (ai1, zi), None)]
    prof = [(0, 0), (0.004 / w, dp), (1, dp), (1, 0)]
    seg = [0.0, math.hypot(0.004, dp), w - 0.004, dp]
    t = [sum(seg[:k + 1]) / sum(seg) for k in range(4)]
    for stations, axis in ((left, 1), (top, 0), (right, 1)):
        for i in range(len(stations) - 1):
            pair = stations[i], stations[i + 1]

            def at(st, k):
                o, n, _ = st
                f, d = prof[k]
                a, z = o[0] + (n[0] - o[0]) * f, o[1] + (n[1] - o[1]) * f
                return P("back", a, z, d), (a, z)[axis]

            s0 = min(at(st, k)[1] for st in pair for k in range(4))
            u0 = strip(s0, max(at(st, k)[1] for st in pair for k in range(4)), L.CASING_LEN)
            mid = sum((P("back", (st[0][0] + st[1][0]) / 2, (st[0][1] + st[1][1]) / 2, dp / 2) for st in pair), Vector()) / 2
            for k in range(3):
                q = [(pair[0], k), (pair[1], k), (pair[1], k + 1), (pair[0], k + 1)]
                p.face([at(st, kk)[0] for st, kk in q],
                       [R("casing", u0 + (at(st, kk)[1] - s0) / L.CASING_LEN, t[kk]) for st, kk in q], inside=mid, bake=False)
    # frame, the dark behind the leaf, sill
    l0, l1, zt = d0 + L.FRAME + 0.004, d1 - L.FRAME - 0.004, L.DOOR_H - L.FRAME - 0.004
    n = WALLS["back"][1].cross(UP)
    for a, b, z0, z1, reg in ((ai0, l0, 0, zt, "white"), (l1, ai1, 0, zt, "white"), (ai0, ai1, zt, zi, "white"), (l0, l1, 0, zt, "dark")):
        c = [(a, z0), (b, z0), (b, z1), (a, z1)]
        p.face([P("back", x, z) for x, z in c], [R(reg, 0.2 + 0.6 * (x > a), 0.8 - 0.6 * (z > z0)) for x, z in c], out=n, bake=False)
    sh, sd = L.SILL_H, L.SILL_D
    prof = [(0, sh), (sd - 0.008, sh), (sd, sh - 0.008), (sd, 0)]
    seg = [math.dist(prof[k], prof[k + 1]) for k in range(3)]
    t = [sum(seg[:k]) / sum(seg) for k in range(4)]
    mid = P("back", (ai0 + ai1) / 2, sh / 2, sd / 2)
    for k in range(3):
        q = [(ai0, k), (ai1, k), (ai1, k + 1), (ai0, k + 1)]
        p.face([P("back", a, prof[kk][1], prof[kk][0]) for a, kk in q], [R("sill", float(a == ai1), t[kk]) for a, kk in q], inside=mid)
    for a in (ai0, ai1):
        end = prof + [(0, 0)]
        p.face([P("back", a, z, d) for d, z in end], [R("sill", 0.02 + d, 0.2 + 10 * z) for d, z in end], inside=mid)
    # hinges
    hc, hd, hr = d0 + L.FRAME - 0.006, L.LEAF_D + 0.003, 0.0065
    for hz in L.HINGES_Z:
        ring = [(hc + hr * math.cos(math.radians(60 * k)), hd + hr * math.sin(math.radians(60 * k))) for k in range(7)]
        mid = P("back", hc, hz + 0.05, hd)
        for k in range(6):
            q = [(ring[k], hz), (ring[k + 1], hz), (ring[k + 1], hz + 0.1), (ring[k], hz + 0.1)]
            uv = [R("hinge", (k + (0, 1, 1, 0)[m]) / 6, (1, 1, 0, 0)[m]) for m in range(4)]
            p.face([P("back", a, z, d) for (a, d), z in q], uv, inside=mid, smooth=True)
        for z in (hz, hz + 0.1):
            p.face([P("back", a, z, d) for a, d in ring[:6]], [R("hinge", 0.5 + 0.3 * math.cos(k), 0.5 + 0.1 * math.sin(k)) for k in range(6)], inside=mid)
    return hc, hd


def wall_box(p, wall, ac, zc, w, h, d0, d1, inset, region, ext, push, front=True):
    """A box on the wall. d1 may be four depths: bottom left, bottom right, top right, top left."""
    d1 = d1 if isinstance(d1, (list, tuple)) else [d1] * 4
    sg = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    back = [(P(wall, ac + sx * w / 2, zc + sz * h / 2, d0),
             R(region, 0.5 + (sx * (w / 2 + push)) / ext, 0.5 - (sz * (h / 2 + push)) / ext)) for sx, sz in sg]
    top = [(P(wall, ac + sx * (w / 2 - inset), zc + sz * (h / 2 - inset), d),
            R(region, 0.5 + sx * (w / 2 - inset) / ext, 0.5 - sz * (h / 2 - inset) / ext)) for (sx, sz), d in zip(sg, d1)]
    mid = P(wall, ac, zc, (d0 + min(d1)) / 2)
    for k in range(4):
        q = [back[k], back[(k + 1) % 4], top[(k + 1) % 4], top[k]]
        p.face([v for v, _ in q], [uv for _, uv in q], inside=mid)
    if front:
        p.face([v for v, _ in top], [uv for _, uv in top], inside=mid)
    return top


def switch(p):
    a = along("back", L.SWITCH[0])
    ext = L.UNIT + 0.016
    wall_box(p, "back", a, L.SWITCH[1], L.UNIT, L.UNIT, 0, 0.009, 0.0015, "switch", ext, 0.006)
    wall_box(p, "back", a, L.SWITCH[1], 0.052, 0.052, 0.009, [0.0105, 0.0105, 0.0155, 0.0155], 0.0008, "switch", ext, 0.0012)


def socket(p, wall, c, zc):
    a = along(wall, c)
    ext = L.UNIT + 0.016
    s = L.UNIT / 2 - 0.0015
    wall_box(p, wall, a, zc, L.UNIT, L.UNIT, 0, L.UNIT_D, 0.0015, "socket", ext, 0.006, front=False)
    n = 12
    ang = [math.radians(15 + 360 * k / n) for k in range(n + 1)]

    def pt(k, r, d, ruv):
        c_, s_ = math.cos(ang[k]), math.sin(ang[k])
        if r is None:
            r = ruv = s / max(abs(c_), abs(s_))
        return P(wall, a + r * c_, zc + r * s_, d), R("socket", 0.5 + ruv * c_ / ext, 0.5 - ruv * s_ / ext)

    mid = P(wall, a, zc, L.UNIT_D + 0.02)
    rw = L.WELL_R
    for k in range(n):
        for r0, d0, u0, r1, d1, u1, sm in ((None, L.UNIT_D, None, rw, L.UNIT_D, rw, False),
                                         (rw, L.UNIT_D, rw, rw * 0.96, L.UNIT_D - L.WELL_D, rw * 0.72, True)):
            q = [pt(k, r0, d0, u0), pt(k + 1, r0, d0, u0), pt(k + 1, r1, d1, u1), pt(k, r1, d1, u1)]
            p.face([v for v, _ in q], [uv for _, uv in q], out=mid - q[0][0] if sm else WALLS[wall][1].cross(UP), smooth=sm)
    q = [pt(k, rw * 0.96, L.UNIT_D - L.WELL_D, rw * 0.72) for k in range(n)]
    p.face([v for v, _ in q], [uv for _, uv in q], out=WALLS[wall][1].cross(UP))


def trim():
    p = Part("Trim", "paint")
    skirting(p)
    hinge = casing(p)
    switch(p)
    for s in L.SOCKETS:
        socket(p, *s)
    return p.build(), hinge


# ---------------------------------------------------------------- door

def tube(p, pts, r, n, region, cap=True):
    """A bent tube with mitred corners through the points."""
    d = [(pts[i + 1] - pts[i]).normalized() for i in range(len(pts) - 1)]
    e1 = d[0].cross(UP if abs(d[0].z) < 0.9 else Vector((1, 0, 0))).normalized()
    e2 = d[0].cross(e1)
    rings = [[pts[0] + r * (math.cos(2 * math.pi * k / n) * e1 + math.sin(2 * math.pi * k / n) * e2) for k in range(n)]]
    for i in range(1, len(pts)):
        m = d[i - 1] + d[i] if i < len(d) else d[i - 1]
        rings.append([q + d[i - 1] * ((pts[i] - q).dot(m) / d[i - 1].dot(m)) for q in rings[-1]])
    ln = [0.0]
    for i in range(len(d)):
        ln.append(ln[-1] + (pts[i + 1] - pts[i]).length)
    for i in range(len(d)):
        for k in range(n):
            q = [(i, k), (i, k + 1), (i + 1, k + 1), (i + 1, k)]
            p.face([rings[a][b % n] for a, b in q], [R(region, ln[a] / ln[-1], b / n) for a, b in q],
                   inside=(pts[i] + pts[i + 1]) / 2, smooth=True)
    if cap:
        p.face(rings[-1], [R(region, 0.9 + 0.06 * math.cos(2 * math.pi * k / n), 0.5 + 0.3 * math.sin(2 * math.pi * k / n)) for k in range(n)], out=d[-1])


def door(hinge):
    p = Part("Door", "paint")
    d0, d1 = door_span()
    a0, a1, z0, z1 = d0 + L.FRAME, d1 - L.FRAME, L.LEAF_Z0, L.DOOR_H - L.FRAME
    n = WALLS["back"][1].cross(UP)
    al, zl = [a0, (a0 + a1) / 2, a1], [z0 + (z1 - z0) * j / 6 for j in range(7)]

    def uv(a, z):
        return R("door", (a - a0) / (a1 - a0), 1 - (z - z0) / (z1 - z0))

    for i in range(2):
        for j in range(6):
            c = [(al[i], zl[j]), (al[i + 1], zl[j]), (al[i + 1], zl[j + 1]), (al[i], zl[j + 1])]
            p.face([P("back", a, z, L.LEAF_D) for a, z in c], [uv(a, z) for a, z in c], out=n)
            if j % 2 == 0:
                c = [(al[i], zl[j]), (al[i + 1], zl[j]), (al[i + 1], zl[j + 2]), (al[i], zl[j + 2])]
                p.face([P("back", a, z, 0.001) for a, z in c], [uv(a, z) for a, z in c], out=-n, bake=False)
    mid = P("back", (a0 + a1) / 2, (z0 + z1) / 2, L.LEAF_D / 2)
    c = [(a0, z0), (a1, z0), (a1, z1), (a0, z1)]
    for k in range(4):
        (aa, za), (ab, zb) = c[k], c[(k + 1) % 4]
        q = [(aa, za, 0.001), (ab, zb, 0.001), (ab, zb, L.LEAF_D), (aa, za, L.LEAF_D)]
        p.face([P("back", *v) for v in q], [R("leafedge", 0, 1), R("leafedge", 1, 1), R("leafedge", 1, 0), R("leafedge", 0, 0)], inside=mid, bake=False)
    # plate
    ah = a1 - L.BACKSET
    pw, ph, pt_ = L.PLATE
    ztop = L.HANDLE_Z + 0.035
    r = pw / 2
    cen = [(ah, ztop - r), (ah, ztop - ph + r)]
    out = []
    for k in range(14):
        cx, cz = cen[k // 7]
        t = math.radians(180 * (k % 7) / 6 + 180 * (k // 7))
        out.append((cx, cz, math.cos(t), math.sin(t)))
    zc = ztop - ph / 2

    def puv(a, z):
        return R("plate", 0.5 + (a - ah) / (pw + 0.008), 0.5 - (z - zc) / (ph + 0.008))

    fd = L.LEAF_D + pt_
    front = [(cx + (r - 0.001) * c_, cz + (r - 0.001) * s_) for cx, cz, c_, s_ in out]
    back = [(cx + r * c_, cz + r * s_) for cx, cz, c_, s_ in out]
    buv = [(cx + (r + 0.003) * c_, cz + (r + 0.003) * s_) for cx, cz, c_, s_ in out]
    p.face([P("back", a, z, fd) for a, z in front], [puv(a, z) for a, z in front], out=n)
    pm = P("back", ah, zc, L.LEAF_D)
    for k in range(14):
        m = (k + 1) % 14
        p.face([P("back", *back[k], L.LEAF_D), P("back", *back[m], L.LEAF_D), P("back", *front[m], fd), P("back", *front[k], fd)],
               [puv(*buv[k]), puv(*buv[m]), puv(*front[m]), puv(*front[k])], inside=pm, smooth=True)
    tube(p, [P("back", ah, L.HANDLE_Z, fd), P("back", ah, L.HANDLE_Z, L.LEAF_D + 0.052), P("back", ah - 0.118, L.HANDLE_Z, L.LEAF_D + 0.052)],
         0.009, 8, "lever")
    return p.build(origin=P("back", hinge[0], 0, hinge[1]))


# ---------------------------------------------------------------- lamp, rug

def lamp():
    p = Part("Ceiling_Lamp", "paint")
    x, y = L.LAMP
    top = Vector((x, y, L.Z1))
    c = top - UP * L.GLOBE_DROP
    r, n, bands, lat = L.GLOBE_R, 14, 8, math.radians(72)

    def g(i, j):
        t, f = 2 * math.pi * i / n, lat - 2 * lat * j / bands
        return c + r * Vector((math.cos(f) * math.cos(t), math.cos(f) * math.sin(t), math.sin(f))), R("globe", i / n, j / bands)

    for i in range(n):
        for j in range(bands):
            q = [g(i, j), g(i + 1, j), g(i + 1, j + 1), g(i, j + 1)]
            p.face([v for v, _ in q], [uv for _, uv in q], inside=c, smooth=True)
    for j, reg in ((0, "dark"), (bands, "bulb")):
        ring = [g(i, j)[0] for i in range(n)]
        p.face(ring, [R(reg, 0.5 + 0.48 * math.cos(2 * math.pi * i / n), 0.5 + 0.48 * math.sin(2 * math.pi * i / n)) for i in range(n)],
               inside=c, bake=reg == "bulb")
    cup_z = L.Z1 - 0.045
    for k in range(8):
        t0, t1 = 2 * math.pi * k / 8, 2 * math.pi * (k + 1) / 8
        q = [(0.045, t0, L.Z1, 0), (0.045, t1, L.Z1, 0), (0.011, t1, cup_z, 1), (0.011, t0, cup_z, 1)]
        p.face([Vector((x + rr * math.cos(t), y + rr * math.sin(t), z)) for rr, t, z, _ in q],
               [R("cup", (k + (0, 1, 1, 0)[m]) / 8, q[m][3]) for m in range(4)], inside=top - UP * 0.01, smooth=True)
    z1 = c.z + r * math.sin(lat)
    for k in range(4):
        t0, t1 = math.pi * k / 2, math.pi * (k + 1) / 2
        q = [(t0, cup_z + 0.004), (t1, cup_z + 0.004), (t1, z1 - 0.01), (t0, z1 - 0.01)]
        p.face([Vector((x + 0.0035 * math.cos(t), y + 0.0035 * math.sin(t), z)) for t, z in q],
               [R("cord", (k + (0, 1, 1, 0)[m]) / 4, (0, 0, 1, 1)[m]) for m in range(4)], inside=Vector((x, y, (cup_z + z1) / 2)))
    return p.build(origin=top)


def rug():
    p = Part("Rug", "paint")
    (cx, cy), w, ln, turn = L.RUG
    rnd = random.Random(7)
    xs, ys = [-w / 2, 0, w / 2], [ln * (j / 5 - 0.5) for j in range(6)]
    ext = (w + 0.012, ln + 0.012)

    def uv(x, y):
        return R("rug", 0.5 + x / ext[0], 0.5 - y / ext[1])

    z = {(i, j): L.RUG_T + (rnd.uniform(0, 0.004) if i == 1 and 0 < j < 5 else 0) for i in range(3) for j in range(6)}
    for i in range(2):
        for j in range(5):
            c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            p.face([(xs[a], ys[b], z[a, b]) for a, b in c], [uv(xs[a], ys[b]) for a, b in c], out=UP)
    rim = [(i, 0) for i in range(3)] + [(2, j) for j in range(1, 6)] + [(1, 5), (0, 5)] + [(0, j) for j in range(4, 0, -1)]
    for k in range(len(rim)):
        (a, b), (c, d) = rim[k], rim[(k + 1) % len(rim)]

        def low(i, j):
            x, y = xs[i], ys[j]
            return x + 0.006 * (i - 1), y + 0.006 * ((j == 5) - (j == 0))

        (lx0, ly0), (lx1, ly1) = low(a, b), low(c, d)
        p.face([(xs[a], ys[b], z[a, b]), (xs[c], ys[d], z[c, d]), (lx1, ly1, 0.0005), (lx0, ly0, 0.0005)],
               [uv(xs[a], ys[b]), uv(xs[c], ys[d]), uv(lx1, ly1), uv(lx0, ly0)], inside=(0, 0, 0.002))
    nt = round(w / 0.035)
    for sgn in (-1, 1):
        for k in range(nt):
            x = -w / 2 + w * (k + 0.5) / nt
            tip = x + rnd.uniform(-0.012, 0.012)
            y, far = sgn * ln / 2, sgn * (ln / 2 + rnd.uniform(0.04, 0.055))
            p.face([(x, y - sgn * 0.004, L.RUG_T), (tip - 0.011, far, 0.001), (tip + 0.011, far, 0.001)],
                   [R("fringe", 0.5, 0.0), R("fringe", 0.1, 1.0), R("fringe", 0.9, 1.0)], out=UP, bake=False)
    return p.build(matrix=Matrix.Translation((cx, cy, 0)) @ Matrix.Rotation(math.radians(turn), 4, "Z"))


# ---------------------------------------------------------------- posters

def poster(i, spec, info):
    name, wall, c, zc, w, h, tilt = spec
    p = Part(name, "posters")
    px, py, pw, ph = info["px"]
    size = info_size
    style = STYLES[i % 3]
    rnd = random.Random(name)
    bulge, wave = rnd.uniform(0.002, 0.005), rnd.uniform(-0.0015, 0.0015)
    n = POSTER_GRID

    def off(u, v):
        o = SHEET_OFF + bulge * (1 - u * u) * (1 - v * v) + wave * math.sin(3 * u + v) * (1 - u * u) * (1 - v * v)
        if style == "pins2":
            t = max(0.0, (-v - 0.5) / 0.5)
            o += 0.016 * t * t * (0.55 + 0.45 * u * u)
        return o

    def at(u, v, lift=0.0):
        x, z = u * w / 2, v * h / 2
        return Vector((x, -(off(u, v) + lift), z)), ((px + (u + 1) / 2 * pw) / size, 1 - (py + (1 - v) / 2 * ph) / size)

    g = [-1 + 2 * k / n for k in range(n + 1)]
    for a in range(n):
        for b in range(n):
            q = [at(g[a], g[b]), at(g[a + 1], g[b]), at(g[a + 1], g[b + 1]), at(g[a], g[b + 1])]
            p.face([v for v, _ in q], [uv for _, uv in q], out=(0, -1, 0), smooth=True)
    corners = [(-1, 1), (1, 1), (-1, -1), (1, -1)][:2 if style == "pins2" else 4]
    for k, (su, sv) in enumerate(corners):
        if style == "tape":
            tx, ty, tw, th = tape_px
            cu, cv = su * (1 - 0.016 / w), sv * (1 - 0.016 / h)
            o, _ = at(cu, cv, 0.0009)
            long, short = Vector((su, 0, -sv)).normalized(), Vector((su, 0, sv)).normalized()
            q = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
            p.face([o + long * (0.031 * a) + short * (0.0095 * b) for a, b in q],
                   [((tx + (a + 1) / 2 * tw) / size, 1 - (ty + (b + 1) / 2 * th) / size) for a, b in q], out=(0, -1, 0))
        else:
            ix, iy, iw, ih = pin_px[(i + k // 4) % len(pin_px)]
            cu, cv = su * (1 - 0.03 / w), sv * (1 - 0.03 / h)
            o, _ = at(cu, cv)
            cen = (o + Vector((0, -0.0022, 0)), ((ix + iw / 2) / size, 1 - (iy + ih / 2) / size))
            rim = []
            for m in range(7):
                t = math.pi * m / 3
                rim.append((o + Vector((0.0055 * math.cos(t), -0.0007, 0.0055 * math.sin(t))),
                            ((ix + iw * (0.5 + 0.47 * math.cos(t))) / size, 1 - (iy + ih * (0.5 - 0.47 * math.sin(t))) / size)))
            for m in range(6):
                q = [cen, rim[m], rim[m + 1]]
                p.face([v for v, _ in q], [uv for _, uv in q], out=(0, -1, 0))
    m = Matrix.Translation(P(wall, along(wall, c), zc)) @ Matrix.Rotation(math.radians(TURN[wall]), 4, "Z") @ Matrix.Rotation(math.radians(-tilt), 4, "Y")
    return p.build(matrix=m)


# ---------------------------------------------------------------- stages

def split(o, keep):
    d = o.copy()
    d.data = o.data.copy()
    bpy.context.scene.collection.objects.link(d)
    bm = bmesh.new()
    bm.from_mesh(d.data)
    lay = bm.faces.layers.bool["bake"]
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if bool(f[lay]) != keep], context="FACES")
    bm.to_mesh(d.data)
    bm.free()
    return d


def bake_ao(obs):
    sc = bpy.context.scene
    dup = [split(o, True) for o in obs]
    rest = [split(o, False) for o in obs]
    for o in obs:
        o.hide_render = True
    bpy.context.view_layer.update()
    bpy.ops.object.select_all(action="DESELECT")
    for d in dup:
        d.select_set(True)
    bpy.context.view_layer.objects.active = dup[0]
    bpy.ops.object.join()
    j = bpy.context.view_layer.objects.active
    img = bpy.data.images.new("ao", L.ATLAS, L.ATLAS, float_buffer=True)
    img.generated_color = (1, 1, 1, 1)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    j.data.materials.clear()
    j.data.materials.append(mat)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 128
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.12
    bpy.ops.object.bake(type="AO", margin=6)
    a = np.zeros(L.ATLAS * L.ATLAS * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(L.ATLAS, L.ATLAS, 4)[::-1, :, 0])
    for o in [j] + rest:
        bpy.data.objects.remove(o)
    for o in obs:
        o.hide_render = False


def geo():
    global info_size, tape_px, pin_px
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    doc = json.load(open(os.path.join(HERE, "posters.json")))
    info_size, tape_px, pin_px = doc["atlas_size"], doc["tape"]["px"], [q["px"] for q in doc["pins"]]
    slots = {s["node"]: s for s in doc["slots"]}
    root = bpy.data.objects.new("Shell", None)
    bpy.context.collection.objects.link(root)
    root.empty_display_size = 0.2
    w, f, c = walls(), floor(), ceiling()
    t, hinge = trim()
    d, lp, r = door(hinge), lamp(), rug()
    posters = [poster(i, spec, slots[spec[0]]) for i, spec in enumerate(plan.POSTERS)]
    obs = [w, f, c, t, d, lp, r] + posters
    for o in obs:
        o.parent = root
    bpy.context.view_layer.update()
    for o in obs:
        o.data.calc_loop_triangles()
    tri = {o.name: len(o.data.loop_triangles) for o in obs}
    print("TRIS shell", sum(v for k, v in tri.items() if not k.startswith("Poster")), "posters", [v for k, v in tri.items() if k.startswith("Poster")], tri)
    bake_ao([t, d, lp, r])
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material(name, base, normal=None, orm=None, rough=0.5, repeat=False):
    mat = bpy.data.materials[name]
    mat.use_nodes = True
    mat.use_backface_culling = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(file, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", file))
        nd.image.colorspace_settings.name = cs
        nd.extension = "REPEAT" if repeat else "EXTEND"
        return nd

    nt.links.new(tex(base, "sRGB").outputs[0], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = rough
    if normal:
        nm = nt.nodes.new("ShaderNodeNormalMap")
        nt.links.new(tex(normal, "Non-Color").outputs[0], nm.inputs["Color"])
        nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    if orm:
        t = tex(orm, "Non-Color")
        sep = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(t.outputs[0], sep.inputs[0])
        nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
        nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
        grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
        g = nt.nodes.new("ShaderNodeGroup")
        g.node_tree = grp
        nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])


def export():
    """Only the poster atlas changed."""
    bpy.ops.wm.open_mainfile(filepath=os.path.join(HERE, "shell.blend"))
    for im in bpy.data.images:
        im.reload()
    save()


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    material("wallpaper", "shell_wallpaper_basecolor.png", "shell_wallpaper_normal.png", rough=0.9, repeat=True)
    material("floor", "shell_floor_basecolor.png", "shell_floor_normal.png", rough=0.42, repeat=True)
    material("paint", "shell_paint_basecolor.png", "shell_paint_normal.png", "shell_paint_orm.png")
    material("posters", "posters_basecolor.png", rough=0.8)
    for o in bpy.data.objects:
        if o.type == "MESH" and "bake" in o.data.attributes:
            o.data.attributes.remove(o.data.attributes["bake"])
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    save()


def save():
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "shell.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "shell.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final, "export": export}[STAGE]()
