"""Build the window and the street. Run through build.sh:
  blender -b -t 5 --python-exit-code 1 -P build_window.py -- geo|final <workdir>"""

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
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
HW, HH, FY, FW, SY, GY = L.HW, L.HH, L.FRAME_Y, L.FRAME_W, L.SASH_Y, L.GLASS_Y
ZS = L.STREET_Z
ROOM = (0, -3, 0)

# colour, roughness, metallic
INSIDE = {
    "paint": ((.84, .84, .80), .35, 0), "plaster": ((.80, .79, .76), .9, 0), "alu": ((.72, .72, .73), .4, 1),
    "blind": ((.07, .10, .24), .8, 0), "pine": ((.62, .42, .22), .5, 0), "enamel": ((.86, .84, .78), .3, 0),
    "dark": ((.03, .03, .03), 1, 0), "brass": ((.70, .56, .30), .35, 1), "valve": ((.88, .88, .86), .45, 0),
    "terracotta": ((.55, .25, .13), .85, 0), "soil": ((.06, .045, .03), 1, 0), "cactus": ((.13, .30, .10), .6, 0),
    "toy_red": ((.62, .04, .03), .3, 0), "toy_win": ((.03, .04, .05), .1, 0), "tyre": ((.02, .02, .02), .8, 0),
    "fabric": ("curtain_print.png", .95, 0),
}
# colour, second colour, kind, scale
STREET = {
    "asphalt": ((.050, .050, .052), (.085, .083, .080), "noise", 9), "slabs": ((.24, .23, .22), (.10, .10, .10), "brick", (.35, .35)),
    "kerb": ((.27, .26, .25), (.20, .20, .20), "noise", 4), "grass": ((.018, .042, .014), (.040, .062, .022), "noise", 5),
    "hedge": ((.010, .028, .010), (.030, .050, .018), "noise", 14), "brick": ((.47, .34, .16), (.20, .16, .10), "brick", (.25, .075)),
    "plinth": ((.20, .20, .20), (.15, .15, .15), "noise", 2), "roof": ((.030, .030, .035), (.05, .04, .04), "noise", 3),
    "wood_red": ((.24, .045, .035), (.15, .03, .025), "boards", .14), "trim": ((.62, .62, .60), None, "flat", 0),
    "post": ((.25, .26, .27), None, "flat", 0), "housing": ((.16, .17, .18), None, "flat", 0),
    "spruce": ((.008, .020, .010), (.015, .03, .015), "noise", 2),
    "sheet": ((.15, .15, .16), None, "flat", 0), "house": ((.45, .40, .30), None, "flat", 0),
    "glow": ((1.0, .62, .22), None, "emit", 1.6), "lit": ((1.0, .75, .45), None, "emit", 2.0),
    "win": ("windows_sheet.png", None, "image", 1.0), "sky": ("sky.png", None, "image", 1.0),
}


class Mesh:
    def __init__(s, dens):
        s.bm = bmesh.new()
        s.mats = []
        s.dens = s.bm.faces.layers.float.new("dens")
        s.fixed = s.bm.faces.layers.int.new("fixed")
        s.grp = s.bm.faces.layers.int.new("grp")
        s.G = 0
        s.atlas = s.bm.loops.layers.uv.new("atlas")
        s.src = s.bm.loops.layers.uv.new("src")
        s.D = dens

    def face(s, pts, mat, see=None, away=None, src=None, uv=None):
        pts = [Vector(p) for p in pts]
        n = geometry.normal(pts)
        c = sum(pts, Vector()) / len(pts)
        if (see is not None and n.dot(Vector(see) - c) < 0) or (away is not None and n.dot(c - Vector(away)) < 0):
            pts, src, uv = pts[::-1], src and src[::-1], uv and uv[::-1]
        f = s.bm.faces.new([s.bm.verts.new(p) for p in pts])
        if mat not in s.mats:
            s.mats.append(mat)
        f.material_index = s.mats.index(mat)
        f.smooth = True
        f[s.dens], f[s.grp] = s.D, s.G
        for i, l in enumerate(f.loops):
            if src:
                l[s.src].uv = src[i]
            if uv:
                l[s.atlas].uv = uv[i]
        f[s.fixed] = 1 if uv else 0
        return f

    def solid(s, faces, mats):
        """Faces of a closed shape, turned outwards; those with no material are left out."""
        t = bmesh.new()
        vs, fs = {}, []
        for pts in faces:
            ks = [tuple(round(c, 6) for c in p) for p in pts]
            ks = [k for i, k in enumerate(ks) if k != ks[i - 1]]
            for k in ks:
                if k not in vs:
                    vs[k] = t.verts.new(k)
            try:
                fs.append(t.faces.new([vs[k] for k in ks]) if len(ks) > 2 else None)
            except ValueError:
                fs.append(None)
        bmesh.ops.recalc_face_normals(t, faces=t.faces)
        for f, m in zip(fs, mats):
            if f and m:
                s.face([v.co.copy() for v in f.verts], m)
        t.free()

    def box(s, x0, x1, y0, y1, z0, z1, mat, skip=""):
        c = ((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2)
        q = {"x": [(x0, y0, z0), (x0, y1, z0), (x0, y1, z1), (x0, y0, z1)], "X": [(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)],
             "y": [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)], "Y": [(x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)],
             "z": [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0)], "Z": [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]}
        for k, pts in q.items():
            if k not in skip:
                s.face(pts, mat, away=c)

    def prism(s, poly, axis, a, b, mat, caps=(True, True)):
        """poly in the other two axes, in x, y, z order. mat may be a function of the face's index."""
        n = len(poly)
        P = lambda t, p: {"x": (t, p[0], p[1]), "y": (p[0], t, p[1]), "z": (p[0], p[1], t)}[axis]
        faces = [[P(a, poly[i]), P(a, poly[(i + 1) % n]), P(b, poly[(i + 1) % n]), P(b, poly[i])] for i in range(n)]
        faces += [[P(a, p) for p in poly], [P(b, p) for p in poly]]
        m = [mat(i) if callable(mat) else mat for i in range(n + 2)]
        for i in (0, 1):
            if not caps[i]:
                m[n + i] = None
        s.solid(faces, m)

    def lathe(s, org, axis, prof, n, mat, caps=(False, False), star=1.0, a0=0.0):
        """prof: (radius, distance along the axis). mat may be a list, one per segment."""
        ax = Vector(axis).normalized()
        u = ax.orthogonal().normalized()
        if abs(ax.z) > .9:
            u = Vector((1, 0, 0))
        w = ax.cross(u)
        org = Vector(org)
        rings = []
        for r, h in prof:
            rings.append([org + ax * h + (u * math.cos(a0 + 2 * math.pi * i / n) + w * math.sin(a0 + 2 * math.pi * i / n)) * r * (star if i % 2 else 1) for i in range(n)])
        faces, mats = [], []
        for k in range(len(prof) - 1):
            for i in range(n):
                faces.append([rings[k][i], rings[k][(i + 1) % n], rings[k + 1][(i + 1) % n], rings[k + 1][i]])
                mats.append(mat[k] if isinstance(mat, list) else mat)
        for k, c in ((0, caps[0]), (-1, caps[1])):
            if prof[k][0] > 0:
                faces.append(rings[k])
                mats.append((mat[k] if isinstance(mat, list) else mat) if c else None)
        s.solid(faces, mats)

    def cyl(s, p0, p1, r0, r1, n, mat, caps=(False, False)):
        d = Vector(p1) - Vector(p0)
        s.lathe(p0, d, [(r0, 0), (r1, d.length)], n, mat, caps)

    def obj(s, name, angle=35.0, loc=(0, 0, 0), rot=0.0):
        bm = s.bm
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=2e-5)
        bm.normal_update()
        for e in bm.edges:
            fs = e.link_faces
            e.smooth = len(fs) == 2 and e.calc_face_angle(9) < math.radians(angle)
        for f in bm.faces:
            if f[s.fixed]:
                continue
            a = max(range(3), key=lambda i: abs(f.normal[i]))
            i, j = [k for k in range(3) if k != a]
            for l in f.loops:
                l[s.atlas].uv = (l.vert.co[i] * f[s.dens] + f[s.grp] * 1e4 + (5e3 if f.normal[a] < 0 else 0), l.vert.co[j] * f[s.dens])
        bmesh.ops.triangulate(bm, faces=bm.faces)
        me = bpy.data.meshes.new(name)
        for m in s.mats:
            me.materials.append(bpy.data.materials.get(m) or bpy.data.materials.new(m))
        bm.to_mesh(me)
        bm.free()
        ob = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(ob)
        ob.location, ob.rotation_euler = loc, (0, 0, math.radians(rot))
        return ob


