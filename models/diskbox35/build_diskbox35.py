"""Build the 3.5" disk box. Run through build.sh:
  blender -b --python-exit-code 1 -P build_diskbox35.py -- geo|final <workdir>"""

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
NAME = "diskbox35"
OUT = (("out_left", Vector((-1, 0, 0))), ("out_right", Vector((1, 0, 0))), ("out_front", Vector((0, -1, 0))), ("out_back", Vector((0, 1, 0))),
       ("under", Vector((0, 0, -1))))
IN = (("in_left", Vector((1, 0, 0))), ("in_right", Vector((-1, 0, 0))), ("in_front", Vector((0, 1, 0))), ("in_back", Vector((0, -1, 0))),
      ("floor", Vector((0, 0, 1))))


marks = {}


class Part:
    def __init__(s):
        s.bm = bmesh.new()
        s.uv = s.bm.loops.layers.uv.new("UVMap")

    def face(s, pts, chart, towards=None, mat=0, uv=None):
        """A face of points in mm. `chart` is a chart, a flat colour, or a set of charts to pick from by where it looks."""
        f = s.bm.faces.new([s.bm.verts.new(p) for p in pts])
        f.normal_update()
        if towards is not None and f.normal.dot(towards) < 0:
            f.normal_flip()
            f.normal_update()
        f.material_index = mat
        if not isinstance(chart, str) and chart is not None:
            chart = max(chart, key=lambda k: f.normal.dot(k[1]))[0]
        for l in f.loops:
            if chart is None:
                l[s.uv].uv = (0.5, 0.5)
            elif uv:
                l[s.uv].uv = RECTS[chart].uv(*uv(l.vert.co))
            elif chart in L.FLATS:
                l[s.uv].uv = RECTS[chart].uv(L.FLAT[0] / 2, L.FLAT[1] / 2)
            else:
                l[s.uv].uv = RECTS[chart].uv(*L.spot(chart, l.vert.co))
        return f

    def band(s, a, b, chart, mat=0):
        """Quads between two outlines of as many points, `a` below or outside `b`."""
        n = len(a)
        for i in range(n):
            j = (i + 1) % n
            q = [a[i], a[j], b[j], b[i]]
            s.face(q, chart, mat=mat)

    def lathe(s, at, out, profile, seg, chart, cap=None, mat=0, first=False, cap_uv=None):
        """Turn (radius, how far out) about the axis `out` through `at`; the last ring is closed, and the first if asked."""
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
                s.face(q, chart, mid - (at + out * out.dot(mid - at)) + out * .01, mat=mat)
        s.face(rings[-1], cap or chart, out, mat=mat, uv=cap_uv)
        if first:
            s.face(rings[0], chart, -out, mat=mat)

    def box(s, lo, hi, chart, skip=(), mat=0):
        x0, y0, z0 = lo
        x1, y1, z1 = hi
        c = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
        for k, (idx, n) in enumerate((((0, 1, 3, 2), (-1, 0, 0)), ((4, 5, 7, 6), (1, 0, 0)), ((0, 1, 5, 4), (0, -1, 0)), ((2, 3, 7, 6), (0, 1, 0)),
                                      ((0, 2, 6, 4), (0, 0, -1)), ((1, 3, 7, 5), (0, 0, 1)))):
            if k not in skip:
                s.face([c[i] for i in idx], chart, Vector(n), mat=mat)

    def done(s, name, at=(0, 0, 0), sharp=40, merge=True, smooth=True):
        bm = s.bm
        if merge:
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        at = Vector(at)
        me.transform(Matrix.Scale(0.001, 4) @ Matrix.Translation(-at))
        me.polygons.foreach_set("use_smooth", [smooth] * len(me.polygons))
        if smooth:
            me.set_sharp_from_angle(angle=math.radians(sharp))
        marks[name] = [p.material_index for p in me.polygons]
        ob = bpy.data.objects.new(name, me)
        ob.location = at / 1000
        bpy.context.collection.objects.link(ob)
        return ob


def at_height(z, inset=0.0):
    return [(x, y, z) for x, y in L.ring(z, inset)]


