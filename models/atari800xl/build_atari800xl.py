"""Build the Atari 800XL. Run through build.sh:
  blender -b --python-exit-code 1 -P build_atari800xl.py -- geo|final <workdir>"""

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
MATS = "case brown well slot black metal door badge red rubber key led cover".split()
M = {n: i for i, n in enumerate(MATS)}
BEZEL = Matrix.Translation((0, 0, L.Z0)) @ Matrix.Rotation(L.TILT, 4, "X")
KEYPLANE = Matrix.Translation((0, 0, L.ZK)) @ Matrix.Rotation(L.KB_TILT, 4, "X")


def new_obj(name, verts, faces, mat, smooth=False, recalc=True):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    ids = mat if isinstance(mat, (list, tuple)) else [M[mat]] * len(faces)
    me.polygons.foreach_set("material_index", ids)
    me.polygons.foreach_set("use_smooth", [smooth] * len(faces))
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    if not recalc:
        return ob
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    return ob


def prism(name, poly, a, b, axis, mat, xf=None, smooth=False, cap0=True):
    """Extrude a 2D polygon from a to b along an axis; the 2D axes are the
    other two in x, y, z order."""
    n = len(poly)
    vs = []
    for t in (a, b):
        for p, q in poly:
            v = {"x": (t, p, q), "y": (p, t, q), "z": (p, q, t)}[axis]
            vs.append(xf @ Vector(v) if xf else Vector(v))
    fs = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    fs.append(tuple(range(n, 2 * n)))
    if cap0:
        fs.append(tuple(range(n)))
    ob = new_obj(name, vs, fs, mat)
    if smooth:
        for i in range(n):
            ob.data.polygons[i].use_smooth = True
    return ob


