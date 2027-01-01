"""Build the television. Run through build.sh:
  blender -b --python-exit-code 1 -P build_tv27.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
MATS = "wood_top wood_side silver dark glassedge panel grille badge display button key plinth back vent socket".split()
M = {n: i for i, n in enumerate(MATS)}
PARTS = []  # (verts in mm, faces, material ids)


def loop(cx, cz, hw, hh, r, seg=8, nx=12, nz=10):
    """A rounded rectangle in x and z, counter-clockwise seen from the front,
    always with the same number of points."""
    r = max(r, .01)
    x0, x1, z0, z1 = cx - hw, cx + hw, cz - hh, cz + hh
    pts = []
    for ax, az, a in ((x1 - r, z1 - r, 0), (x0 + r, z1 - r, 90), (x0 + r, z0 + r, 180), (x1 - r, z0 + r, 270)):
        pts.append([(ax + r * math.cos(math.radians(a + 90 * i / seg)), az + r * math.sin(math.radians(a + 90 * i / seg))) for i in range(seg + 1)])
    out = []
    for i in range(4):
        out += pts[i]
        a, b = pts[i][-1], pts[(i + 1) % 4][0]
        n = nx if i % 2 == 0 else nz
        out += [(a[0] + (b[0] - a[0]) * k / n, a[1] + (b[1] - a[1]) * k / n) for k in range(1, n)]
    return out


def tube_y(x, z):
    d2 = (x - L.SCREEN_X) ** 2 + (z - L.SCREEN_Z) ** 2
    return L.GLASS_Y + L.TUBE_R - math.sqrt(L.TUBE_R ** 2 - d2)


def ring(pts, y):
    return [(x, y(x, z) if callable(y) else y, z) for x, z in pts]


def loft(rings, mats, flip):
    """Bands between rings; a material is a name or a function of the band's edge."""
    n = len(rings[0])
    vs = [v for r in rings for v in r]
    fs, ids = [], []
    for k in range(len(rings) - 1):
        for i in range(n):
            j = (i + 1) % n
            f = (k * n + i, k * n + j, (k + 1) * n + j, (k + 1) * n + i)
            fs.append(f[::-1] if flip else f)
            m = mats[k]
            ids.append(M[m(rings[k][i], rings[k][j]) if callable(m) else m])
    PARTS.append((vs, fs, ids))


def fill(loops, y, mat, ny):
    """The flat face at y between an outline and holes in it."""
    bm = bmesh.new()
    edges = []
    for lp in loops:
        vs = [bm.verts.new((x, y, z)) for x, z in lp]
        edges += [bm.edges.new((vs[i], vs[(i + 1) % len(vs)])) for i in range(len(vs))]
    bmesh.ops.triangle_fill(bm, use_beauty=True, use_dissolve=False, edges=edges)
    bm.normal_update()
    for f in bm.faces:
        if f.normal.y * ny < 0:
            f.normal_flip()
    bm.verts.index_update()
    assert bm.faces, "nothing filled"
    PARTS.append(([tuple(v.co) for v in bm.verts], [tuple(v.index for v in f.verts) for f in bm.faces], [M[mat]] * len(bm.faces)))
    bm.free()


def rect(x0, x1, z0, z1):
    return [(x1, z1), (x0, z1), (x0, z0), (x1, z0)]


def quad(x0, x1, z0, z1, y, mat, ny=-1, nx=1, nz=1):
    vs = [(x0 + (x1 - x0) * i / nx, y, z0 + (z1 - z0) * j / nz) for j in range(nz + 1) for i in range(nx + 1)]
    fs = []
    for j in range(nz):
        for i in range(nx):
            a = j * (nx + 1) + i
            f = (a, a + 1, a + nx + 2, a + nx + 1)
            fs.append(f if ny < 0 else f[::-1])
    PARTS.append((vs, fs, [M[mat]] * len(fs)))


def box(x0, x1, y0, y1, z0, z1, mat, skip=""):
    """Faces are named by the side they are on: x X y Y z Z."""
    vs = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    faces = {"x": (0, 1, 3, 2), "X": (4, 6, 7, 5), "y": (0, 4, 5, 1), "Y": (2, 3, 7, 6), "z": (0, 2, 6, 4), "Z": (1, 5, 7, 3)}
    fs = [f for k, f in faces.items() if k not in skip]
    PARTS.append((vs, fs, [M[mat]] * len(fs)))