def tray():
    """The body alone, which the occlusion is baked on."""
    p = Part()
    o0 = at_height(L.FOOT)
    o1 = L.ring_on_rim()
    l0 = L.ring_on_rim(L.LEDGE)
    l1 = [(x, y, z + L.LIP) for x, y, z in l0]
    i1 = L.ring_on_rim(L.WALL, L.LIP)
    i0 = at_height(L.FLOOR, L.WALL)
    p.face(o0, "under", Vector((0, 0, -1)))
    p.band(o0, o1, OUT)
    p.band(o1, l0, "rim")
    p.band(l0, l1, OUT)
    p.band(l1, i1, "rim")
    p.band(i1, i0, IN)
    p.face(i0, "floor", Vector((0, 0, 1)))
    return p.done("Base")


def fittings():
    p = Part()
    for x, y in L.FEET:
        h = L.FOOT_HALF
        p.box((x - h, y - h, 0), (x + h, y + h, L.FOOT + .2), "dark", skip=(5,))
    half, down, out = L.FLANGE
    y = L.front_y(L.RIM_FRONT - down)
    p.box((-half, y - out, L.RIM_FRONT - down), (half, y + 1, L.RIM_FRONT - .3), "plastic", skip=(3,))
    half, a, c = L.CATCH
    p.face([(-half, y - c, L.RIM_FRONT - .25), (half, y - c, L.RIM_FRONT - .25), (half, y - a, L.RIM_FRONT - .25), (-half, y - a, L.RIM_FRONT - .25)],
           "dark", Vector((0, 0, 1)))
    y, z = L.AXIS
    for sg in (-1, 1):
        x = L.HW + L.EAR_OUT + .4
        p.lathe((sg * x, y, z), (sg, 0, 0), ((L.PIN_R, 0), (L.PIN_R, L.PIN_OUT - x + L.HW - .6), (L.PIN_R - 1, L.PIN_OUT - x + L.HW)), 12, "plastic",
                first=True)
    return p.done("fittings", merge=False)


def lid():
    p = Part()
    edge = L.ring_on_rim(0, L.GAP)
    kink = [(*L.ring(max(L.KINK, z))[k], max(L.KINK, z)) for k, (_, _, z) in enumerate(edge)]
    rings = [edge, kink] + [at_height(L.H - down, inset) for down, inset in L.LID_EDGE]
    for a, b in zip(rings, rings[1:]):
        p.band(a, b, None)
    p.face(rings[-1], None, Vector((0, 0, 1)))
    # The grip: a ledge across the front
    half, z0, z1, out = L.GRIP
    z0, z1 = L.RIM_FRONT + z0, L.RIM_FRONT + z1
    ya, yb = L.front_y(z0), L.front_y(z1)
    q = [(-half, ya, z0), (half, ya, z0), (half, yb, z1), (-half, yb, z1)]
    r = [(-half + 1.5, ya - out, z0 + .8), (half - 1.5, ya - out, z0 + .8), (half - 1.5, ya - out, z1 - 1.2), (-half + 1.5, ya - out, z1 - 1.2)]
    mid = Vector((0, ya, (z0 + z1) / 2))
    for i in range(4):
        f = [q[i], q[(i + 1) % 4], r[(i + 1) % 4], r[i]]
        p.face(f, None, sum((Vector(v) for v in f), Vector()) / 4 - mid)
    p.face(r, None, Vector((0, -1, 0)))
    # What is not clear: the lock with its cam, and the hinge's knuckles
    n = Vector(L.lid_front_normal())
    at = Vector((0, L.front_y(L.LOCK_Z), L.LOCK_Z))
    side, up = Vector((1, 0, 0)), n.cross(Vector((1, 0, 0)))
    if up.z < 0:
        up = -up
    c = L.LOCK_CHART / 2
    p.lathe(at, n, ((L.LOCK_R, -1.0), (L.LOCK_R, L.LOCK_OUT - .8), (L.LOCK_R - .8, L.LOCK_OUT)), 14, "metal", "lock", mat=1,
            cap_uv=lambda v: (c + (v - at).dot(side), c + (v - at).dot(up)))
    half, deep, lo, hi = L.CAM
    y = L.front_y(L.LOCK_Z + hi) + .8
    p.box((-half, y, L.LOCK_Z - lo), (half, y + deep, L.LOCK_Z + hi), "metal", mat=1)
    # The ears: plates outside the tray's walls, from the lid's edge down and round the pins
    y, z = L.AXIS
    top = L.RIM_BACK + L.GAP + L.EAR_UP
    for sg in (-1, 1):
        x = sg * (L.HW + L.EAR_OUT)
        arc = [(x, y + L.EAR_R * math.cos(math.radians(a)), z + L.EAR_R * math.sin(math.radians(a))) for a in range(0, -181, -30)]
        back = y + L.EAR_R
        p.face([(x, L.EAR_FROM, top), (x, back, top)] + arc, None, Vector((sg, 0, 0)))
        p.face([(sg * L.HW, L.EAR_FROM, top), (sg * L.HW, L.HD - L.ROUND, top), (x, L.HD - L.ROUND, top), (x, L.EAR_FROM, top)], None, Vector((0, 0, 1)))
    return p.done("Lid", (0, *L.AXIS))


