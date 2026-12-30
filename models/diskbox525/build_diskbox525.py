"""Build the 5.25" disk box. Run through build.sh:
  blender -b --python-exit-code 1 -P build_diskbox525.py -- geo|final <workdir>"""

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
NAME = "diskbox525"


def uv_of(chart, co):
    r = RECTS[chart]
    if chart in L.FLATS:
        return r.uv(r.P / 2, r.Q / 2)
    if chart == "lock":
        c, out, up = (Vector(v) for v in L.lock_frame())
        d = Vector(co) - c
        return r.uv(d.x + r.P / 2, d.dot(up) + r.Q / 2)
    return r.uv(*L.spot(chart, co))


class Part:
    def __init__(s):
        s.bm = bmesh.new()
        s.uv = s.bm.loops.layers.uv.new("UVMap")

    def face(s, pts, chart, towards=None, mat=0):
        f = s.bm.faces.new([s.bm.verts.new(p) for p in pts])
        f.normal_update()
        if towards is not None and f.normal.dot(towards) < 0:
            f.normal_flip()
            f.normal_update()
        f.material_index = mat
        s.paint(f, chart)
        return f

    def paint(s, f, chart):
        for l in f.loops:
            l[s.uv].uv = uv_of(chart, l.vert.co)

    def lathe(s, at, out, profile, seg, charts, cap, mat=0):
        """Turn (radius, how far out) about the axis `out` through `at`; the last ring is closed by a cap."""
        at, out = Vector(at), Vector(out).normalized()
        u = out.orthogonal().normalized()
        v = out.cross(u)
        ring = lambda r, h: [at + out * h + (u * math.cos(a) + v * math.sin(a)) * r for a in (2 * math.pi * i / seg for i in range(seg))]
        rings = [ring(*p) for p in profile]
        for k in range(len(rings) - 1):
            for i in range(seg):
                j = (i + 1) % seg
                q = [rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i]]
                mid = sum(q, Vector()) / 4
                s.face(q, charts[k], mid - (at + out * out.dot(mid - at)) + out * .5, mat)
        s.face(rings[-1], cap, out, mat)

    def box(s, lo, hi, chart, skip=()):
        x0, y0, z0 = lo
        x1, y1, z1 = hi
        c = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
        for k, (idx, n) in enumerate((((0, 1, 3, 2), (-1, 0, 0)), ((4, 5, 7, 6), (1, 0, 0)), ((0, 1, 5, 4), (0, -1, 0)), ((2, 3, 7, 6), (0, 1, 0)),
                                      ((0, 2, 6, 4), (0, 0, -1)), ((1, 3, 7, 5), (0, 0, 1)))):
            if k not in skip:
                s.face([c[i] for i in idx], chart, Vector(n))

    def done(s, name, at=(0, 0, 0), sharp=40, merge=False):
        bm = s.bm
        if merge:
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
            bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-5)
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


# ---------------------------------------------------------------- the tray

def ring(hw, y0, y1, r, z, exact=True, n=3):
    """A rounded rectangle seen from above, counterclockwise from the right side's front; z is a height or a line."""
    st = L.STATIONS if exact else [y0 + s / L.D * (y1 - y0) for s in L.STATIONS]
    st = [min(max(s, y0 + r + 1), y1 - r - 1) for s in st]
    arc = lambda cx, cy, a0: [(cx + r * math.cos(math.radians(a0 + 90 * i / n)), cy + r * math.sin(math.radians(a0 + 90 * i / n))) for i in range(n + 1)]
    pts = [(hw, s) for s in st] + arc(hw - r, y1 - r, 0) + arc(-hw + r, y1 - r, 90) + [(-hw, s) for s in reversed(st)]
    pts += arc(-hw + r, y0 + r, 180) + arc(hw - r, y0 + r, 270)
    return [Vector((x, y, z if isinstance(z, float) else L.along(z, y))) for x, y in pts]