def recess(x0, x1, z0, z1, depth, wall, floor, nz=1):
    y0, y1 = L.FRONT, L.FRONT + depth
    vs = [(x, y, z) for y in (y0, y1) for x, z in rect(x0, x1, z0, z1)]
    PARTS.append((vs, [(i, (i + 1) % 4, 4 + (i + 1) % 4, 4 + i) for i in range(4)], [M[wall]] * 4))
    quad(x0, x1, z0, z1, y1, floor, nz=nz)


def cyl(x, z, y0, y1, r, mat, seg=12):
    """Along y, standing out of the back at y0."""
    rs = [[(x + q * math.cos(2 * math.pi * i / seg), y, z + q * math.sin(2 * math.pi * i / seg)) for i in range(seg)] for y, q in ((y0, r), (y1, r), (y1, r * .55), (y1 - 6, r * .55))]
    loft(rs, [mat] * 3, True)
    n = len(PARTS[-1][0])
    PARTS[-1][0].append((x, y1 - 6, z))
    PARTS[-1][1].extend((n, 3 * seg + (i + 1) % seg, 3 * seg + i) for i in range(seg))
    PARTS[-1][2].extend([M["dark"]] * seg)


def outline(d=0.0):
    z0 = L.BODY_Z
    return loop(0, (z0 + L.TOP) / 2, L.HW - d, (L.TOP - z0) / 2 - d, max(L.WRAP_R - d, .5), seg=3, nx=8, nz=6)


def wood(a, b):
    return "wood_top" if abs(b[0] - a[0]) > abs(b[2] - a[2]) else "wood_side"


def body():
    F, (w0, w1) = L.FRONT, L.WRAP_Y
    m = L.MASK_R
    # The shell from the mask's front edge to the rear panel
    rings = [ring(outline(m), F), ring(outline(m * .3), F + m * .7), ring(outline(), w0), ring(outline(), (w0 + w1) / 2),
             ring(outline(), w1 - 2), ring(outline(2), w1), ring(outline(16), w1), ring(outline(16), L.REAR_Y)]
    loft(rings, ["silver", "silver", wood, wood, wood, "back", "back"], True)

    sx, sz = L.SCREEN_X, L.SCREEN_Z
    opening = loop(sx, sz, *L.OPENING)
    px0, px1, pz0, pz1 = L.PANEL
    gx0, gx1, gz0, gz1 = L.GRILLE
    fill([outline(m), opening, rect(*L.PANEL), rect(*L.GRILLE), rect(*L.BADGE)], F, "silver", -1)
    recess(*L.PANEL, L.RECESS, "silver", "panel")
    recess(*L.GRILLE, L.RECESS + .5, "silver", "grille", nz=10)
    recess(*L.BADGE, .6, "silver", "badge")

    # The surround: silver lip, dark band down to the glass, the glass outside the picture
    lip = loop(sx, sz, *L.LIP[:3])
    loft([ring(opening, F), ring(lip, F + L.LIP[3]), ring(loop(sx, sz, *L.STEP[:3]), F + L.STEP[3]), ring(loop(sx, sz, *L.GLASS), tube_y),
          ring(loop(sx, sz, *L.EDGE), tube_y)], ["silver", "dark", "dark", "glassedge"], False)

    # Controls on the black panel
    py = F + L.RECESS
    quad(*L.DISPLAY, py - .3, "display")
    box(L.BUTTON[0], L.BUTTON[1], py - 2, py, L.BUTTON[2], L.BUTTON[3], "button", "Y")
    kx0, kx1, kz0, kz1 = L.KEYS
    for i in range(2):
        for j in range(2):
            x = kx0 + (kx1 - kx0) * i / 2
            z = kz0 + (kz1 - kz0) * j / 2
            box(x + 1, x + (kx1 - kx0) / 2 - 1, py - 1.5, py, z + 1, z + (kz1 - kz0) / 2 - 1, "key", "Y")

    # Plinth
    x0, x1, y0, y1, h = L.PLINTH
    box(x0, x1, y0, y1, 0, h, "plinth", "Z")
    # The underside between the shell's ring and the plinth is the shell's own bottom band

    # Back: panel and hood
    hx, hz = L.HOOD_X, L.HOOD_Z
    h0, h1 = loop(hx, hz, *L.HOOD0), loop(hx, hz, *L.HOOD1)
    fill([outline(16), h0], L.REAR_Y, "back", 1)
    mid = [(a[0] + (b[0] - a[0]) * .9, a[1] + (b[1] - a[1]) * .9) for a, b in zip(h0, h1)]
    end = loop(hx, hz, L.HOOD1[0] - 5, L.HOOD1[1] - 5, L.HOOD1[2] - 4)

    def vent(a, b):
        return "vent" if abs(b[2] - a[2]) < 1e-6 else "back"

    loft([ring(h0, L.REAR_Y), ring(mid, L.BACK - 16), ring(h1, L.BACK - 4), ring(end, L.BACK)], [vent, "back", "back"], True)
    fill([end], L.BACK, "back", 1)
    ax, az, ar = L.AERIAL
    cyl(ax, az, L.REAR_Y, L.REAR_Y + 14, ar, "socket")
    cyl(ax + 34, az, L.REAR_Y, L.REAR_Y + 14, ar, "socket")