def ring(m, x0, x1, z0, z1, prof, mat):
    """Sweep (distance inwards, y) round a rectangle, mitred."""
    cs = [(x0, z0, 1, 1), (x1, z0, -1, 1), (x1, z1, -1, -1), (x0, z1, 1, -1)]
    see = ((x0 + x1) / 2, -3, (z0 + z1) / 2)
    for i in range(4):
        a, b = cs[i], cs[(i + 1) % 4]
        m.G += 1
        for (d0, y0), (d1, y1) in zip(prof, prof[1:]):
            m.face([(a[0] + a[2] * d0, y0, a[1] + a[3] * d0), (b[0] + b[2] * d0, y0, b[1] + b[3] * d0),
                    (b[0] + b[2] * d1, y1, b[1] + b[3] * d1), (a[0] + a[2] * d1, y1, a[1] + a[3] * d1)], mat, see=see)


def frame():
    m = Mesh(L.DENS * .45)
    for sx in (-1, 1):
        m.face([(sx * HW, 0, -HH), (sx * HW, FY, -HH), (sx * HW, FY, HH), (sx * HW, 0, HH)], "plaster", see=ROOM)
    m.face([(-HW, 0, HH), (HW, 0, HH), (HW, FY, HH), (-HW, FY, HH)], "plaster", see=ROOM)
    m.D = L.DENS
    back = SY + .008
    ring(m, -HW, HW, -HH, HH, [(0, FY), (FW - .005, FY), (FW, FY + .006), (FW, back)], "paint")
    pw, z0, z1 = L.POST_W / 2, -HH + FW, HH - FW
    for xa, ya, xb, yb in ((-pw, back, -pw, FY + .006), (-pw, FY + .006, -pw + .005, FY), (-pw + .005, FY, pw - .005, FY),
                           (pw - .005, FY, pw, FY + .006), (pw, FY + .006, pw, back)):
        m.face([(xa, ya, z0), (xb, yb, z0), (xb, yb, z1), (xa, ya, z1)], "paint", see=((xa + xb) * 20, -3, 0))
    prof = [(0, back), (.004, back), (.004, SY), (.042, SY), (L.SASH_W, SY + .007), (L.SASH_W, GY)]
    for a, b in ((-HW + FW, -pw), (pw, HW - FW)):
        ring(m, a, b, z0, z1, prof, "paint")
    # sill board
    sb, st = L.SILL_Z
    e, y = HW + L.SILL_EAR, L.SILL_Y
    poly = [(0, sb), (y + .005, sb), (y, sb + .006), (y, st - .008), (y + .008, st), (0, st)]
    m.prism(poly, "x", -e, e, lambda i: None if i == 5 else "paint")
    m.face([(-HW, 0, st), (HW, 0, st), (HW, FY, st), (-HW, FY, st)], "paint", see=ROOM)
    # handles
    for sx in (-1, 1):
        x, z = sx * (pw + .023), L.HANDLE_Z
        m.box(x - .012, x + .012, SY - .004, SY, z - .045, z + .035, "alu", skip="Y")
        m.cyl((x, SY - .004, z), (x, SY - .030, z), .007, .006, 8, "alu")
        m.box(x - .007, x + .007, SY - .040, SY - .028, z - .085, z + .009, "alu")
    # roller blind
    by, bz, br = L.BLIND
    m.cyl((-HW + .03, by, bz), (HW - .03, by, bz), br, br, 10, "blind", caps=(True, True))
    for sx in (-1, 1):
        m.box(min(sx * (HW - .03), sx * HW), max(sx * (HW - .03), sx * HW), by - .012, by + .012, bz - .02, bz + .02, "paint", skip="xX"[sx > 0])
    lz = bz - .075
    m.face([(-HW + .045, by + br, bz), (HW - .045, by + br, bz), (HW - .045, by + br, lz), (-HW + .045, by + br, lz)], "blind", see=ROOM)
    m.box(-HW + .045, HW - .045, by + br - .006, by + br + .004, lz - .02, lz, "paint")
    m.cyl((.0, by + br - .006, lz - .02), (.0, by + br - .006, lz - .11), .002, .002, 4, "paint")
    m.lathe((.0, by + br - .006, lz - .135), (0, 0, 1), [(0, 0), (.008, .006), (.008, .018), (.003, .026)], 6, "paint")
    return m.obj("Window_Frame")


