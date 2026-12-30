"""Build the RQ-2102. Run through build.sh:
  blender -b --python-exit-code 1 -P build_rq2102.py -- geo|final <workdir>"""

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
NAME = "rq2102"
RECTS, _ = L.pack()
SIDES = (("left", Vector((-1, 0, 0))), ("right", Vector((1, 0, 0))), ("front", Vector((0, -1, 0))), ("back", Vector((0, 1, 0))),
         ("top", Vector((0, 0, 1))), ("under", Vector((0, 0, -1))))
BIAS = {"top": .003, "under": .003, "front": 0, "back": 0, "left": .002, "right": .002}
ARC = 4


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
        chart = chart or max(SIDES, key=lambda k: f.normal.dot(k[1]) + BIAS[k[0]])[0]
        r = RECTS[chart]
        for l in f.loops:
            l[s.uv].uv = r.uv(r.P / 2, r.Q / 2) if chart in L.FLATS else r.uv(*L.spot(chart, l.vert.co))

    def lathe(s, at, out, profile, seg, charts, cap):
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
        ob.location = at / 1000
        bpy.context.collection.objects.link(ob)
        return ob


def rounded(x0, x1, y0, y1, r, n=ARC):
    """A rounded rectangle, anticlockwise from the front edge: (x, y, nx, ny)."""
    out = []
    for cx, cy, a0 in ((x1 - r, y0 + r, -90), (x1 - r, y1 - r, 0), (x0 + r, y1 - r, 90), (x0 + r, y0 + r, 180)):
        for i in range(n + 1):
            a = math.radians(a0 + 90 * i / n)
            out.append((cx + r * math.cos(a), cy + r * math.sin(a), math.cos(a), math.sin(a)))
    return out


# ---------------------------------------------------------------- the body

def grid():
    k = L.BAY
    xs = sorted({-L.HW + L.EDGE, -L.HW + L.R_PLAN, L.HW - L.R_PLAN, L.HW - L.EDGE, *L.WELL[:2], *k[:2], k[0] - .8, k[1] + .8, *L.STRIP[:2]})
    ys = sorted({L.YF + L.EDGE, L.YF + L.R_PLAN, L.YR - L.R_PLAN, L.YR - L.EDGE, *L.WELL[2:4], k[3], *L.STRIP[2:4], *L.PANEL[:2], L.CHAMFER[0],
                 *(p[0] for p in L.SLOPE[:-1])})
    return xs, ys


def outline():
    """The body seen from above, through the grid's lines so that the top's cells meet it: (x, y, nx, ny)."""
    xs, ys = grid()
    r, hw = L.R_PLAN, L.HW
    out = [(x, L.YF, 0, -1) for x in xs[1:-1]]
    out += rounded(-hw, hw, L.YF, L.YR, r)[1:ARC]
    out += [(hw, y, 1, 0) for y in ys[1:-1]]
    out += rounded(-hw, hw, L.YF, L.YR, r)[ARC + 2:2 * ARC + 1]
    out += [(x, L.YR, 0, 1) for x in reversed(xs[1:-1])]
    out += rounded(-hw, hw, L.YF, L.YR, r)[2 * ARC + 3:3 * ARC + 2]
    out += [(-hw, y, -1, 0) for y in reversed(ys[1:-1])]
    out += rounded(-hw, hw, L.YF, L.YR, r)[3 * ARC + 4:4 * ARC + 3]
    return out


def ring(inset, z=None, drop=0.0):
    """The outline taken in; z is a height, or None for the top's own less `drop`. Below the chamfer the front comes back."""
    pts = []
    y0 = L.CHAMFER[0]
    for x, y, nx, ny in outline():
        px, py = x - nx * inset, y - ny * inset
        pz = (L.top_at(x, y) if ny == -1 else L.top_z(py)) - drop if z is None else z
        if py < y0:
            py = y0 + (py - y0) * (L.front_y(pz) - y0) / (L.YF - y0)
        pts.append(Vector((px, py, pz)))
    return pts