def standin():
    """CAPACITY boxes of K triangles, in the disks' order: front, top, left, right, back."""
    hx, hy, t = L.DISK[0] / 2, L.DISK[1] / 2, L.DISK[2]
    verts, tris, uvs = [], [], []
    back = RECTS["disk_back"]
    for i in range(L.CAPACITY):
        v = L.variant(i)
        face, edge = RECTS[f"disk{v}"], RECTS[f"edge{v}"].uv(L.FLAT[0] / 2, L.FLAT[1] / 2)
        quads = (  # own coordinates, counter-clockwise seen from outside; and each corner's uv
            ([(-hx, -hy, t), (hx, -hy, t), (hx, hy, t), (-hx, hy, t)], lambda x, y, z: face.uv(x + hx, y + hy)),
            ([(-hx, -hy, 0), (hx, -hy, 0), (hx, -hy, t), (-hx, -hy, t)], lambda x, y, z: edge),
            ([(-hx, hy, 0), (-hx, -hy, 0), (-hx, -hy, t), (-hx, hy, t)], lambda x, y, z: edge),
            ([(hx, -hy, 0), (hx, hy, 0), (hx, hy, t), (hx, -hy, t)], lambda x, y, z: edge),
            ([(hx, -hy, 0), (-hx, -hy, 0), (-hx, hy, 0), (hx, hy, 0)], lambda x, y, z: back.uv(hx - x, y + hy)),
        )
        for q, uv in quads:
            n = len(verts)
            verts += [Vector(L.disk_point(i, *c)) / 1000 for c in q]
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


def label():
    """Its origin is the lid's, so that it turns with it."""
    at = Vector((0, *L.AXIS))
    me = bpy.data.meshes.new("Label")
    me.from_pydata([(Vector(p) - at) / 1000 for p in L.label_corners()], [], [(0, 1, 2), (0, 2, 3)])
    layer = me.uv_layers.new(name="UVMap")
    for l, uv in zip(layer.data, ((0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1))):
        l.uv = uv
    me.update()
    ob = bpy.data.objects.new("Label", me)
    ob.location = at / 1000
    bpy.context.collection.objects.link(ob)
    return ob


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
    for o in bpy.data.objects:
        if o not in dup:
            o.hide_render = True
    bpy.context.view_layer.objects.active = dup[0]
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
    for o in bpy.data.objects:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    base = tray()
    bake_ao([base])
    extra = fittings()
    bpy.ops.object.select_all(action="DESELECT")
    for o in (base, extra):
        o.select_set(True)
    bpy.context.view_layer.objects.active = base
    bpy.ops.object.join()
    obs = [base, lid(), standin(), label()]
    root = bpy.data.objects.new("DiskBox35", None)
    root.empty_display_size = .05
    bpy.context.collection.objects.link(root)
    slots = [bpy.data.materials.new(k) for k in ("slot0", "slot1")]
    for o in obs:
        o.parent = root
        for m in slots[:2 if o.name == "Lid" else 1]:
            o.data.materials.append(m)
        o.data.polygons.foreach_set("material_index", marks[o.name] if o.name == "Lid" else [0] * len(o.data.polygons))
    turn = Matrix([L.DISK_X, L.DISK_Y, L.DISK_Z]).transposed().to_quaternion()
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


def material():
    mat = bpy.data.materials.new(NAME)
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
    mat.use_backface_culling = True
    return mat


def smoke():
    mat = bpy.data.materials.new(NAME + "_lid")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*L.SMOKE[:3], 1)
    bsdf.inputs["Alpha"].default_value = L.SMOKE[3]
    bsdf.inputs["Roughness"].default_value = 0.08
    bsdf.inputs["Metallic"].default_value = 0
    mat.surface_render_method = "BLENDED"
    mat.use_backface_culling = False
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
    plain, clear, paper = material(), smoke(), label_material()
    for o in bpy.data.objects:
        if o.type == "MESH":
            for i, m in enumerate((clear, plain) if o.name == "Lid" else (paper,) if o.name == "Label" else (plain,)):
                o.data.materials[i] = m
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