def rect(x0, x1, y0, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def rrect(x0, x1, y0, y1, r, seg=4):
    rs = r if isinstance(r, tuple) else (r,) * 4
    out = []
    for (cx, cy, a), r in zip(((x1, y1, 0), (x0, y1, 90), (x0, y0, 180), (x1, y0, 270)), rs):
        sx = -1 if cx == x1 else 1
        sy = -1 if cy == y1 else 1
        if r == 0:
            out.append((cx, cy))
            continue
        for i in range(seg + 1):
            t = math.radians(a + 90 * i / seg)
            out.append((cx + sx * r + r * math.cos(t), cy + sy * r + r * math.sin(t)))
    return out


def circle(cx, cy, r, seg=20, a0=0.0):
    return [(cx + r * math.cos(a0 + 2 * math.pi * i / seg), cy + r * math.sin(a0 + 2 * math.pi * i / seg)) for i in range(seg)]


def join(obs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    if len(obs) > 1:
        bpy.ops.object.join()
    obs[0].name = obs[0].data.name = name
    return obs[0]


def boolean(ob, cutter, op):
    m = ob.modifiers.new("b", "BOOLEAN")
    m.operation, m.object, m.solver, m.use_self = op, cutter, "EXACT", False
    m.material_mode = "INDEX"
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.objects.remove(cutter)



def inward(P):
    out = []
    n = len(P)
    for i in range(n):
        a, b = (P[i] - P[i - 1]).normalized(), (P[(i + 1) % n] - P[i]).normalized()
        na, nb = Vector((a.y, -a.x)), Vector((b.y, -b.x))
        m = (na + nb).normalized()
        out.append(m / max(m.dot(na), 0.5))
    return out



# ---------------------------------------------------------------- case

def shell():
    """The outline from the side, swept across; the last section at each end is inset, which chamfers every edge of the ends."""
    P = [Vector(p) for p in L.PROFILE]
    n = len(P)
    secs = [(-L.HW, L.CHAMFER), (-L.END_X, 0.0)] + [(x, 0.0) for x in (-125, -62, 0, 62, 125)] + [(L.END_X, 0.0), (L.HW, L.CHAMFER)]
    vs, fs, ms = [], [], []
    for x, d in secs:
        Q = [p + m * d for p, m in zip(P, inward(P))] if d else P
        vs += [(x, q.x, q.y) for q in Q]
    for s in range(len(secs) - 1):
        for i in range(n):
            fs.append((s * n + i, s * n + (i + 1) % n, (s + 1) * n + (i + 1) % n, (s + 1) * n + i))
            ms.append(M["brown" if i in L.BROWN_EDGES else "case"])
    fs.append(tuple(range(n)))
    fs.append(tuple((len(secs) - 1) * n + i for i in range(n)))
    ms += [M["case"]] * 2
    return new_obj("Atari800XL_Body", vs, fs, ms)


def loft(name, rings, mat_wall, mat_floor):
    """Closed solid through rings of (polygon, z); the first ring's cap takes mat_floor."""
    n = len(rings[0][0])
    vs = [(x, y, z) for poly, z in rings for x, y in poly]
    fs, ms = [], []
    for k in range(len(rings) - 1):
        fs += [(k * n + j, k * n + (j + 1) % n, (k + 1) * n + (j + 1) % n, (k + 1) * n + j) for j in range(n)]
        ms += [M[mat_wall]] * n
    fs += [tuple(range(n)), tuple((len(rings) - 1) * n + j for j in range(n))]
    ms += [M[mat_floor], M[mat_wall]]
    return new_obj(name, vs, fs, ms)


def dsub(a0, a1, b0, b1, wide_top=True, c=3.0):
    """A trapezoid with cut corners: a along the wall, b up."""
    if wide_top:
        return [(a0, b1), (a1, b1), (a1, b0 + c), (a1 - c, b0), (a0 + c, b0), (a0, b0 + c)]
    return [(a0, b0), (a1, b0), (a1, b1 - c), (a1 - c, b1), (a0 + c, b1), (a0, b1 - c)]


def cutters():
    """Three sets, each of parts that do not touch one another: the first two cut the faces the third's openings are in."""
    out, deep = [], []
    # key well, in the key plane
    x0, x1, v0, v1 = L.WELL
    s0, s1, sv = L.WELL_SPACE
    poly = [(x0, v0), (s0, v0), (s0, sv), (s1, sv), (s1, v0), (x1, v0), (x1, v1), (x0, v1)]
    out.append(prism("c", poly, L.WELL_FLOOR, 16, "z", "well", xf=KEYPLANE))
    # console channel, in the bezel
    a, b, u0, u1 = L.CHANNEL
    out.append(prism("c", rect(a, b, u0, u1), L.CON_FLOOR, 8, "z", "well", xf=BEZEL))
    # cartridge door
    a, b, c, d, dp, lip = L.DOOR
    T = L.TOP_Z
    out.append(loft("c", [(rrect(a, b, c, d, 0.8, 2), T - dp), (rrect(a, b, c, d, 0.8, 2), T - 0.9),
                          (rrect(a - lip * .55, b + lip * .55, c - lip * .55, d + lip * .55, 0.8 + lip * .55, 2), T - 0.25),
                          (rrect(a - lip, b + lip, c - lip, d + lip, 0.8 + lip, 2), T), (rrect(a - lip, b + lip, c - lip, d + lip, 0.8 + lip, 2), T + 3)],
                    "case", "door"))
    # slots
    hw = L.SLOT_W / 2
    for x in L.REAR_SLOTS:
        out.append(prism("c", rect(x - hw, x + hw, L.DEPTH - L.SLOT_IN, L.DEPTH + 2), L.SLOT_Z, L.TOP_Z + 2, "z", "slot"))
    for y in L.SIDE_SLOTS:
        for s in (-1, 1):
            a, b = sorted((s * (L.HW - L.SLOT_IN), s * (L.HW + 2)))
            out.append(prism("c", rect(a, b, y - hw, y + hw), L.SLOT_Z, L.TOP_Z + 2, "z", "slot"))
    # rear panel, set back, and its openings
    py = L.DEPTH - L.REAR_IN
    panels = []
    panels.append(prism("c", rect(-L.REAR_HX, L.REAR_HX, -2, L.REAR_Z), py, L.DEPTH + 2, "y", "case"))
    a, b, c, d = L.SIO
    deep.append(prism("c", rrect(a, b, c, d, 1.5, 2), py - 6, L.DEPTH + 2, "y", "black"))
    for x, z, r in (L.MONITOR, L.POWER):
        deep.append(prism("c", circle(x, z, r, 20), py - 1.6, L.DEPTH + 2, "y", "black"))
    x, z, r = L.TV
    deep.append(prism("c", circle(x, z, r, 16), py - 5, L.DEPTH + 2, "y", "black"))
    a, b, c, d = L.SWITCH
    deep.append(prism("c", rect(a, b, c, d), py - 5, L.DEPTH + 2, "y", "black"))
    # controller panel on the right end
    a, b, c, d, dp = L.JOY_PANEL
    panels.append(prism("c", rect(a, b, c, d), L.HW - dp, L.HW + 2, "x", "case"))
    for a, b in L.JOY:
        deep.append(prism("c", dsub(a, b, *L.JOY_Z, True, 2.5), L.HW - dp - 7, L.HW + 2, "x", "black"))
    return [join(g, "cut") for g in (out, panels, deep)]


def clean(ob):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.02)
    bmesh.ops.dissolve_degenerate(bm, dist=0.02, edges=bm.edges)
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(0.4), verts=bm.verts, edges=bm.edges, delimit={"MATERIAL"})
    bmesh.ops.triangulate(bm, faces=bm.faces, ngon_method="BEAUTY")
    bm.to_mesh(ob.data)
    bm.free()