def body(p):
    bm = p.bm
    f, e = L.FOOT, L.EDGE
    y0, y1, z0, z1 = L.PANEL
    rings = [ring(7, f), ring(3, f), ring(.9, f + 2.1), ring(0, f + 5), ring(0, z0), ring(0, L.CHAMFER[3]), ring(0, L.SEAM), ring(0, z1), ring(0, None, e),
             ring(e * .1, None, e * .55), ring(e * .42, None, e * .16), ring(e, None)]
    flat = outline()
    verts = [[bm.verts.new(q) for q in r] for r in rings]
    m = len(verts[0])
    made = []
    for k, (a, b) in enumerate(zip(verts, verts[1:])):
        for i in range(m):
            j = (i + 1) % m
            if 4 <= k < 7 and flat[i][2] == -1 and flat[j][2] == -1 and y0 - 1e-6 <= min(flat[i][1], flat[j][1]) and max(flat[i][1], flat[j][1]) <= y1 + 1e-6:
                q = [v.co + Vector((L.PANEL_IN, 0, 0)) for v in (a[i], a[j], b[j], b[i])]
                p.face(q, "left", Vector((-1, 0, 0)))  # the panel's floor, let in
                continue
            made.append(bm.faces.new((a[i], a[j], b[j], b[i])))
    made.append(bm.faces.new(list(reversed(verts[0]))))
    for q in made:
        q.normal_update()
        p.paint(q)
    x, d = -L.HW, L.PANEL_IN
    for (ya, za), (yb, zb), n in (((y0, z0), (y1, z0), (0, 0, 1)), ((y0, z1), (y1, z1), (0, 0, -1)), ((y0, z0), (y0, z1), (0, 1, 0)), ((y1, z0), (y1, z1), (0, -1, 0))):
        p.face([(x, ya, za), (x, yb, zb), (x + d, yb, zb), (x + d, ya, za)], "black", Vector(n))
    # The top: cells between the grid's lines, with the well and the keys' bay let in, and a fan in each corner
    xs, ys = grid()
    xa, xb, ya, yb = -L.HW + L.R_PLAN, L.HW - L.R_PLAN, L.YF + L.R_PLAN, L.YR - L.R_PLAN
    holes = (L.WELL, L.BAY)

    def floor(i, j):
        if not (0 <= i < len(xs) - 1 and 0 <= j < len(ys) - 1):
            return None
        x, y = (xs[i] + xs[i + 1]) / 2, (ys[j] + ys[j + 1]) / 2
        return next((h[4] for h in holes if h[0] < x < h[1] and h[2] < y < h[3]), None)

    tz = L.top_at
    for i in range(len(xs) - 1):
        for j in range(len(ys) - 1):
            a, b, c, d = xs[i], xs[i + 1], ys[j], ys[j + 1]
            if (b <= xa or a >= xb) and (d <= ya or c >= yb):
                continue
            fl = floor(i, j)
            if fl is None:
                mid = ((a + b) / 2, (c + d) / 2)
                strip = L.STRIP[0] < mid[0] < L.STRIP[1] and L.STRIP[2] < mid[1] < L.STRIP[3]
                p.face([(a, c, tz(a, c)), (b, c, tz(b, c)), (b, d, tz(b, d)), (a, d, tz(a, d))], "strip" if strip else "top", Vector((0, 0, 1)))
                continue
            p.face([(a, c, fl), (b, c, fl), (b, d, fl), (a, d, fl)], "well" if fl == L.WELL[4] else "dark", Vector((0, 0, 1)))
            for (ni, nj), (q, r), n in (((i + 1, j), ((b, c), (b, d)), (-1, 0, 0)), ((i - 1, j), ((a, c), (a, d)), (1, 0, 0)),
                                        ((i, j + 1), ((a, d), (b, d)), (0, -1, 0)), ((i, j - 1), ((a, c), (b, c)), (0, 1, 0))):
                if floor(ni, nj) is None:
                    p.face([(*q, fl), (*r, fl), (*r, tz(*r)), (*q, tz(*q))], "dark", Vector(n))
    for cx, cy, a0 in ((xb, ya, -90), (xb, yb, 0), (xa, yb, 90), (xa, ya, 180)):
        r = L.R_PLAN - L.EDGE
        arc = [(cx + r * math.cos(math.radians(a0 + 90 * k / ARC)), cy + r * math.sin(math.radians(a0 + 90 * k / ARC))) for k in range(ARC + 1)]
        for q, s in zip(arc, arc[1:]):
            p.face([(cx, cy, tz(cx, cy)), (*q, tz(*q)), (*s, tz(*s))], "top", Vector((0, 0, 1)))