def tray(p):
    hw, i, w = L.HW, L.INSET, L.WALL
    rings = [
        ring(hw - L.TAPER, L.CHIN, L.D - L.HEEL, L.ROUND - 1, L.FOOT, False),
        ring(hw - L.HULL_IN, L.HULL_IN, L.D - L.HULL_IN, L.ROUND, L.BELT),
        ring(hw - L.HULL_IN, L.HULL_IN, L.D - L.HULL_IN, L.ROUND, L.SHOULDER),
        ring(hw - i, i, L.D - i, L.ROUND - i, L.SHOULDER),
        ring(hw - i, i, L.D - i, L.ROUND - i, L.RIM),
        ring(hw - i - w, i + w, L.BACK_IN, L.ROUND - i - w + 2, L.RIM),
        ring(hw - L.TAPER - w, L.FRONT_IN, L.REST, 2.5, L.FLOOR, False),
    ]
    bm = p.bm
    verts = [[bm.verts.new(q) for q in r] for r in rings]
    m = len(verts[0])
    bands = [[bm.faces.new((a[k], a[(k + 1) % m], b[(k + 1) % m], b[k])) for k in range(m)] for a, b in zip(verts, verts[1:])]
    under, floor = bm.faces.new(verts[0]), bm.faces.new(verts[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    p.paint(under, "under"), p.paint(floor, "floor")
    for k, band in enumerate(bands):
        for f in band:
            f.normal_update()
            n = f.normal
            if k in (2, 4):
                chart = "top"
            elif abs(n.x) > abs(n.y):
                chart = ("in_left" if n.x > 0 else "in_right") if k == 5 else ("right" if n.x > 0 else "left")
            else:
                chart = ("in_front" if n.y > 0 else "in_back") if k == 5 else ("back" if n.y > 0 else "front")
            p.paint(f, chart)


def fixtures(p):
    r, out = L.PIN
    for sx in (-1, 1):
        p.lathe((sx * (L.HW - L.HULL_IN), L.HINGE[0], L.HINGE[1]), (sx, 0, 0), ((r, 0), (r, L.HULL_IN + out - .6), (r - .6, L.HULL_IN + out)), 12,
                ("pin", "pin"), "pin")
    for x, y in L.FEET:
        p.lathe((x, y, L.FOOT + .5), (0, 0, -1), ((L.FOOT_R, 0), (L.FOOT_R, L.FOOT), (L.FOOT_R - .5, L.FOOT + .5)), 10, ("foot", "foot"), "foot")
    x0, x1, z0, z1, out = L.CATCH
    p.box((x0, -out, z0), (x1, L.HULL_IN + .5, z1), "plastic", skip=(3,))


# ---------------------------------------------------------------- the lid

def section(y, n=4):
    zb, zt, r, hw = L.lid_bottom(y), L.lid_top(y), L.LID_ROUND, L.HW
    pts = [(-hw, zb)]
    pts += [(-hw + r - r * math.cos(math.radians(90 * i / n)), zt - r + r * math.sin(math.radians(90 * i / n))) for i in range(n + 1)]
    pts += [(-x, z) for x, z in reversed(pts)]
    return [Vector((x, y, z)) for x, z in pts]


def lid():
    p = Part()
    hy = L.HINGE[0]
    ys = [0.0, L.STATIONS[0], L.TOP_Y, L.STATIONS[-1], hy - L.EAR - .01] + [hy + L.EAR * math.cos(math.radians(a)) for a in range(180, 361, 30)]
    secs = [section(y) for y in ys]
    inside = Vector((0, L.D / 2, 70))
    for a, b in zip(secs, secs[1:]):
        for k in range(len(a) - 1):
            q = [a[k], a[k + 1], b[k + 1], b[k]]
            p.face(q, "plastic", sum(q, Vector()) / 4 - inside)
    p.face(secs[0], "plastic", Vector((0, -1, 0)))
    t = 1.2  # the lower edge shows the lid's thickness
    for a, b in zip(secs[:5], secs[1:5]):
        for k, sx in ((0, 1), (-1, -1)):
            p.face([a[k], b[k], b[k] + Vector((sx * t, 0, 0)), a[k] + Vector((sx * t, 0, 0))], "plastic", Vector((0, 0, -1)))
    p.face([secs[0][0], secs[0][-1], secs[0][-1] + Vector((0, t, 0)), secs[0][0] + Vector((0, t, 0))], "plastic", Vector((0, 0, -1)))
    back = [Vector((v.x, v.y, max(v.z, L.BACK_FROM))) for v in secs[-1]]
    p.face(back, "plastic", Vector((0, 1, 0)))
    *pads, w, d, up = L.PADS
    for x, y in pads:
        p.face([(x - w / 2, y - d / 2, L.H + up), (x + w / 2, y - d / 2, L.H + up), (x + w / 2, y + d / 2, L.H + up), (x - w / 2, y + d / 2, L.H + up)],
               "plastic", Vector((0, 0, 1)))
    # the finger grip: a flange under the front
    x0, x1, out = L.GRIP
    z0 = L.lid_bottom(0)
    z1 = z0 + 2.5
    p.face([(x0, 0, z1), (x1, 0, z1), (x1 - 3, -out, z1), (x0 + 3, -out, z1)], "plastic", Vector((0, 0, 1)))
    p.face([(x0 + 3, -out, z0), (x1 - 3, -out, z0), (x1 - 3, -out, z1), (x0 + 3, -out, z1)], "plastic", Vector((0, -1, 0)))
    p.face([(x0, 0, z0), (x1, 0, z0), (x1 - 3, -out, z0), (x0 + 3, -out, z0)], "plastic", Vector((0, 0, -1)))
    # the lock turns with it, and is not clear
    c, out, up = (Vector(v) for v in L.lock_frame())
    _, bezel, plug, proud, deep = L.LOCK
    p.lathe(c, out, ((bezel, -.3), (bezel, proud - 1.2), (bezel - 1.2, proud)), 16, ("chrome", "chrome"), "lock", mat=1)
    p.lathe(c, -out, ((plug + 1.5, 0), (plug + 1.5, deep)), 12, ("chrome",), "chrome", mat=1)
    # its cam, a flat bar that reaches down behind the tray's front
    a = c - out * (deep - 2)
    down = -up
    bar = [a + Vector((-4, 0, 0)), a + Vector((4, 0, 0)), a + Vector((4, 0, 0)) + down * 9, a + Vector((-4, 0, 0)) + down * 9]
    p.face(bar, "chrome", out, mat=1)
    p.face(list(reversed(bar)), "chrome", -out, mat=1)
    return p.done("Lid", (0, *L.HINGE), merge=True)


def label():
    """Its origin is the lid's, so that it turns with it."""
    at = Vector((0, *L.HINGE))
    me = bpy.data.meshes.new("Label")
    me.from_pydata([(Vector(p) - at) / 1000 for p in L.label_corners()], [], [(0, 1, 2), (0, 2, 3)])
    layer = me.uv_layers.new(name="UVMap")
    for l, uv in zip(layer.data, ((0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1))):
        l.uv = uv
    me.update()
    ob = bpy.data.objects.new("Label", me)
    ob.location = (at - MID) / 1000
    bpy.context.collection.objects.link(ob)
    return ob


# ---------------------------------------------------------------- the disks' stand-in

def standin():
    """Each disk is K triangles, in disk order; no vertex is shared."""
    h, t, cut = L.DISK / 2, L.DISK_T, L.DISK / 2 - L.FACE_SPLIT
    quads = (  # in the floppy's own axes, counterclockwise from outside; whether it has the painted face
        ([(-h, -h, t), (h, -h, t), (h, cut, t), (-h, cut, t)], True),
        ([(-h, cut, t), (h, cut, t), (h, h, t), (-h, h, t)], True),
        ([(-h, h, t), (h, h, t), (h, h, 0), (-h, h, 0)], False),
        ([(-h, -h, 0), (-h, -h, t), (-h, h, t), (-h, h, 0)], False),
        ([(h, -h, t), (h, -h, 0), (h, h, 0), (h, h, t)], False),
        ([(h, -h, 0), (-h, -h, 0), (-h, h, 0), (h, h, 0)], False),
    )
    assert 2 * len(quads) == L.K
    co, tris, uvs = [], [], []
    for i in range(L.CAPACITY):
        face = "disk%d" % L.variant(i)
        for pts, painted in quads:
            n = len(co)
            co += [(Vector(L.disk_point(i, *q)) - MID) / 1000 for q in pts]
            tris += [(n, n + 1, n + 2), (n, n + 2, n + 3)]
            uv = [uv_of(face, q) if painted else uv_of("jacket", q) for q in pts]
            uvs += [uv[0], uv[1], uv[2], uv[0], uv[2], uv[3]]
    me = bpy.data.meshes.new("Standin")
    me.from_pydata(co, [], tris)
    layer = me.uv_layers.new(name="UVMap")
    for l, uv in zip(layer.data, uvs):
        l.uv = uv
    me.polygons.foreach_set("use_smooth", [False] * len(me.polygons))
    ob = bpy.data.objects.new("Standin", me)
    bpy.context.collection.objects.link(ob)
    return ob


def bake_ao(obs):
    sc = bpy.context.scene
    bpy.ops.object.select_all(action="DESELECT")
    hidden = [o for o in bpy.data.objects if o.type == "MESH" and o not in obs]
    for o in hidden:
        o.hide_render = True
    dup = []
    for o in obs:
        d = o.copy()
        d.data = o.data.copy()
        sc.collection.objects.link(d)
        d.select_set(True)
        dup.append(d)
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
    sc.world.light_settings.distance = 0.06
    sc.render.bake.margin = 4
    bpy.ops.object.bake(type="AO")
    a = np.zeros(AO_SIZE * AO_SIZE * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO_SIZE, AO_SIZE, 4)[..., 0])
    bpy.data.objects.remove(j)
    bpy.data.images.remove(img)
    for o in obs + hidden:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    p = Part()
    tray(p)
    fixtures(p)
    base = p.done("Base", MID)
    obs = [base, lid(), standin(), label()]
    root = bpy.data.objects.new("DiskBox525", None)
    root.empty_display_size = .05
    bpy.context.collection.objects.link(root)
    for o in obs:
        o.parent = root
    for name, i in (("Slot_First", 0), ("Slot_Last", L.CAPACITY - 1)):
        e = bpy.data.objects.new(name, None)
        e.empty_display_type, e.empty_display_size = "ARROWS", .03
        e.location = (Vector(L.disk_origin(i)) - MID) / 1000
        e.rotation_mode = "QUATERNION"
        e.rotation_quaternion = Quaternion((1, 0, 0), L.DISK_TURN)
        e.parent = root
        bpy.context.collection.objects.link(e)
    bpy.context.view_layer.update()
    print("TRIS", [(o.name, len(o.data.polygons)) for o in obs])
    bake_ao([base])
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material(name):
    mat = bpy.data.materials.new(name)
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


def smoke():
    mat = bpy.data.materials.new(NAME + "_lid")
    mat.use_nodes = True
    b = mat.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*L.LID_COLOR[:3], 1)
    b.inputs["Alpha"].default_value = L.LID_COLOR[3]
    b.inputs["Roughness"].default_value = 0.08
    mat.use_backface_culling = False
    mat.surface_render_method = "BLENDED"
    return mat


def label_material():
    mat = bpy.data.materials.new(NAME + "_label")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    nd = nt.nodes.new("ShaderNodeTexImage")
    nd.image = bpy.data.images.load(os.path.join(HERE, "textures", NAME + "_label.png"), check_existing=True)
    nt.links.new(nd.outputs[0], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.75
    mat.use_backface_culling = True
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    sc = bpy.context.scene
    sc.render.fps = 60
    sc.frame_start, sc.frame_end = 0, 30
    plain, clear, paper = material(NAME), smoke(), label_material()
    for o in bpy.data.objects:
        if o.type == "MESH":
            slots = [p.material_index for p in o.data.polygons]
            o.data.materials.clear()
            if o.name == "Lid":
                o.data.materials.append(clear)
            o.data.materials.append(paper if o.name == "Label" else plain)
            o.data.polygons.foreach_set("material_index", slots)
    o = bpy.data.objects["Lid"]
    o.rotation_mode = "QUATERNION"
    for f, q in ((0, Quaternion()), (30, Quaternion((1, 0, 0), -L.OPEN))):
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