def dome(name, r, h, mat, seg=14):
    vs, fs = [], []
    rings = [(r, -0.3), (r, h * .35), (r * .86, h * .75), (r * .5, h * .96)]
    for rr, z in rings:
        vs += [(x, y, z) for x, y in circle(0, 0, rr, seg)]
    vs.append((0, 0, h))
    for k in range(len(rings) - 1):
        fs += [(k * seg + i, k * seg + (i + 1) % seg, (k + 1) * seg + (i + 1) % seg, (k + 1) * seg + i) for i in range(seg)]
    k = (len(rings) - 1) * seg
    fs += [(k + i, k + (i + 1) % seg, k + seg) for i in range(seg)]
    return new_obj(name, vs, fs, mat, True)


def body():
    ob = shell()
    for c in cutters():
        boolean(ob, c, "DIFFERENCE")
    clean(ob)
    ex = [ob]
    py = L.DEPTH - L.REAR_IN
    # badge and the fixed blocks of the console row
    a, b, c, d, h = L.BADGE
    ex.append(prism("e", rrect(a, b, c, d, 0.5, 1), L.TOP_Z - 0.1, L.TOP_Z + h, "z", "badge", cap0=False))
    for u0, u1 in L.TRIMS:
        ex.append(prism("e", rect(L.CON_X[0], L.CON_X[1], u0, u1), L.CON_FLOOR, L.CON_TOP, "z", "metal", xf=BEZEL, cap0=False))
    a, b = L.STRIP
    ex.append(prism("e", rect(a, b, *L.STRIP_U), -0.1, L.STRIP_H, "z", "brown", xf=BEZEL, cap0=False))
    # parallel bus cover
    a, b, c, d = L.PBI
    ex.append(prism("e", rect(a, b, c, d), py - 12, py + 1.8, "y", "cover"))
    # TV socket
    x, z, r = L.TV
    ex.append(prism("e", circle(x, z, r - 0.9, 14), py - 4.9, py - 0.4, "y", "red", smooth=True, cap0=False))
    for x, y in L.FEET:
        ex.append(prism("e", circle(x, y, L.FOOT_R, 16), L.BOTTOM_Z + 0.3, 0.0, "z", "rubber", smooth=True, cap0=False))
    ob = join(ex, "Atari800XL_Body")
    a, b, c, d = L.SWITCH
    lo, hi = L.ROCKER
    vs = [(a + 1, py - 4.9, c + 1), (b - 1, py - 4.9, c + 1), (b - 1, py - 4.9, d - 1), (a + 1, py - 4.9, d - 1),
          (a + 1, py + lo, c + 1), (b - 1, py + lo, c + 1), (b - 1, py + hi, d - 1), (a + 1, py + hi, d - 1)]
    rocker = new_obj("Power_Switch", vs, [(4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], "black")
    for me in (ob.data, rocker.data):
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        me.set_sharp_from_angle(angle=math.radians(28))
    led = dome("LED_Power", L.LED[2], 0.35, "led")
    return ob, rocker, led


# ---------------------------------------------------------------- keys

def finish_key(ob, angle=40):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="SHORT_EDGE")
    bm.to_mesh(ob.data)
    bm.free()
    ob.data.set_sharp_from_angle(angle=math.radians(angle))
    return ob


