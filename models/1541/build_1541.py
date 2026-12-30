"""Build the 1541. Run through build.sh:
  blender -b --python-exit-code 1 -P build_1541.py -- geo|final <workdir>"""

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

def section():
    """Half the case's cross section from the bottom's middle to the top's: (x, z, the way it faces)."""
    out = []
    rb, rt = L.ROUND_BOTTOM, L.ROUND_TOP
    wb, wt = L.half_width(L.FOOT), L.half_width(L.H)
    for x in (0, wb * .4, wb - rb):
        out.append((x, L.FOOT, 0, -1))
    for i in range(1, 5):
        a = math.radians(-90 + 90 * i / 4)
        out.append((wb - rb + rb * math.cos(a), L.FOOT + rb + rb * math.sin(a), math.cos(a), math.sin(a)))
    out.append((L.HW - L.STEP, L.SEAM, 1, 0))
    out.append((L.HW, L.SEAM, 1, 0))
    for i in range(7):
        a = math.radians(90 * i / 6)
        out.append((wt - rt + rt * math.cos(a), L.H - rt + rt * math.sin(a), math.cos(a), math.sin(a)))
    for x in (wt * .6, wt * .3, 0):
        out.append((x, L.H, 0, 1))
    return out


def ring(y, end, f):
    """The whole section at y, taken in by the end's rounding as far as f says."""
    half = section()
    pts = [(x - end[1] * nx * f, z - (end[2] if nz > 0 else end[3]) * nz * f) for x, z, nx, nz in half]
    return [Vector((x, y, z)) for x, z in pts] + [Vector((-x, y, z)) for x, z in reversed(pts[1:-1])]


def case(p):
    n = 6
    turn = [math.radians(90 * i / n) for i in range(n + 1)]
    rings = [ring(L.FRONT[0] * (1 - math.cos(t)), L.FRONT, 1 - math.sin(t)) for t in turn]
    y0, y1 = L.FRONT[0], L.D - L.BACK[0]
    k = round((y1 - y0) / 30)
    rings += [ring(y0 + (y1 - y0) * i / k, L.FRONT, 0) for i in range(1, k)]
    rings += [ring(L.D - L.BACK[0] * (1 - math.cos(t)), L.BACK, 1 - math.sin(t)) for t in reversed(turn)]
    bm = p.bm
    verts = [[bm.verts.new(q) for q in r] for r in rings]
    m = len(verts[0])
    made = [bm.faces.new((a[i], a[(i + 1) % m], b[(i + 1) % m], b[i])) for a, b in zip(verts, verts[1:]) for i in range(m)]
    made.append(bm.faces.new(verts[-1]))
    # The front is open behind the bezel, for the slot and the pockets that go deeper than the case's wall
    x0, x1, z0, z1 = L.BEZEL
    hole = [bm.verts.new(q) for q in ((x0 + 1, 0, z0 + 1), (x1 - 1, 0, z0 + 1), (x1 - 1, 0, z1 - 1), (x0 + 1, 0, z1 - 1))]
    edges = [bm.edges.new((hole[i], hole[(i + 1) % 4])) for i in range(4)]
    edges += [bm.edges.get((verts[0][i], verts[0][(i + 1) % m])) for i in range(m)]
    made += [f for f in bmesh.ops.triangle_fill(bm, edges=edges, use_beauty=True)["geom"] if isinstance(f, bmesh.types.BMFace)]
    bmesh.ops.recalc_face_normals(bm, faces=made)
    for f in made:
        f.normal_update()
        p.paint(f)


def bezel(p):
    x0, x1, z0, z1 = L.BEZEL
    boxes = [(*L.CHANNEL, False), *((*q, False) for q in L.POCKETS), (*L.SLOT, True)]
    xs = sorted({x0, x1, *(v for b in boxes for v in b[:2])})
    zs = sorted({z0, z1, *(v for b in boxes for v in b[2:4])})

    def cell(i, j):
        """How deep, and whether it is the slot."""
        if not (0 <= i < len(xs) - 1 and 0 <= j < len(zs) - 1):
            return L.BEZEL_OUT, False
        x, z = (xs[i] + xs[i + 1]) / 2, (zs[j] + zs[j + 1]) / 2
        d, slot = 0.0, False
        for a, b, c, e, depth, hole in boxes:
            if a < x < b and c < z < e:
                d, slot = depth, hole
        return d, slot

    y = lambda d: d - L.BEZEL_OUT
    for i in range(len(xs) - 1):
        for j in range(len(zs) - 1):
            d, slot = cell(i, j)
            a, b, c, e = xs[i], xs[i + 1], zs[j], zs[j + 1]
            p.face([(a, y(d), c), (b, y(d), c), (b, y(d), e), (a, y(d), e)], "dark" if slot else "bezel", Vector((0, -1, 0)))
            for (ni, nj), (q, r), n in (((i + 1, j), ((b, c), (b, e)), Vector((1, 0, 0))), ((i, j + 1), ((a, e), (b, e)), Vector((0, 0, 1))),
                                        ((i - 1, j), ((a, c), (a, e)), Vector((-1, 0, 0))), ((i, j - 1), ((a, c), (b, c)), Vector((0, 0, -1)))):
                d2, slot2 = cell(ni, nj)
                if d2 > d + 1e-6:  # the wall is seen from the deeper side
                    p.face([(q[0], y(d), q[1]), (r[0], y(d), r[1]), (r[0], y(d2), r[1]), (q[0], y(d2), q[1])], "dark" if slot2 else "black", n)


