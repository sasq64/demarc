"""Build the rec room's four lamps. Run through build.sh:
  blender -b -t 5 --python-exit-code 1 -P build_reclamps.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
MATS = "brass wood ceramic black glass fabric lining opal".split()
M = {n: i for i, n in enumerate(MATS)}
AO = 1024
TAU = 2 * math.pi
ZUP = Matrix.Identity(4)
YOUT = Matrix.Rotation(-math.pi / 2, 4, "X")  # a lathe's axis along +Y


def part(verts, faces, mat, sharp=40):
    """Faces are wound by whoever makes them: no recalc, which turns open shells inside out."""
    me = bpy.data.meshes.new("part")
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    ids = [M[m] for m in mat] if isinstance(mat, (list, tuple)) else [M[mat]] * len(faces)
    me.polygons.foreach_set("material_index", ids)
    me.polygons.foreach_set("use_smooth", [True] * len(faces))
    bm = bmesh.new()
    bm.from_mesh(me)
    lim = math.radians(sharp)
    for e in bm.edges:
        e.smooth = len(e.link_faces) == 2 and e.calc_face_angle() < lim and e.link_faces[0].material_index == e.link_faces[1].material_index
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new("part", me)
    bpy.context.collection.objects.link(ob)
    return ob


def join(obs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    if len(obs) > 1:
        bpy.ops.object.join()
    obs[0].name = obs[0].data.name = name
    return obs[0]


def lathe(prof, n, xf=ZUP, sharp=40, close=False):
    """Turn (r, h, material) points about Z, anticlockwise profiles facing out."""
    vs, rings = [], []
    for r, h, _ in prof:
        if r < 1e-6:
            rings.append([len(vs)])
            vs.append((0, 0, h))
        else:
            rings.append(list(range(len(vs), len(vs) + n)))
            vs += [(r * math.cos(TAU * i / n), r * math.sin(TAU * i / n), h) for i in range(n)]
    fs, ms = [], []
    m = len(prof)
    for i in range(m if close else m - 1):
        a, b = rings[i], rings[(i + 1) % m]
        for k in range(n):
            j = (k + 1) % n
            if len(a) == 1:
                fs.append((a[0], b[j], b[k]))
            elif len(b) == 1:
                fs.append((a[k], a[j], b[0]))
            else:
                fs.append((a[k], a[j], b[j], b[k]))
            ms.append(prof[i][2])
    return part([xf @ Vector(v) for v in vs], fs, ms, sharp)


def sweep(pts, r, n, mat, ref, closed=False, sharp=80):
    """A tube along pts, its section started at `ref`."""
    pts = [Vector(p) for p in pts]
    m = len(pts)
    rings, nrm = [], Vector(ref)
    for i, p in enumerate(pts):
        if closed:
            t = (pts[(i + 1) % m] - pts[i - 1]).normalized()
        else:
            t = (pts[min(i + 1, m - 1)] - pts[max(i - 1, 0)]).normalized()
        nrm = (nrm - t * nrm.dot(t)).normalized()
        bi = t.cross(nrm)
        rings.append([p + r * (math.cos(TAU * k / n) * nrm + math.sin(TAU * k / n) * bi) for k in range(n)])
    vs = [p for ring in rings for p in ring]
    fs = [(i * n + k, i * n + (k + 1) % n, ((i + 1) % m) * n + (k + 1) % n, ((i + 1) % m) * n + k)
          for i in range(m if closed else m - 1) for k in range(n)]
    return part(vs, fs, mat, sharp)


def link(z, turned):
    a, b, w, r = L.LINK
    pts = [(-a, 0), (-b, w), (b, w), (a, 0), (b, -w), (-b, -w)]
    p3 = [(0, v, z + u) if turned else (v, 0, z + u) for u, v in pts]
    return sweep(p3, r, 3, "brass", (1, 0, 0) if turned else (0, 1, 0), closed=True, sharp=70)


def pendant():
    obs = [lathe(L.P_CANOPY, 16), lathe(L.P_CAP, 16), lathe(L.P_SOCKET, 10)]
    z0, z1 = L.P_CHAIN
    a, r = L.LINK[0], L.LINK[3]
    n = round((z0 - z1 - 2 * a) / (2 * a - 2 * r)) + 1
    pitch = (z0 - z1 - 2 * a) / (n - 1)
    for i in range(n):
        obs.append(link(z0 - a - i * pitch, i % 2 == 1))
    w = L.P_WALL
    prof = [(r, z, "glass") for r, z in L.P_SHADE] + [(r - w, z - 0.4 * w, "glass") for r, z in reversed(L.P_SHADE[:-1:2])]
    prof[-1] = (prof[-1][0], L.P_SHADE[0][1], "glass")
    prof.insert(len(L.P_SHADE), (L.P_SHADE[-1][0] - w, L.P_SHADE[-1][1], "glass"))
    return join(obs, "Pendant"), lathe(prof, 28, sharp=35, close=True)


def fabric_shade(z0, z1, r0, r1, neck):
    w, t = L.S_WALL, L.TRIM
    k = (r1 - r0) / (z1 - z0)
    prof = [(r0, z0, "fabric"), (r0 + k * t, z0 + t, "fabric"), (r1 - k * t, z1 - t, "fabric"), (r1, z1, "fabric"),
            (r1 - w, z1, "lining"), (r0 - w, z0, "fabric")]
    shade = lathe(prof, 28, sharp=35, close=True)
    # the harp, the spider under the upper rim and the finial
    top = z1 - 12
    obs = []
    for s in (-1, 1):
        obs.append(sweep([(s * 14, 0, neck), (s * 44, 0, neck + 12), (s * 62, 0, neck + 55), (s * 62, 0, top - 90), (s * 44, 0, top - 28), (s * 5, 0, top)],
                         2.2, 4, "brass", (0, 1, 0), sharp=60))
    for i in range(3):
        c, s = math.cos(TAU * i / 3 + 0.5), math.sin(TAU * i / 3 + 0.5)
        obs.append(sweep([(6 * c, 6 * s, top + 1), ((r1 - w - 12 * k) * c, (r1 - w - 12 * k) * s, z1 - 3)], 1.8, 3, "brass", (0, 0, 1)))
    obs.append(lathe([(0, top - 3, "brass"), (9, top - 3, "brass"), (9, top + 4, "brass"), (4, top + 8, "brass"), (8, z1 + 2, "brass"),
                      (8, z1 + 6, "brass"), (0, z1 + L.FINIAL, "")], 8))
    return shade, obs


def table_lamp():
    shade, obs = fabric_shade(*L.T_SHADE, L.T_NECK)
    return join([lathe(L.T_BASE, 20, sharp=42)] + obs, "Table_Lamp"), shade


def floor_lamp():
    shade, obs = fabric_shade(*L.F_SHADE, L.F_NECK)
    return join([lathe(L.F_BASE[:6], 24, sharp=30), lathe(L.F_BASE[5:], 10, sharp=42)] + obs, "Floor_Lamp"), shade


def stair_light():
    plate = lathe(L.W_PLATE, 20, YOUT, 30)
    plate.name = plate.data.name = "Stair_Light"
    return plate, lathe([(r, y, "opal") for r, y in L.globe()], 20, YOUT, 180)


def unwrap(obs):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
        o.data.uv_layers.new(name="UVMap")
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.0, scale_to_bounds=False)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    f = {"brass": 0.8, "wood": 1.0, "ceramic": 1.0, "black": 0.5, "glass": 1.0, "fabric": 0.8, "lining": 0.6, "opal": 0.7}
    for o in obs:
        me = o.data
        uv = np.zeros(len(me.loops) * 2)
        me.uv_layers["UVMap"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for p in me.polygons:
            for li in p.loop_indices:
                uv[li] *= f[MATS[p.material_index]]
        me.uv_layers["UVMap"].data.foreach_set("uv", uv.ravel())
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=0.004, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")


def dump(obs):
    """Triangles in UV space, with positions in mm in the lamp's frame, for make_textures.py."""
    out = {k: [] for k in ("uv", "pos", "mat", "obj")}
    for oi, o in enumerate(obs):
        me = o.data
        me.calc_loop_triangles()
        co = np.zeros(len(me.vertices) * 3)
        me.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3) * 1000 + (np.array(o.location) * 1000 if o.parent else 0)
        uv = np.zeros(len(me.loops) * 2)
        me.uv_layers["UVMap"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for t in me.loop_triangles:
            out["uv"].append(uv[list(t.loops)])
            out["pos"].append(co[list(t.vertices)])
            out["mat"].append(t.material_index)
            out["obj"].append(oi)
        print("TRIS", o.name, len(me.loop_triangles))
    np.savez(os.path.join(WORK, "tris.npz"), mats=MATS, **{k: np.array(v) for k, v in out.items()})
    return len(out["mat"])


def bake_ao(bodies, glows):
    """Occlusion of the bodies alone: what glows is lit from inside and is left white."""
    sc = bpy.context.scene
    img = bpy.data.images.new("ao", AO, AO, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    ds = []
    for o in bodies:
        d = o.copy()
        d.data = o.data.copy()
        sc.collection.objects.link(d)
        ds.append(d)
    for o in bodies + glows:
        o.hide_render = True
    d = join(ds, "bake")
    d.data.materials.clear()
    d.data.materials.append(mat)
    d.data.polygons.foreach_set("material_index", [0] * len(d.data.polygons))
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 96
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.12
    bpy.ops.object.select_all(action="DESELECT")
    d.select_set(True)
    bpy.context.view_layer.objects.active = d
    bpy.ops.object.bake(type="AO", margin=4)
    a = np.zeros(AO * AO * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO, AO, 4)[..., 0])
    bpy.data.objects.remove(d)
    for o in bodies + glows:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    root = bpy.data.objects.new("RecLamps", None)
    bpy.context.collection.objects.link(root)
    bodies, glows = [], []
    for name, make in zip(L.NODES, (pendant, table_lamp, floor_lamp, stair_light)):
        b, g = make()
        bulb = Vector(L.BULB[name])
        g.data.transform(Matrix.Translation(-bulb))
        for o in (b, g):
            o.data.transform(Matrix.Scale(0.001, 4))
        g.name = g.data.name = name + "_Glow"
        b.parent, b.location = root, L.STAND[name]
        g.parent, g.location = b, bulb / 1000
        bodies.append(b)
        glows.append(g)
    obs = [o for pair in zip(bodies, glows) for o in pair]
    unwrap(obs)
    bpy.context.view_layer.update()
    print("TRIS all", dump(obs))
    bake_ao(bodies, glows)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("RecLamps")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("reclamps_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("reclamps_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("reclamps_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mat = material()
    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        o.data.materials.clear()
        o.data.materials.append(mat)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm.to_mesh(o.data)
        bm.free()
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "reclamps.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "reclamps.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