def make_key(name, row, w):
    """A sculpted cap: an upright skirt, sides leaning in more at the front than at the rear, a flat top tilted by its row; the dish is in the normal map."""
    hw, hd = w / 2, L.KEY_D / 2
    T = L.KEY_TOP
    tl = math.tan(math.radians(L.ROW_TILT[row]))
    tx, f, b = 2.6, 3.7, 1.6  # the top's inset at the sides, front and rear
    cv = (f - b) / 2
    seg, sub = 2, 0

    def ring(x0, x1, y0, y1, r):
        """A rounded rectangle, with `sub` more points along each straight side."""
        q = rrect(x0, x1, y0, y1, r, seg)
        out = []
        for c in range(4):
            arc = q[c * (seg + 1):(c + 1) * (seg + 1)]
            nxt = q[(c + 1) % 4 * (seg + 1)]
            out += arc + [(arc[-1][0] + (nxt[0] - arc[-1][0]) * i / (sub + 1), arc[-1][1] + (nxt[1] - arc[-1][1]) * i / (sub + 1)) for i in range(1, sub + 1)]
        return out

    def top(ins, drop):
        """A ring of the top, inset from its edge, lowered into the bowl."""
        return [(x, v, T + (v - cv) * tl - drop) for x, v in ring(-hw + tx + ins, hw - tx - ins, -hd + f + ins, hd - b - ins, max(1.6 - ins, 0.3))]

    rings = [[(x, v, L.KEY_SKIRT) for x, v in ring(-hw, hw, -hd, hd, 1.0)],
             [(x, v, 2.2) for x, v in ring(-hw, hw, -hd, hd, 1.0)],
             top(-0.45, 0.5), top(0.0, 0.0)]
    n = len(rings[0])
    vs = [p for r in rings for p in r]
    fs = []
    for k in range(len(rings) - 1):
        fs += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    base = (len(rings) - 1) * n
    fs.append(tuple(base + i for i in range(n)))
    return finish_key(new_obj("Key_" + name, vs, fs, "key", True))


def make_console(name):
    a, b = L.CON_X
    hw, hd, t = (b - a) / 2, L.CON_D / 2, L.CON_TOP
    lv = ((0.0, -3.3, 0.5), (0.0, t - 0.35, 0.5), (0.35, t, 0.4))
    vs, fs = [], []
    for ins, z, r in lv:
        ring = rect(-hw + ins, hw - ins, -hd + ins, hd - ins)
        n = len(ring)
        vs += [(x, y, z) for x, y in ring]
    for k in range(len(lv) - 1):
        fs += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    fs.append(tuple((len(lv) - 1) * n + i for i in range(n)))
    return finish_key(new_obj("Key_" + name, vs, fs, "metal", True), 30)


# ---------------------------------------------------------------- uv

def unwrap(obs):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
        if not o.data.uv_layers:
            o.data.uv_layers.new(name="UVMap")
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.0, scale_to_bounds=False)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    for o in obs:
        scale_islands(o)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=0.0014, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")


def scale_islands(o):
    """Give each UV island a density that fits how closely it is looked at."""
    me = o.data
    uv = np.zeros(len(me.loops) * 2)
    me.uv_layers[0].data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    parent = list(range(len(me.polygons)))

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    seen = {}
    for p in me.polygons:
        for li in p.loop_indices:
            k = (me.loops[li].vertex_index, round(uv[li][0], 5), round(uv[li][1], 5))
            if k in seen:
                parent[find(p.index)] = find(seen[k])
            else:
                seen[k] = p.index
    score = {}
    for p in me.polygons:
        n, m, z = p.normal, MATS[p.material_index], p.center.z
        if m == "key":
            f = 2.3 if n.z > 0.75 else 0.7
        elif m in ("well", "slot"):
            f = 0.3
        elif m in ("metal", "badge", "door"):
            f = 1.5 if n.z > 0.7 else 0.6
        elif m in ("black", "red", "led", "rubber", "cover"):
            f = 1.0
        elif n.z < -0.7:
            f = 0.5
        elif n.y > 0.7:
            f = 1.1
        else:
            f = 1.0
        s = score.setdefault(find(p.index), {})
        s[f] = s.get(f, 0) + p.area
    best = {k: max(v, key=v.get) for k, v in score.items()}
    for p in me.polygons:
        f = best[find(p.index)]
        for li in p.loop_indices:
            uv[li] *= f
    me.uv_layers[0].data.foreach_set("uv", uv.ravel())


# ---------------------------------------------------------------- stages

def dump(obs):
    """Triangles in UV space, with positions in mm, for make_textures.py."""
    out = {k: [] for k in ("uv", "pos", "nrm", "mat", "obj")}
    for oi, o in enumerate(obs):
        me = o.data
        me.calc_loop_triangles()
        nv = len(me.vertices)
        co = np.zeros(nv * 3)
        me.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3) * 1000
        uv = np.zeros(len(me.loops) * 2)
        me.uv_layers[0].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for t in me.loop_triangles:
            out["uv"].append(uv[list(t.loops)])
            out["pos"].append(co[list(t.vertices)])
            out["nrm"].append(t.normal[:])
            out["mat"].append(t.material_index)
            out["obj"].append(oi)
    np.savez(os.path.join(WORK, "tris.npz"), names=[o.name for o in obs], mats=MATS, **{k: np.array(v) for k, v in out.items()})
    return len(out["mat"])