def glass():
    m = Mesh(1)
    pw, z = L.POST_W / 2 + L.SASH_W, HH - FW - L.SASH_W
    for a, b in ((-HW + FW + L.SASH_W, -pw), (pw, HW - FW - L.SASH_W)):
        m.face([(a, GY, -z), (b, GY, -z), (b, GY, z), (a, GY, z)], "glass", see=ROOM)
    return m.obj("Window_Glass")


def rod():
    m = Mesh(L.DENS * .8)
    x0, x1 = L.ROD_X
    y, z, r = L.ROD_Y, L.ROD_Z, L.ROD_R
    m.cyl((x0, y, z), (x1, y, z), r, r, 10, "pine")
    ball = [(0, -.004), (.008, 0), (.011, .006), (.019, .016), (.021, .026), (.016, .038), (0, .044)]
    m.lathe((x0, y, z), (-1, 0, 0), ball, 10, "pine")
    m.lathe((x1, y, z), (1, 0, 0), ball, 10, "pine")
    for x in (-.76, 0.0):
        m.box(x - .006, x + .006, y, 0, z - r - .008, z - r + .002, "pine", skip="Y")
        m.box(x - .014, x + .014, -.005, 0, z - .04, z + .02, "pine", skip="Y")
    return m.obj("Curtain_Rod")


def cloth(c, u, z, fine):
    """The hanging curtain as a function of u across the cloth and z."""
    xa, xb, wf, n, seed = c
    s = [seed * 1.7 + i * 2.39 for i in range(8)]
    zr = z - L.ROD_Z
    v = (L.CURTAIN_Z[0] - z) / (L.CURTAIN_Z[0] - L.CURTAIN_Z[1])
    step = lambda a, b, t: (lambda q: q * q * (3 - 2 * q))(np.clip((t - a) / (b - a), 0, 1))
    env = .32 + .18 * step(.012, .03, zr) + .68 * step(-.02, -.20, zr)
    lam = abs(xb - xa) / n
    th = 2 * math.pi * (n * u + .25) + (.3 + .6 * v) * np.sin(1.7 * math.pi * v + s[0]) + .45 * np.sin(2 * math.pi * 1.3 * u + 3 * v + s[1])
    amp = .88 + .14 * np.sin(2 * math.pi * 2.3 * u + s[2]) + .08 * np.sin(2 * math.pi * 5.1 * u + 2 * v + s[3])
    full = min(.5 * lam * math.sqrt(max((wf / abs(xb - xa)) ** 2 - 1, .1)) * .5, L.FOLD_MAX)
    spread = 1 + .16 * step(.1, 1, v) + .02 * np.sin(4 * v + s[4])
    x = xa + (xb - xa) * spread * u - .08 * lam * np.sign(xb - xa) * np.sin(2 * th) * env
    amp = amp * (1 + .25 * step(.08, .55, v) * np.sin(th / 2 + s[6]) * np.sin(th))
    y = L.ROD_Y + full * amp * env * np.sin(th) + .004 * np.sin(2 * math.pi * (.8 * u + .6 * v) + s[5]) * step(0, .3, v)
    y = y - (L.ROD_R + .003) * np.exp(-(zr / .013) ** 2)
    zz = z + v * .006 * np.sin(th + 1)
    if fine:
        a, b = u * wf, v * 1.4
        d = .0007 * (np.sin(a * 190 + 9 * np.sin(b * 7 + s[6])) + .7 * np.sin(a * 310 + b * 23 + s[7]) + .6 * np.sin(b * 95 + 5 * np.sin(a * 31)))
        for vc in (.34, .67):  # creases from lying folded
            d -= .0012 * np.exp(-((v - vc) * 1.4 / .004) ** 2)
        d += .0008 * step(.972, .976, v) - .0006 * np.exp(-((v - .974) * 1.4 / .0015) ** 2)
        d += .0006 * step(.036, .032, v)
        y = y - d
    return x, y, zz


def curtain(name, hi):
    c = L.CURTAINS[name]
    z0, z1 = L.CURTAIN_Z
    if hi:
        us, zs = np.linspace(0, 1, c[3] * 36 + 1), np.linspace(z0, z1, 420)
    else:
        us = np.linspace(0, 1, c[3] * 10 + 1)
        zs = np.array([z0, L.ROD_Z + .013, L.ROD_Z - .013, L.ROD_Z - .07, L.ROD_Z - .19] + list(np.linspace(L.ROD_Z - .40, z1, 8)))
    U, Z = np.meshgrid(us, zs)
    X, Y, ZZ = cloth(c, U, Z, hi)
    m = Mesh(L.DENS)
    V = (z0 - Z) / (z0 - z1)
    vs = [[m.bm.verts.new((X[j, i], Y[j, i], ZZ[j, i])) for i in range(len(us))] for j in range(len(zs))]
    k, h = c[2] * L.DENS, (z0 - z1) * L.DENS
    for j in range(len(zs) - 1):
        for i in range(len(us) - 1):
            q = [(j, i), (j + 1, i), (j + 1, i + 1), (j, i + 1)]
            if c[1] < c[0]:
                q = q[::-1]
            f = m.bm.faces.new([vs[a][b] for a, b in q])
            f.smooth, f[m.fixed], f[m.dens] = True, 1, L.DENS
            for l, (a, b) in zip(f.loops, q):
                l[m.atlas].uv = (U[a, b] * k, (1 - V[a, b]) * h)
                l[m.src].uv = (U[a, b] * c[2] * 1000 / L.PRINT[0], 1 - V[a, b])
    m.mats.append("fabric")
    return m.obj(name + ("_hi" if hi else ""), angle=180)