def grille(p):
    x0, x1, y0, y1, up, r = L.GRILLE
    z = L.DECK + up
    pts = rounded(x0, x1, y0, y1, r, 3)
    p.face([(x, y, z) for x, y, _, _ in pts], "grille", Vector((0, 0, 1)))
    for a, b in zip(pts, pts[1:] + pts[:1]):
        p.face([(a[0], a[1], L.DECK), (b[0], b[1], L.DECK), (b[0], b[1], z), (a[0], a[1], z)], "black", Vector((a[2] + b[2], a[3] + b[3], 0)))


def feet(p):
    for x, y in L.FEET:
        p.lathe((x, y, L.FOOT + .3), (0, 0, -1), ((L.FOOT_R, 0), (L.FOOT_R, L.FOOT), (L.FOOT_R - .3, L.FOOT + .3)), 10, ("rubber", "rubber"), "rubber")


def lid():
    """Shut, about its hinge: the door, and its clear pane as a mesh of its own."""
    p = Part()
    bm = p.bm
    x0, x1, y0, y1, t, r = L.LID
    z0, z1, bv = L.DECK, L.DECK + t, L.LID_BEVEL
    out = rounded(x0, x1, y0, y1, r)
    a, b, c, d = L.WINDOW
    hole = [(x, y) for x, y, _, _ in rounded(a, b, c, d, L.WINDOW_R, 2)]
    for z, chart, n, inset in ((z1, "lid", 1, bv), (z0, "smoke", -1, 0)):
        vo = [bm.verts.new((x - nx * inset, y - ny * inset, z)) for x, y, nx, ny in out]
        vh = [bm.verts.new((x, y, z)) for x, y in hole]
        edges = [bm.edges.new((v[i], v[(i + 1) % len(v)])) for v in (vo, vh) for i in range(len(v))]
        for f in [f for f in bmesh.ops.triangle_fill(bm, edges=edges, use_beauty=True)["geom"] if isinstance(f, bmesh.types.BMFace)]:
            f.normal_update()
            if f.normal.z * n < 0:
                f.normal_flip()
                f.normal_update()
            p.paint(f, chart)
    for q, s in zip(out, out[1:] + out[:1]):
        n = Vector((q[2] + s[2], q[3] + s[3], 0))
        p.face([(q[0], q[1], z0), (s[0], s[1], z0), (s[0], s[1], z1 - bv), (q[0], q[1], z1 - bv)], "smoke", n)
        p.face([(q[0], q[1], z1 - bv), (s[0], s[1], z1 - bv), (s[0] - s[2] * bv, s[1] - s[3] * bv, z1), (q[0] - q[2] * bv, q[1] - q[3] * bv, z1)], "lid",
               n + Vector((0, 0, 1)))
    mid = Vector(((a + b) / 2, (c + d) / 2, 0))
    for q, s in zip(hole, hole[1:] + hole[:1]):
        w = [Vector((*q, z0)), Vector((*s, z0)), Vector((*s, z1)), Vector((*q, z1))]
        p.face(w, "smoke", mid - (w[0] + w[1]) / 2)
    ra, rb, _, _, la, lb, lip = L.RAIL
    for ya, yb in L.BRACKETS:  # the holder: a bracket with a lip under each corner of the cassette
        for sg in (1, -1):
            p.box((min(sg * ra, sg * rb), ya, lb), (max(sg * ra, sg * rb), yb, z0), ("smoke",) * 6, skip=(5,))
            p.box((min(sg * lip, sg * rb), ya, la), (max(sg * lip, sg * rb), yb, lb), ("smoke",) * 6)
    zw = (z0 + z1) / 2
    tri = [Vector((x, y, zw + .08)) for x, y in L.ARROW]
    c3 = sum(tri, Vector()) / 3
    for q, s in zip(tri, tri[1:] + tri[:1]):  # the arrow's outline
        qi, si = q + (c3 - q).normalized() * .9, s + (c3 - s).normalized() * .9
        p.face([q, s, si, qi], "print", Vector((0, 0, 1)))
    ob = p.done("Lid", (0, *L.HINGE))
    p = Part()
    p.face([(x, y, zw) for x, y in hole], "smoke", Vector((0, 0, 1)))
    return ob, p.done("pane", (0, *L.HINGE))