def bake_ao(obs):
    sc = bpy.context.scene
    bpy.ops.object.select_all(action="DESELECT")
    dup = []
    for o in obs:
        d = o.copy()
        d.data = o.data.copy()
        sc.collection.objects.link(d)
        dup.append(d)
        o.hide_render = True
    bpy.context.view_layer.update()
    j = join(dup, "AO")
    img = bpy.data.images.new("ao", 2048, 2048, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    j.data.materials.clear()
    j.data.materials.append(mat)
    j.data.polygons.foreach_set("material_index", [0] * len(j.data.polygons))
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 96
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.03
    j.select_set(True)
    bpy.context.view_layer.objects.active = j
    bpy.ops.object.bake(type="AO", margin=6)
    a = np.zeros(2048 * 2048 * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(2048, 2048, 4)[..., 0])
    bpy.data.objects.remove(j)
    for o in obs:
        o.hide_render = False


def material():
    mat = bpy.data.materials.new("Atari800XL")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("atari800xl_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("atari800xl_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("atari800xl_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def empty(name, parent, m=None):
    e = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(e)
    e.empty_display_size = 0.05
    if parent:
        e.parent = parent
    if m is not None:
        e.location = m.to_translation() / 1000
        e.rotation_euler = m.to_euler()
    return e


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    b, rocker, led = body()
    root = empty("Atari800XL", None)
    kb = empty("Keyboard", root, KEYPLANE)
    con = empty("Console", root, BEZEL)
    b.parent = rocker.parent = led.parent = root
    led.location = (BEZEL @ Vector((L.LED[0], L.LED[1], L.STRIP_H))) / 1000
    led.rotation_euler = (L.TILT, 0, 0)
    keys = []
    for name, row, x, v, w in L.KEYS:
        k = make_key(name, row, w)
        k.parent = kb
        k.location = (x / 1000, v / 1000, 0)
        keys.append(k)
    for name, u in L.CONSOLE:
        k = make_console(name)
        k.parent = con
        k.location = (sum(L.CON_X) / 2000, u / 1000, 0)
        keys.append(k)
    obs = [b, rocker, led] + keys
    for o in obs:
        o.data.transform(Matrix.Scale(0.001, 4))
    unwrap(obs)
    for o in obs:
        bpy.context.view_layer.objects.active = o
        m = o.modifiers.new("wn", "WEIGHTED_NORMAL")
        m.keep_sharp, m.weight = True, 80
        bpy.ops.object.modifier_apply(modifier="wn")
    bpy.context.view_layer.update()
    n = dump(obs)
    ntk = sum(len(k.data.loop_triangles) for k in keys)
    print("TRIS", n, "keys", ntk, "body", n - ntk)
    if "noao" in sys.argv:
        np.save(os.path.join(WORK, "ao.npy"), np.ones((2048, 2048), np.float32))
    else:
        bake_ao(obs)
    # The textures go by where its faces are on the machine, so its origin comes last.
    rocker.location = Vector(L.ROCKER_PIVOT) / 1000
    rocker.data.transform(Matrix.Translation(-rocker.location))
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mat = material()
    obs = [o for o in bpy.data.objects if o.type == "MESH"]
    lamp = mat.copy()
    lamp.name = "LED_Power"
    bsdf = lamp.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Emission Color"].default_value = (1.0, .05, .02, 1)
    bsdf.inputs["Emission Strength"].default_value = 1
    for o in obs:
        o.data.materials.clear()
        o.data.materials.append(lamp if o.name == "LED_Power" else mat)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "atari800xl.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    # A ripple over the keys, only in the .blend
    keys = sorted((o for o in obs if o.name.startswith("Key_")), key=lambda o: (o.parent.name, o.location.x, -o.location.y))
    for i, k in enumerate(keys):
        z = k.location.z
        t = (L.CONSOLE_TRAVEL if k.parent.name == "Console" else L.TRAVEL) / 1000
        for f, d in ((1, 0), (10 + i * 2, 0), (13 + i * 2, -t), (19 + i * 2, 0)):
            k.location.z = z + d
            k.keyframe_insert("location", index=2, frame=f)
        k.animation_data.action.name = "KeyPress_Demo_" + k.name[4:]
        k.location.z = z
    bpy.context.scene.frame_end = 30 + 2 * len(keys)
    bpy.context.scene.frame_set(1)
    path = os.path.join(HERE, "atari800xl.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