def radiator():
    m = Mesh(L.DENS * .8)
    x0, x1 = L.RAD_X
    z0, z1 = L.RAD[2], L.RAD[3]
    yf, p = -L.RAD[4], L.RAD_PITCH
    n = round((x1 - x0 - .02) / p)
    p = (x1 - x0 - .02) / n
    g = .006
    xs = [(x0, g)]
    for i in range(n):
        a = x0 + .01 + i * p
        xs += [(a + .004, g), (a + .011, 0), (a + p - .011, 0), (a + p - .004, g)]
    xs.append((x1, g))
    rows = [(z0, 1), (z0 + .028, 1), (z0 + .040, 0), (z1 - .052, 0), (z1 - .040, 1), (z1, 1)]
    for (za, ea), (zb, eb) in zip(rows, rows[1:]):
        for (xa, ga), (xb, gb) in zip(xs, xs[1:]):
            if ea and eb and 0 < xs.index((xa, ga)) < len(xs) - 2:
                continue
            ya = [yf + (g if e else q) for e, q in ((ea, ga), (ea, gb), (eb, gb), (eb, ga))]
            m.face([(xa, ya[0], za), (xb, ya[1], za), (xb, ya[2], zb), (xa, ya[3], zb)], "enamel", see=(0, -3, (za + zb) / 2))
    for za, zb in ((z0, z0 + .028), (z1 - .040, z1)):
        m.face([(xs[1][0], yf + g, za), (xs[-2][0], yf + g, za), (xs[-2][0], yf + g, zb), (xs[1][0], yf + g, zb)], "enamel", see=ROOM)
    yb = yf + .026
    m.face([(x0, yf + g, z1), (x1, yf + g, z1), (x1, yb, z1), (x0, yb, z1)], "enamel", see=(0, 0, 9))
    for x in (x0, x1):
        m.face([(x, yf + g, z0), (x, yb, z0), (x, yb, z1), (x, yf + g, z1)], "enamel", see=(x * 9, -1, 0))
    m.D = L.DENS * .4
    m.box(x0, x1, -.050, -.026, z0, z1, "enamel", skip="Yz")
    m.face([(x0, yb, z1 - .05), (x1, yb, z1 - .05), (x1, -.050, z1 - .05), (x0, -.050, z1 - .05)], "dark", see=(0, 0, 9))
    m.D = L.DENS
    vx, vy, vz = L.VALVE
    m.cyl((x1, vy, vz), (vx + .012, vy, vz), .010, .010, 8, "brass")
    m.cyl((vx, vy, vz - .020), (vx, vy, vz + .014), .011, .011, 8, "brass", caps=(False, True))
    m.lathe((vx + .010, vy, vz), (1, 0, 0), [(.013, 0), (.020, .005), (.022, .030), (.020, .050), (.016, .058), (0, .058)], 12, "valve")
    jog = [(vx, vz - .020), (vx, vz - .30), (vx + .045, vz - .40), (vx + .045, L.FLOOR)]
    for (xa, za), (xb, zb) in zip(jog, jog[1:]):
        m.cyl((xa, vy, za), (xb, vy, zb), .0075, .0075, 6, "enamel")
    rx, ry, rz = L.RETURN
    m.cyl((x1, ry, rz), (rx, ry, rz), .009, .009, 6, "brass")
    m.lathe((rx, ry, rz), (0, 0, 1), [(0, .013), (.011, .009), (.011, -.012), (.0075, -.018)], 6, "brass")
    m.cyl((rx, ry, rz - .018), (rx, ry, L.FLOOR), .0075, .0075, 6, "enamel")
    for x, y in ((vx + .045, vy), (rx, ry)):
        m.lathe((x, y, L.FLOOR), (0, 0, 1), [(.020, 0), (.020, .004), (.010, .009)], 8, "enamel")
    return m.obj("Radiator", angle=28)


def cactus():
    m = Mesh(L.DENS)
    m.lathe((0, 0, 0), (0, 0, 1), [(.040, 0), (.050, .010), (.046, .010), (.040, .004)], 12, "terracotta")
    m.lathe((0, 0, .004), (0, 0, 1), [(.033, 0), (.046, .064), (.050, .064), (.050, .078), (.044, .078), (.043, .070), (0, .070)], 12,
            ["terracotta"] * 5 + ["soil"])
    body = [(.014, .066), (.024, .085), (.027, .125), (.025, .165), (.018, .188), (0, .196)]
    m.lathe((0, 0, 0), (0, 0, 1), body, 16, "cactus", star=.78)
    m.lathe((.026, .008, .098), (.7, .2, .6), [(.008, -.012), (.013, .004), (.012, .022), (0, .032)], 8, "cactus", star=.8)
    return m.obj("Sill_Cactus", loc=(L.CACTUS[0], L.CACTUS[1], L.SILL_Z[1]), angle=75)


def toy_car():
    m = Mesh(L.DENS * 1.5)
    w = .0155
    body = [(-.038, .005), (.038, .005), (.038, .014), (.036, .017), (.016, .0185), (-.036, .0175), (-.038, .014)]
    m.prism(body, "y", -w, w, "toy_red")
    top = [(.013, .0185), (.004, .0275), (-.033, .0275), (-.036, .0175)]
    m.prism(top, "y", -w + .002, w - .002, lambda i: "toy_red" if i == 1 else None if i == 3 else "toy_win")
    for x in (-.024, .023):
        for sy in (-1, 1):
            m.cyl((x, sy * (w - .004), .006), (x, sy * (w + .001), .006), .006, .006, 8, "tyre", caps=(False, True))
    return m.obj("Sill_Car", loc=(L.CAR[0], L.CAR[1], L.SILL_Z[1]), rot=L.CAR[2], angle=30)


# ---------------------------------------------------------------- the street

def cell(i, n=8):
    """Corners of a picture in windows_sheet.png, from bottom left, counter-clockwise."""
    c, r = i % 4, i // 4
    e = .004
    return [(c / 4 + e, 1 - (r + 1) / 2 + e), ((c + 1) / 4 - e, 1 - (r + 1) / 2 + e), ((c + 1) / 4 - e, 1 - r / 2 - e), (c / 4 + e, 1 - r / 2 - e)]