def key_profile():
    """A key from the side: (y, z, the chart of the face that starts here)."""
    ya, yb = L.KEY_Y
    zt = lambda y: L.top_z(y) + L.KEY_UP
    r = 3.2  # the front top edge is round
    cy, cz = ya + r, zt(ya + r) - r
    arc = [(cy - r * math.sin(math.radians(a)), cz + r * math.cos(math.radians(a)), "keys" if a < 60 else "key") for a in (0, 22.5, 45, 67.5, 90)]
    return [(yb, L.KEY_PIVOT_Z, "key"), (yb, zt(yb), "keys"), *arc, (ya, L.KEY_FRONT_Z, "key"), (ya + 11, L.KEY_FRONT_Z, "key")]


def key(i):
    p = Part()
    x0, x1 = L.key_x(i)
    prof = key_profile()
    mid = Vector(((x0 + x1) / 2, sum(q[0] for q in prof) / len(prof), sum(q[1] for q in prof) / len(prof)))
    for (ya, za, chart), (yb, zb, _) in zip(prof, prof[1:] + prof[:1]):
        q = [Vector((x0, ya, za)), Vector((x1, ya, za)), Vector((x1, yb, zb)), Vector((x0, yb, zb))]
        c = sum(q, Vector()) / 4 - mid
        n = Vector((0, zb - za, ya - yb))
        p.face(q, chart, n if n.dot(c) > 0 else -n)
    for x, n in ((x0, -1), (x1, 1)):
        p.face([(x, y, z) for y, z, _ in prof], "key", Vector((n, 0, 0)))
    return p.done("Key_" + L.KEYS[i], ((x0 + x1) / 2, L.KEY_Y[1], L.KEY_PIVOT_Z), sharp=35)