def rear(p):
    xb = lambda v: L.HW - v
    a, b, c, e, out = L.SWITCH
    p.box((xb(b), L.D, c), (xb(a), L.D + out, e), ("black", "black", None, "switch", "black", "black"), skip=(2,))
    a, b, c, e, out = L.BLOCK
    p.box((xb(b), L.D, c), (xb(a), L.D + out, e), ("case", "case", None, "block", "case", "case"), skip=(2,))
    x, z, r, out = L.FUSE
    p.lathe((xb(x), L.D, z), (0, 1, 0), ((r, 0), (r, out - 1.5), (r - 1.5, out)), 18, ("black", "black"), "fuse")


def feet(p):
    for x, y in L.FEET:
        p.lathe((x, y, L.FOOT + .5), (0, 0, -1), ((L.FOOT_R, 0), (L.FOOT_R, L.FOOT), (L.FOOT_R - .5, L.FOOT + .5)), 14, ("rubber", "rubber"), "rubber")


def latch():
    """About its pivot on the case's front, open: the arm points to the right."""
    p = Part()
    floor = L.POCKETS[0][4] - L.BEZEL_OUT
    far = -L.BEZEL_OUT - L.HUB_OUT
    r = L.HUB_R
    p.lathe((L.PIVOT[0], floor, L.PIVOT[1]), (0, -1, 0), ((r, 0), (r, floor - far - 1.2), (r - .5, floor - far - .4), (r - 1.4, floor - far)), 24,
            ("gloss",) * 3, "gloss")
    length, half, out = L.ARM
    lo = Vector((L.PIVOT[0], -L.BEZEL_OUT - out, L.PIVOT[1] - 1.5 - half))
    hi = Vector((L.PIVOT[0] + length, -L.BEZEL_OUT + L.CHANNEL[4] - .15, L.PIVOT[1] - 1.5 + half))
    b = .8  # the arm's edges are cut
    for (ya, ina), (yb, inb) in (((hi.y, 0), (lo.y + b, 0)), ((lo.y + b, 0), (lo.y, b))):
        q = lambda y, i: [Vector((lo.x, y, lo.z + i)), Vector((hi.x - i, y, lo.z + i)), Vector((hi.x - i, y, hi.z - i)), Vector((lo.x, y, hi.z - i))]
        r0, r1 = q(ya, ina), q(yb, inb)
        mid = (lo + hi) / 2
        for i in range(3):
            f = [r0[i], r0[i + 1], r1[i + 1], r1[i]]
            p.face(f, "black", sum(f, Vector()) / 4 - mid)
    p.face(q(lo.y, b), "black", Vector((0, -1, 0)))
    return p.done("Latch", (L.PIVOT[0], 0, L.PIVOT[1]))


def lights():
    x, z, r, _ = L.POWER_LED
    p = Part()
    p.lathe((x, 0, z), (0, -1, 0), ((r, -.2), (r, .5), (r * .8, 1.1), (r * .45, 1.45)), 14, ("led_power",) * 3, "led_power")
    power = p.done("Led_Power", (x, 0, z), sharp=80)
    a, b, c, e = L.DRIVE_LED
    y = L.POCKETS[2][4] - L.BEZEL_OUT - .2
    p = Part()
    p.face([(a, y, c), (b, y, c), (b, y, e), (a, y, e)], "led_drive", Vector((0, -1, 0)))
    return power, p.done("Led_Drive", ((a + b) / 2, y, (c + e) / 2))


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
    for o in obs:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    p = Part()
    case(p)
    drive = p.done("Drive", MID)
    p = Part()
    bezel(p), rear(p), feet(p)
    extra = p.done("extra", MID, merge=False)
    bpy.ops.object.select_all(action="DESELECT")
    for o in (drive, extra):
        o.select_set(True)
    bpy.context.view_layer.objects.active = drive
    bpy.ops.object.join()
    obs = [drive, latch(), *lights()]
    root = bpy.data.objects.new("C1541", None)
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

    nt.links.new(tex("1541_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("1541_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("1541_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
    mats = {"Led_Power": material("1541_Led_Power", (.05, .9, .1)), "Led_Drive": material("1541_Led_Drive", (.95, .04, .02))}
    plain = material("1541")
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
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "1541.glb"), export_format="GLB", export_tangents=True, export_animations=True,
                              export_animation_mode="NLA_TRACKS", export_force_sampling=False, export_yup=True, export_image_format="AUTO",
                              export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "1541.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