def pane(m, x, y, z, w, h, pic, ax="x"):
    """A window on a wall, from the sheet. ax is the direction it is wide in."""
    a, b = (x - w / 2, x + w / 2) if ax == "x" else (y - w / 2, y + w / 2)
    P = (lambda t, zz: (t, y, zz)) if ax == "x" else (lambda t, zz: (x, t, zz))
    m.face([P(a, z), P(b, z), P(b, z + h), P(a, z + h)], "win", see=(0, 0, 0), src=cell(pic))


def zones(m, fn, dens=(7, 14, 1, 14, 7)):
    xs = (-L.WORLD_R, -45, -14, 14, 45, L.WORLD_R)
    D = m.D
    for a, b, d in zip(xs, xs[1:], dens):
        m.D = D if d == 1 else d
        fn(a, b)
    m.D = D


def ground(m):
    O = (0, 0, 0)
    q = lambda mat, y0, y1, z: (lambda a, b: m.face([(a, y0, z), (b, y0, z), (b, y1, z), (a, y1, z)], mat, see=(0, 0, 9)))
    k = ZS + L.KERB
    zones(m, q("grass", L.GARDEN_Y[0], L.GARDEN_Y[1], k))
    zones(m, q("grass", *L.HEDGE_Y, k))
    zones(m, q("slabs", L.PAVE_Y[0], L.PAVE_Y[1] - .15, k))
    zones(m, q("kerb", L.PAVE_Y[1] - .15, L.PAVE_Y[1], k))
    zones(m, q("asphalt", *L.ROAD_Y, ZS))
    zones(m, lambda a, b: m.face([(a, L.ROAD_Y[1], ZS), (b, L.ROAD_Y[1], ZS), (b, L.ROAD_Y[1], k), (a, L.ROAD_Y[1], k)], "kerb", see=O))
    zones(m, q("kerb", L.PAVE2_Y[0], L.PAVE2_Y[0] + .15, k))
    zones(m, q("slabs", L.PAVE2_Y[0] + .15, L.PAVE2_Y[1], k))
    y0, y1 = L.PAVE2_Y[1], L.FLATS[2] + 1
    for a, b, d in ((-L.WORLD_R, -36, 5), (-36, 24, 16), (24, L.WORLD_R, 5)):
        m.D = d
        q("grass", y0, y1, k)(a, b)
    m.D = 3
    q("grass", y1, L.WORLD_R, k)(-L.WORLD_R, L.WORLD_R)
    # hedge on our side: its top and the side towards the house
    h = k + L.HEDGE_H
    m.D = L.STREET_DENS
    zones(m, q("hedge", L.HEDGE_Y[0] + .08, L.HEDGE_Y[1], h))
    zones(m, lambda a, b: m.face([(a, L.HEDGE_Y[0], k), (b, L.HEDGE_Y[0], k), (b, L.HEDGE_Y[0] + .08, h), (a, L.HEDGE_Y[0] + .08, h)], "hedge", see=O))
    # the sheet metal sill outside the window
    m.D = 300
    m.face([(-HW - .02, L.WALL - .03, -HH + .04), (HW + .02, L.WALL - .03, -HH + .04), (HW + .02, L.WALL + .06, -HH + .012), (-HW - .02, L.WALL + .06, -HH + .012)],
           "sheet", see=(0, 0, 9))


def lamp(m, x, yl, zl, yp):
    k = ZS + L.KERB
    d = yl - yp
    m.D = 40
    top = zl - .35
    m.cyl((x, yp, k), (x, yp, top), .075, .05, 4, "post")
    m.cyl((x, yp, top), (x, yp + .12 * d, zl + .02), .034, .034, 3, "post")
    m.cyl((x, yp + .12 * d, zl + .02), (x, yl - .28 * (1 if d > 0 else -1), zl + .11), .034, .034, 3, "post")
    m.box(x - .12, x + .12, yl - .33, yl + .33, zl + .03, zl + .15, "housing", skip="z")
    m.box(x - .10, x + .10, yl - .28, yl + .28, zl - .04, zl + .03, "glow", skip="Z")
    m.D = L.STREET_DENS


def lamps():
    """Where they shine, and whether that one is seen."""
    out = []
    for x, yl, zl, yp in (L.LAMP_A, L.LAMP_B):
        out += [(x + k * L.LAMP_STEP, yl, zl, yp, abs(k) < 2) for k in (-2, -1, 0, 1, 2)]
    return out


def far_side(m):
    k = ZS + L.KERB
    x0, x1, yf, _ = L.FLATS
    y0 = L.PAVE2_Y[1]
    m.D = 14
    m.box(x0 - 30, 21, y0 + .15, y0 + .75, k, k + .85, "hedge", skip="zY")
    m.D = L.STREET_DENS


def flats(m):
    x0, x1, y, h = L.FLATS
    k = ZS + L.KERB
    O = (0, 0, 0)
    m.D = 44
    m.face([(x0, y, k + .5), (x1, y, k + .5), (x1, y, k + h), (x0, y, k + h)], "brick", see=O)
    m.face([(x0, y, k), (x1, y, k), (x1, y, k + .5), (x0, y, k + .5)], "plinth", see=O)
    m.D = 20
    m.box(x0 - .3, x1 + .3, y - .45, y + .1, k + h, k + h + .28, "roof", skip="YZ")
    m.D = 44
    units = round((x1 - x0) / L.FLATS_UNIT)
    # The few that are lit: unit, floor, column. The rest are dark, some with the blind down.
    lit = {(1, 2, 0): 4, (2, 1, 2): 2, (3, 2, 2): 4, (0, 1, 1): 4, (1, 0, 3): 5}
    for u in range(units):
        ux = x0 + u * L.FLATS_UNIT
        pane(m, ux + 5, y - .03, k + .05, 1.15, 2.15, 7)
        for f in (1, 2):
            pane(m, ux + 5, y - .03, k + 2.7 + 2.8 * (f - 1), 1.2, 1.5, 6 if (u, f) == (2, 1) else 0)
        for f in range(3):
            for i, wx in enumerate((1.4, 3.2, 6.8, 8.6)):
                pane(m, ux + wx, y - .03, k + 1.0 + 2.8 * f, 1.25, 1.3, lit.get((u, f, i), (u + 2 * f + i) % 3 == 0))