def make(name, parts, mats):
    vs, fs, ids = [], [], []
    for v, f, i in parts:
        n = len(vs)
        vs += [tuple(c / 1000 for c in p) for p in v]
        fs += [tuple(n + k for k in face) for face in f]
        ids += i
    me = bpy.data.meshes.new(name)
    me.from_pydata(vs, [], fs)
    for n in mats:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    me.polygons.foreach_set("material_index", ids)
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    return ob


def finish(ob, angle=32):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()
    ob.data.polygons.foreach_set("use_smooth", [True] * len(ob.data.polygons))
    ob.data.set_sharp_from_angle(angle=math.radians(angle))
    ob.data.update()


def unwrap(ob):
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=.006, area_weight=0.0, scale_to_bounds=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    uv = ob.data.uv_layers[0]
    a = np.zeros(len(uv.data) * 2, np.float32)
    uv.data.foreach_get("uv", a)
    a = a.reshape(-1, 2)
    a[:, 0] = .02 + a[:, 0] * .98  # the strip at u < 0.02 is the lamp's swatch
    uv.data.foreach_set("uv", a.ravel())


def nodes_for(mat, mode, img):
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    geo = nt.nodes.new("ShaderNodeNewGeometry")
    if mode == "normal":
        sh = nt.nodes.new("ShaderNodeBsdfPrincipled")
        kind = mat.name
        if kind in ("grille", "vent"):
            sep = nt.nodes.new("ShaderNodeSeparateXYZ")
            nt.links.new(geo.outputs["Position"], sep.inputs[0])
            mul = nt.nodes.new("ShaderNodeMath")
            mul.operation = "MULTIPLY"
            pitch = L.GRILLE_PITCH if kind == "grille" else 10.0
            mul.inputs[1].default_value = 2 * math.pi / (pitch / 1000)
            nt.links.new(sep.outputs["Z" if kind == "grille" else "X"], mul.inputs[0])
            sin = nt.nodes.new("ShaderNodeMath")
            sin.operation = "SINE"
            nt.links.new(mul.outputs[0], sin.inputs[0])
            h = sin.outputs[0]
            if kind == "vent":
                for op, lim in (("GREATER_THAN", L.REAR_Y + 14), ("LESS_THAN", L.BACK - 26)):
                    c = nt.nodes.new("ShaderNodeMath")
                    c.operation = op
                    c.inputs[1].default_value = lim / 1000
                    nt.links.new(sep.outputs["Y"], c.inputs[0])
                    m = nt.nodes.new("ShaderNodeMath")
                    m.operation = "MULTIPLY"
                    nt.links.new(h, m.inputs[0])
                    nt.links.new(c.outputs[0], m.inputs[1])
                    h = m.outputs[0]
            bump = nt.nodes.new("ShaderNodeBump")
            bump.inputs["Strength"].default_value = 1.0
            bump.inputs["Distance"].default_value = .003 if kind == "grille" else .0012
            nt.links.new(h, bump.inputs["Height"])
            nt.links.new(bump.outputs[0], sh.inputs["Normal"])
        nt.links.new(sh.outputs[0], out.inputs[0])
    else:
        sh = nt.nodes.new("ShaderNodeEmission")
        if mode == "id":
            v = (M[mat.name] + 1) / 32
            sh.inputs[0].default_value = (v, v, v, 1)
        else:
            vm = nt.nodes.new("ShaderNodeVectorMath")
            vm.operation = "MULTIPLY_ADD"
            s = 1.0 if mode == "pos" else .5
            vm.inputs[1].default_value = (s, s, s)
            vm.inputs[2].default_value = (.5, .5, .5)
            nt.links.new(geo.outputs["Position" if mode == "pos" else "Normal"], vm.inputs[0])
            nt.links.new(vm.outputs[0], sh.inputs[0])
        nt.links.new(sh.outputs[0], out.inputs[0])
    t = nt.nodes.new("ShaderNodeTexImage")
    t.image = img
    nt.nodes.active = t