def volume():
    """A ribbed wheel on a vertical axle; its edge stands out of the left side's panel."""
    y, z, r, t, out = L.VOLUME
    at = Vector((-L.HW + L.PANEL_IN - out + r, y, z))
    p = Part()
    n = L.VOLUME_RIBS
    rim = [(r if (k // 2) % 2 == 0 else r - .7, 2 * math.pi * k / (2 * n)) for k in range(2 * n)]
    pts = [[at + Vector((q * math.cos(a), q * math.sin(a), h)) for q, a in rim] for h in (-t / 2, t / 2)]
    m = len(rim)
    for k in range(m):
        j = (k + 1) % m
        q = [pts[0][k], pts[0][j], pts[1][j], pts[1][k]]
        c = sum(q, Vector()) / 4 - at
        p.face(q, "wheel", Vector((c.x, c.y, 0)))
    p.face(pts[1], "wheel", Vector((0, 0, 1)))
    p.face(pts[0], "wheel", Vector((0, 0, -1)))
    return p.done("Volume", at, sharp=20)


def handle():
    x0, x1, d, z0, z1, w, length = L.HANDLE
    p = Part()
    yb, r = L.YF - d, L.HANDLE_R
    arc = lambda cx, a0: [(cx + r * math.cos(math.radians(a0 + 30 * k)), yb + r + r * math.sin(math.radians(a0 + 30 * k))) for k in range(4)]
    pts = [(x0, L.YF + 2.0)] + arc(x0 + r, 180) + arc(x1 - r, 270) + [(x1, L.YF + 2.0)]
    for z, n in ((z1, 1), (z0, -1)):
        p.face([(x, y, z) for x, y in pts], "black", Vector((0, 0, n)))
    for q, s in zip(pts, pts[1:]):
        p.face([(*q, z0), (*s, z0), (*s, z1), (*q, z1)], "black", Vector(((q[0] + s[0]) / 2, (q[1] + s[1]) / 2 - L.YF, 0)))
    for a, b in ((x0, x0 + w), (x1 - w, x1)):
        p.box((a, L.YF + 2.0, z0 + 1), (b, L.YF + length, z1 - 1), ("black",) * 6, skip=(2,))
    return p.done("Handle", (0, L.YF, (z0 + z1) / 2))


def bake_ao(obs, hide):
    sc = bpy.context.scene
    bpy.ops.object.select_all(action="DESELECT")
    for o in hide:
        o.hide_render = True
    dup = []
    for o in obs:
        d = o.copy()
        d.data = o.data.copy()
        d.data.materials.clear()
        sc.collection.objects.link(d)
        d.select_set(True)
        dup.append(d)
        o.hide_render = True
    bpy.context.view_layer.objects.active = dup[0]
    if len(dup) > 1:
        bpy.ops.object.join()
    j = dup[0]
    img = bpy.data.images.new("ao", L.SIZE, L.SIZE, float_buffer=True, alpha=True)
    img.generated_color = (0, 0, 0, 0)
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
    a = np.zeros(L.SIZE * L.SIZE * 4, np.float32)
    img.pixels.foreach_get(a)
    a = a.reshape(L.SIZE, L.SIZE, 4)
    np.save(os.path.join(WORK, "ao.npy"), np.where(a[..., 3] > .5, a[..., 0], 1.0))
    bpy.data.objects.remove(j)
    bpy.data.images.remove(img)
    bpy.data.materials.remove(mat)
    for o in obs + hide:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    p = Part()
    body(p)
    main = p.done("Body")
    p = Part()
    grille(p), feet(p)
    extra = p.done("extra", merge=False)
    bpy.ops.object.select_all(action="DESELECT")
    for o in (main, extra):
        o.select_set(True)
    bpy.context.view_layer.objects.active = main
    bpy.ops.object.join()
    door, pane = lid()
    plain, clear = bpy.data.materials.new(NAME), bpy.data.materials.new("window")
    moving = [door, *(key(i) for i in range(6)), volume(), handle()]
    for o in [main] + moving:
        o.data.materials.append(plain)
    door.data.materials.append(clear)
    pane.data.materials.append(plain)
    pane.data.materials.append(clear)
    pane.data.polygons.foreach_set("material_index", [1] * len(pane.data.polygons))
    bpy.ops.object.select_all(action="DESELECT")
    for o in (door, pane):
        o.select_set(True)
    bpy.context.view_layer.objects.active = door
    bpy.ops.object.join()
    root = bpy.data.objects.new("Recorder", None)
    root.empty_display_size = .05
    bpy.context.collection.objects.link(root)
    for o in [main] + moving:
        o.parent = root
    e = bpy.data.objects.new("Tape_Slot", None)
    e.empty_display_type, e.empty_display_size = "ARROWS", .03
    e.location = Vector(L.TAPE_AT) / 1000
    e.rotation_mode = "QUATERNION"
    e.parent = root
    bpy.context.collection.objects.link(e)
    bpy.context.view_layer.update()
    print("TRIS", [(o.name, len(o.data.polygons)) for o in [main] + moving], sum(len(o.data.polygons) for o in [main] + moving))
    bake_ao([main], moving)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material(mat, glow=None):
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(file, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", file), check_existing=True)
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex(NAME + "_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex(NAME + "_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex(NAME + "_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.get("glTF Material Output") or bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    if not grp.interface.items_tree:
        grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    sc = bpy.context.scene
    sc.render.fps = 60
    sc.frame_start, sc.frame_end = 0, 30
    material(bpy.data.materials[NAME])
    mat = bpy.data.materials["window"]
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (.012, .011, .01, 1)
    bsdf.inputs["Alpha"].default_value = .8
    bsdf.inputs["Roughness"].default_value = .08
    mat.surface_render_method = "BLENDED"
    mat.use_backface_culling = False
    o = bpy.data.objects["Lid"]
    o.rotation_mode = "QUATERNION"
    for f, q in ((0, Quaternion()), (30, Quaternion((1, 0, 0), L.LID_OPEN))):
        o.rotation_quaternion = q
        o.keyframe_insert("rotation_quaternion", frame=f)
    act = o.animation_data.action
    act.name = "Lid_Open"
    tr = o.animation_data.nla_tracks.new()
    tr.name = "Lid_Open"
    tr.strips.new("Lid_Open", 0, act).name = "Lid_Open"
    o.animation_data.action = None
    o.rotation_quaternion = Quaternion()
    sc.frame_set(0)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, NAME + ".glb"), export_format="GLB", export_tangents=True, export_animations=True,
                              export_animation_mode="NLA_TRACKS", export_force_sampling=False, export_yup=True, export_image_format="AUTO",
                              export_cameras=False, export_lights=False)
    path = os.path.join(HERE, NAME + ".blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