def house(m, x0, x1, y0, y1, pics, wall="wood_red"):
    k = ZS + L.KERB
    O = (0, 0, 0)
    hw, ym = 3.0, (y0 + y1) / 2
    rz = k + hw + (ym - y0) * .78
    gx, sg = (x0, -1) if x0 > 0 else (x1, 1)  # the gable that faces the window
    m.D = 40
    m.face([(x0, y0, k + .4), (x1, y0, k + .4), (x1, y0, k + hw), (x0, y0, k + hw)], wall, see=O)
    m.face([(x0, y0, k), (x1, y0, k), (x1, y0, k + .4), (x0, y0, k + .4)], "plinth", see=O)
    m.D = 28
    m.face([(gx, y0, k), (gx, y1, k), (gx, y1, k + hw), (gx, ym, rz), (gx, y0, k + hw)], wall, see=O)
    e = .45
    ez, ex = k + hw - e * .78, gx + sg * e
    m.face([(x0 - e, y0 - e, ez), (x1 + e, y0 - e, ez), (x1 + e, ym, rz), (x0 - e, ym, rz)], "roof", see=O)
    m.face([(ex, y0 - e, ez), (ex, ym, rz), (ex, y1 + e, ez), (ex, y1 + e, ez - .16), (ex, ym, rz - .16), (ex, y0 - e, ez - .16)], "trim", see=O)
    m.face([(x0 - e, y0 - e, ez), (x1 + e, y0 - e, ez), (x1 + e, y0 - e, ez - .14), (x0 - e, y0 - e, ez - .14)], "trim", see=O)
    m.box((x0 + x1) / 2 + 1, (x0 + x1) / 2 + 1.7, ym - .2, ym + .5, rz - .6, rz + .7, "plinth", skip="zY")
    m.D = 40
    for wx, wz, w, h, pic in pics[0]:
        pane(m, x0 + wx, y0 - .03, k + wz, w, h, pic)
    for wy, wz, w, h, pic in pics[1]:
        pane(m, gx + sg * .03, y0 + wy, k + wz, w, h, pic, ax="y")


def spruce(m, x, y, h, r):
    m.D = 8
    k = ZS + L.KERB
    m.lathe((x, y, k), (0, 0, 1), [(0, .5), (r, .9), (r * .55, h * .45), (r * .7, h * .47), (0, h)], 6, "spruce", a0=x)


def sky(m):
    R = L.WORLD_R
    az = [math.radians(-8 + 196 * i / 14) for i in range(15)]
    el = [-4, 5, 14, 30, 50, 70, 90]
    P = lambda a, e: (R * math.cos(math.radians(e)) * math.cos(a), R * math.cos(math.radians(e)) * math.sin(a), R * math.sin(math.radians(e)))
    sv = lambda e: (e + 4) / 18 * .5 if e <= 14 else .5 + (e - 14) / 76 * .5
    for j in range(len(el) - 1):
        low = el[j + 1] <= 14
        for i in range(14):
            u0, u1 = 1 - i / 14, 1 - (i + 1) / 14
            sx, sy = (1950 / 14, 150 / 2) if low else (560 / 14, 50)
            uv = [(i * sx, j * sy), ((i + 1) * sx, j * sy), ((i + 1) * sx, (j + 1) * sy), (i * sx, (j + 1) * sy)]
            if not low:
                uv = [(a, b + 100) for a, b in uv]
            m.face([P(az[i], el[j]), P(az[i + 1], el[j]), P(az[i + 1], el[j + 1]), P(az[i], el[j + 1])], "sky", see=(0, 0, 0),
                   src=[(u0, sv(el[j])), (u1, sv(el[j])), (u1, sv(el[j + 1])), (u0, sv(el[j + 1]))], uv=uv)


def street():
    m = Mesh(L.STREET_DENS)
    ground(m)
    for *l, seen in lamps():
        if seen:
            lamp(m, *l)
    far_side(m)
    flats(m)
    x0, x1, y0, y1 = L.VILLA
    house(m, x0, x1, y0, y1, ([(2.0, 1.0, 1.25, 1.3, 2), (4.6, .25, 1.0, 2.1, 7), (7.0, 1.0, 1.25, 1.3, 1)], [(4.0, 3.5, 1.1, 1.2, 0)]))
    for x, yy, h, r in ((7.6, 23, 9, 1.9), (21.5, 26, 11, 2.2), (26, 24, 9, 2.1), (33, 28, 12, 2.5), (-37, 24, 11, 2.2), (-42, 27, 12, 2.4), (-50, 22, 9, 2)):
        spruce(m, x, yy, h, r)
    sky(m)
    return m.obj("Street", angle=40)


# ---------------------------------------------------------------- baking