def bake(ob):
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.use_denoising = False
    T = L.TEX
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    for mode, kind, samples in (("pos", "EMIT", 1), ("nrm", "EMIT", 1), ("id", "EMIT", 1), ("normal", "NORMAL", 4), ("ao", "AO", 96)):
        img = bpy.data.images.new("bake_" + mode, T, T, alpha=False, float_buffer=True)
        img.colorspace_settings.name = "Non-Color"
        for m in ob.data.materials:
            nodes_for(m, "normal" if mode in ("normal", "ao") else mode, img)
        sc.cycles.samples = samples
        bpy.ops.object.bake(type=kind, margin=8, use_clear=True)
        a = np.zeros(T * T * 4, np.float32)
        img.pixels.foreach_get(a)
        a = a.reshape(T, T, 4)[::-1, :, :3]
        np.save(os.path.join(WORK, mode + ".npy"), a[..., 0] if mode in ("id", "ao") else a)
        bpy.data.images.remove(img)


def count(o):
    o.data.calc_loop_triangles()
    return len(o.data.loop_triangles)


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    body()
    tv = make("TV_mesh", PARTS, MATS)
    finish(tv)
    unwrap(tv)
    print("TRIS body", count(tv))
    bake(tv)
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

    nt.links.new(tex("tv27_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("tv27_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("tv27_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.get("glTF Material Output")
    if not grp:
        grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    if glow:
        mat["emissive_on"] = list(glow)
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mesh = bpy.data.objects["TV_mesh"]
    mesh.name = mesh.data.name = "TV"
    mesh.data.materials.clear()
    mesh.data.materials.append(material("tv27"))
    mesh.data.polygons.foreach_set("material_index", [0] * len(mesh.data.polygons))

    # The picture, on the tube's face
    (hx, hz), nx, nz = L.SCREEN, 24, 18
    vs, fs, uvs = [], [], []
    for j in range(nz + 1):
        for i in range(nx + 1):
            x, z = L.SCREEN_X + hx * (2 * i / nx - 1), L.SCREEN_Z + hz * (2 * j / nz - 1)
            vs.append((x, tube_y(x, z) + L.SCREEN_BACK, z))
            uvs.append((i / nx, j / nz))
    for j in range(nz):
        for i in range(nx):
            a = j * (nx + 1) + i
            fs.append((a, a + 1, a + nx + 2, a + nx + 1))
    PARTS.clear()
    PARTS.append((vs, fs, [0] * len(fs)))
    screen = make("Screen", PARTS, [])
    uv = screen.data.uv_layers.new(name="UVMap")
    for lp in screen.data.loops:
        uv.data[lp.index].uv = uvs[lp.vertex_index]
    plain = bpy.data.materials.new("Screen")
    plain.use_nodes = True
    b = plain.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (.012, .014, .014, 1)
    b.inputs["Roughness"].default_value = .3
    screen.data.materials.append(plain)
    finish(screen, 180)

    # The lamp beside the mains button, its origin in its middle
    x, z, r = L.LED
    y = L.FRONT + L.RECESS
    PARTS.clear()
    ring0 = [(r * math.cos(2 * math.pi * i / 10), 0, r * math.sin(2 * math.pi * i / 10)) for i in range(10)]
    ring1 = [(.6 * a, -1.0, .6 * c) for a, _, c in ring0]
    M["led"] = 0
    loft([ring0, ring1], ["led"], False)
    PARTS[0][0].append((0, -1.2, 0))
    PARTS[0][1].extend((20, 10 + (i + 1) % 10, 10 + i) for i in range(10))
    PARTS[0][2].extend([0] * 10)
    led = make("LED_Power", PARTS, [])
    uv = led.data.uv_layers.new(name="UVMap")
    for d in uv.data:
        d.uv = (.008, .5)
    led.data.materials.append(material("tv27_Led", (1.0, .08, .04)))
    finish(led, 60)
    led.location = (x / 1000, y / 1000, z / 1000)

    screen.parent = led.parent = mesh
    for o in (mesh, screen, led):
        print("TRIS", o.name, count(o))
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "tv27.glb"), export_format="GLB", export_tangents=True, export_extras=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "tv27.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