def node_mat(name, spec, inside):
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    N = lambda t: nt.nodes.new("ShaderNode" + t)
    link = nt.links.new

    def image(fn):
        uv = N("UVMap")
        uv.uv_map = "src"
        t = N("TexImage")
        t.image = bpy.data.images.load(os.path.join(WORK, fn), check_existing=True)
        link(uv.outputs[0], t.inputs[0])
        return t

    if inside:
        col, rough, metal = spec
        b = N("BsdfPrincipled")
        b.inputs["Roughness"].default_value = rough
        b.inputs["Emission Color"].default_value = (metal, metal, metal, 1)
        b.inputs["Emission Strength"].default_value = 1
        if isinstance(col, str):
            link(image(col).outputs[0], b.inputs["Base Color"])
        elif name == "pine":
            co, mp, ns, mix = N("TexCoord"), N("Mapping"), N("TexNoise"), N("MixRGB")
            mp.inputs["Scale"].default_value = (6, 90, 90)
            ns.inputs["Scale"].default_value = 3
            link(co.outputs["Object"], mp.inputs[0])
            link(mp.outputs[0], ns.inputs[0])
            link(ns.outputs[0], mix.inputs[0])
            mix.inputs[1].default_value = (col[0] * .7, col[1] * .65, col[2] * .6, 1)
            mix.inputs[2].default_value = (col[0] * 1.15, col[1] * 1.15, col[2] * 1.1, 1)
            link(mix.outputs[0], b.inputs["Base Color"])
        else:
            b.inputs["Base Color"].default_value = (*col, 1)
        link(b.outputs[0], out.inputs[0])
        return mat
    col, col2, kind, scale = spec
    if kind in ("emit", "image"):
        e = N("Emission")
        e.inputs[1].default_value = scale
        if kind == "image":
            link(image(col).outputs[0], e.inputs[0])
        else:
            e.inputs[0].default_value = (*col, 1)
        link(e.outputs[0], out.inputs[0])
        return mat
    b = N("BsdfDiffuse")
    if kind == "flat":
        b.inputs[0].default_value = (*col, 1)
    else:
        co, mix = N("TexCoord"), N("MixRGB")
        mix.inputs[1].default_value, mix.inputs[2].default_value = (*col, 1), (*col2, 1)
        if kind in ("noise", "bark"):
            t = N("TexNoise")
            t.inputs["Scale"].default_value = scale
            t.inputs["Detail"].default_value = 6
            ramp = N("MapRange")
            ramp.inputs[1].default_value, ramp.inputs[2].default_value = (.58, .66) if kind == "bark" else (.35, .7)
            link(co.outputs["Object"], t.inputs[0])
            link(t.outputs[0], ramp.inputs[0])
            link(ramp.outputs[0], mix.inputs[0])
        elif kind == "boards":
            mp, t = N("Mapping"), N("TexWave")
            mp.inputs["Scale"].default_value = (1 / scale, 0, 0)
            t.inputs["Scale"].default_value = 1
            link(co.outputs["Object"], mp.inputs[0])
            link(mp.outputs[0], t.inputs[0])
            ramp = N("MapRange")
            ramp.inputs[1].default_value, ramp.inputs[2].default_value = .0, .25
            link(t.outputs[0], ramp.inputs[0])
            link(ramp.outputs[0], mix.inputs[0])
            mix.inputs[1].default_value, mix.inputs[2].default_value = (*col2, 1), (*col, 1)
        else:
            mp, t = N("Mapping"), N("TexBrick")
            flat = name == "slabs"
            mp.inputs["Rotation"].default_value = (0, 0, 0) if flat else (math.radians(90), 0, 0)
            t.offset = .5
            t.inputs["Scale"].default_value = 1
            t.inputs["Mortar Size"].default_value = .008 if flat else .012
            t.inputs["Brick Width"].default_value, t.inputs["Row Height"].default_value = scale
            t.inputs["Color1"].default_value = (*col, 1)
            t.inputs["Color2"].default_value = (col[0] * .8, col[1] * .8, col[2] * .82, 1)
            t.inputs["Mortar"].default_value = (*col2, 1)
            link(co.outputs["Object"], mp.inputs[0])
            link(mp.outputs[0], t.inputs[0])
            mix = t
        link(mix.outputs[0], b.inputs[0])
    link(b.outputs[0], out.inputs[0])
    return mat


def pack(obs, margin):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
        o.data.uv_layers.active = o.data.uv_layers["atlas"]
    bpy.context.view_layer.objects.active = obs[0]
    before = uv_area(obs)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=margin, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")
    after = uv_area(obs)
    print("PACK", obs[0].name, "scale of the nominal density %.3f" % (math.sqrt(after / before) * L.SIZE), "fill %.2f" % after)


def uv_area(obs):
    a = 0.0
    for o in obs:
        uv = np.zeros(len(o.data.loops) * 2)
        o.data.uv_layers["atlas"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for p in o.data.polygons:
            q = uv[p.loop_start:p.loop_start + p.loop_total]
            a += abs(np.sum(q[:, 0] * np.roll(q[:, 1], -1) - np.roll(q[:, 0], -1) * q[:, 1])) / 2
    return a


def bake(obs, kind, name, samples, active=None, clear=True, img=None, size=L.SIZE, **kw):
    sc = bpy.context.scene
    img = img or bpy.data.images.new(name, size, size, float_buffer=True, alpha=False)
    img.colorspace_settings.name = "Non-Color"
    for o in ([active] if active else obs):
        for mat in o.data.materials:
            nd = mat.node_tree.nodes.get("BAKE") or mat.node_tree.nodes.new("ShaderNodeTexImage")
            nd.name = "BAKE"
            nd.image = img
            mat.node_tree.nodes.active = nd
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = active or obs[0]
    sc.cycles.samples = samples
    bpy.ops.object.bake(type=kind, margin=8, use_clear=clear, **kw)
    a = np.zeros(size * size * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, name + ".npy"), a.reshape(size, size, 4)[::-1, :, :3])
    print("BAKED", name)
    return img


def plane(name, pts, mat, hole=None):
    m = Mesh(1)
    if hole:
        (a, b, c, d), (e, f, g, h) = pts, hole
        for q in ((a, b, f, e), (b, c, g, f), (c, d, h, g), (d, a, e, h)):
            m.face(q, mat)
    else:
        m.face(pts, mat)
    return m.obj(name)


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.unit_settings.system = "METRIC"
    sc.render.engine = "CYCLES"
    sc.render.threads_mode, sc.render.threads = "FIXED", 5
    sc.world = bpy.data.worlds.new("w")
    only = sys.argv[-1] if sys.argv[-1] in ("inside", "street") else ""
    ins = [frame(), rod(), curtain("Curtain_L", False), curtain("Curtain_R", False), radiator(), cactus(), toy_car()]
    gl = glass()
    st = street()
    root = bpy.data.objects.new("Window", None)
    sc.collection.objects.link(root)
    root.empty_display_size = .2
    for o in ins + [gl, st]:
        o.parent = root
    for n, s in INSIDE.items():
        node_mat(n, s, True)
    for n, s in STREET.items():
        if n in bpy.data.materials or n in ("house", "lit"):
            node_mat(n, s, False)
    bpy.context.view_layer.update()
    tri = lambda o: sum(len(p.vertices) - 2 for p in o.data.polygons)
    print("TRIS", {o.name: tri(o) for o in ins + [gl, st]}, "inside", sum(tri(o) for o in ins + [gl]), "street", tri(st))
    pack(ins, .003)
    pack([st], .003)
    # the sky on its own while baking, so that it does not shut the world's light out
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="DESELECT")
    bpy.ops.object.mode_set(mode="OBJECT")
    far = [i for i, mt in enumerate(st.data.materials) if mt.name == "sky"]
    for f in st.data.polygons:
        f.select = f.material_index in far
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.separate(type="SELECTED")
    bpy.ops.object.mode_set(mode="OBJECT")
    dome = next(o for o in bpy.context.selected_objects if o is not st)
    dome.name = "H_Sky"
    dome.visible_diffuse = dome.visible_shadow = dome.visible_glossy = False

    # what the room and our own house hide and light, for the bakes only
    x0, x1 = L.ROOM_X
    helpers = [
        plane("H_wall", [(x0, 0, L.FLOOR), (x1, 0, L.FLOOR), (x1, 0, L.CEIL), (x0, 0, L.CEIL)], "house", [(-HW, 0, -HH), (HW, 0, -HH), (HW, 0, HH), (-HW, 0, HH)]),
        plane("H_floor", [(x0, 0, L.FLOOR), (x1, 0, L.FLOOR), (x1, -2, L.FLOOR), (x0, -2, L.FLOOR)], "house"),
        plane("H_side", [(x0, 0, L.FLOOR), (x0, -2, L.FLOOR), (x0, -2, L.CEIL), (x0, 0, L.CEIL)], "house"),
        plane("H_ceil", [(x0, 0, L.CEIL), (x1, 0, L.CEIL), (x1, -2, L.CEIL), (x0, -2, L.CEIL)], "house"),
    ]
    hm = Mesh(1)
    hm.box(-22, 22, -12, L.WALL, ZS, 4.6, "house", skip="z")
    for x in (-9.5, -3.2, .2, 6.5):
        hm.face([(x - .7, L.WALL + .02, L.FLOOR - 2.1), (x + .7, L.WALL + .02, L.FLOOR - 2.1), (x + .7, L.WALL + .02, L.FLOOR - .9), (x - .7, L.WALL + .02, L.FLOOR - .9)],
                "lit", see=(0, 9, 0))
    helpers.append(hm.obj("H_house"))
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))

    if only != "street":
        st.hide_render = gl.hide_render = dome.hide_render = True
        sc.world.light_settings.distance = .30
        bake(ins, "DIFFUSE", "in_color", 1, pass_filter={"COLOR"})
        bake(ins, "ROUGHNESS", "in_rough", 1)
        bake(ins, "EMIT", "in_metal", 1)
        bake(ins, "AO", "in_ao", 96)
        img = None
        for n in L.CURTAINS:
            hi = curtain(n, True)
            lo = bpy.data.objects[n]
            bpy.context.view_layer.update()
            img = bake([hi, lo], "NORMAL", "in_normal", 1, active=lo, clear=img is None, img=img, use_selected_to_active=True, cage_extrusion=.006,
                       max_ray_distance=.02)
            bpy.data.objects.remove(hi)
        st.hide_render = gl.hide_render = dome.hide_render = False
    if only != "inside":
        for o in ins + helpers[:4]:
            o.hide_render = True
        for i, (x, yl, zl, yp, near) in enumerate(lamps()):
            ld = bpy.data.lights.new("sodium", "SPOT")
            ld.energy, ld.color = 2600, L.SODIUM
            ld.spot_size, ld.spot_blend, ld.shadow_soft_size = math.radians(155), .5, .15
            lo = bpy.data.objects.new("H_lamp%d" % i, ld)
            sc.collection.objects.link(lo)
            lo.location = (x, yl, zl - .12)
        sc.world.use_nodes = True
        bg = sc.world.node_tree.nodes["Background"]
        bg.inputs[0].default_value, bg.inputs[1].default_value = (.012, .017, .034, 1), 1.0
        sc.cycles.use_denoising = True
        sc.cycles.max_bounces = 3
        bake([st, dome], "EMIT", "st_emit", 1, size=L.STREET_SIZE)
        bake([st, dome], "COMBINED", "st_lit", int(os.environ.get("STREET_SAMPLES", 192)), size=L.STREET_SIZE)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    bpy.ops.object.select_all(action="DESELECT")
    for n in ("H_Sky", "Street"):
        bpy.data.objects[n].select_set(True)
    bpy.context.view_layer.objects.active = bpy.data.objects["Street"]
    bpy.ops.object.join()
    for o in list(bpy.data.objects):
        if o.name.startswith("H_"):
            bpy.data.objects.remove(o)
    for m in list(bpy.data.materials):
        bpy.data.materials.remove(m)
    tex = os.path.join(HERE, "textures")

    def new(name, files):
        mat = bpy.data.materials.new(name)
        mat.use_nodes = True
        nt = mat.node_tree
        ts = []
        for f, cs in files:
            nd = nt.nodes.new("ShaderNodeTexImage")
            nd.image = bpy.data.images.load(os.path.join(tex, f))
            nd.image.colorspace_settings.name = cs
            ts.append(nd)
        return mat, nt, nt.nodes["Principled BSDF"], ts

    win, nt, b, (col, nrm, orm) = new("window", (("window_basecolor.png", "sRGB"), ("window_normal.png", "Non-Color"), ("window_orm.png", "Non-Color")))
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
    win.use_backface_culling = False

    gl = bpy.data.materials.new("glass")
    gl.use_nodes = True
    b = gl.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (.55, .68, .72, 1)
    b.inputs["Alpha"].default_value = .10
    b.inputs["Roughness"].default_value = .04
    gl.surface_render_method = "BLENDED"
    gl.use_backface_culling = False

    st, nt, b, (col, em) = new("street", (("street_basecolor.png", "sRGB"), ("street_emissive.png", "sRGB")))
    nt.links.new(col.outputs[0], b.inputs["Base Color"])
    nt.links.new(em.outputs[0], b.inputs["Emission Color"])
    b.inputs["Emission Strength"].default_value = 1
    b.inputs["Roughness"].default_value = 1
    b.inputs["Specular IOR Level"].default_value = 0
    st.use_backface_culling = True

    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        me = o.data
        me.materials.clear()
        me.materials.append({"Window_Glass": gl, "Street": st}.get(o.name, win))
        me.polygons.foreach_set("material_index", [0] * len(me.polygons))
        me.uv_layers.remove(me.uv_layers["src"])
        for a in ("dens", "fixed", "grp"):
            if a in me.attributes:
                me.attributes.remove(me.attributes[a])
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "window.glb"), export_format="GLB", export_tangents=True, export_animations=False, export_yup=True,
                              export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "window.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
