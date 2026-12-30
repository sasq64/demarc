"""Build the night light. Run through build.sh:
  blender -b -t 5 --python-exit-code 1 -P build_nightlight.py -- geo|final <workdir>"""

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
MATS = "orange opal white cord".split()
M = {n: i for i, n in enumerate(MATS)}
AO = 256


def part(name, vs, fs, uvs, ms, sharp=50):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in vs], [], fs)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    me.polygons.foreach_set("material_index", [M[m] for m in ms])
    me.polygons.foreach_set("use_smooth", [True] * len(fs))
    uv = me.uv_layers.new(name="UVMap")
    for p, f in zip(me.polygons, uvs):
        for li, c in zip(p.loop_indices, f):
            uv.data[li].uv = c
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mid = sum((v.co for v in bm.verts), Vector()) / len(bm.verts)
    if sum(f.normal.dot(f.calc_center_median() - mid) for f in bm.faces) < 0:  # an open shell can come out inside out
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    lim = math.radians(sharp)
    for e in bm.edges:
        e.smooth = len(e.link_faces) == 2 and e.calc_face_angle() < lim
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    return ob


def lathe(prof, mats, n, strip, dz=0.0):
    """Turn (r, z) points about Z, with the atlas strip (v0, v1) laid along the profile."""
    d = [math.dist(a, b) for a, b in zip(prof, prof[1:])]
    v0, v1 = strip
    vv = [v0 + (v1 - v0) * sum(d[:i]) / sum(d) for i in range(len(prof))]
    uu = [0.01 + 0.98 * k / n for k in range(n + 1)]
    vs, rings = [], []
    for r, z in prof:
        if r < 1e-6:
            rings.append([len(vs)])
            vs.append((0, 0, z + dz))
        else:
            rings.append(list(range(len(vs), len(vs) + n)))
            vs += [(r * math.cos(2 * math.pi * k / n), r * math.sin(2 * math.pi * k / n), z + dz) for k in range(n)]
    fs, uvs, ms = [], [], []
    for i in range(len(prof) - 1):
        a, b = rings[i], rings[i + 1]
        for k in range(n):
            j = (k + 1) % n
            mid = (uu[k] + uu[k + 1]) / 2
            if len(a) == 1:
                fs.append((a[0], b[k], b[j]))
                uvs.append([(mid, vv[i]), (uu[k], vv[i + 1]), (uu[k + 1], vv[i + 1])])
            elif len(b) == 1:
                fs.append((a[k], a[j], b[0]))
                uvs.append([(uu[k], vv[i]), (uu[k + 1], vv[i]), (mid, vv[i + 1])])
            else:
                fs.append((a[k], a[j], b[j], b[k]))
                uvs.append([(uu[k], vv[i]), (uu[k + 1], vv[i]), (uu[k + 1], vv[i + 1]), (uu[k], vv[i + 1])])
            ms.append(mats[i])
    return vs, fs, uvs, ms


def cord(base):
    """A square tube lying on the shelf, its sections across X, shut at the far end."""
    r, pts = L.CORD_R, L.CORD
    v0, v1 = L.STRIPS["cord"]
    d = [math.dist(a, b) for a, b in zip(pts, pts[1:])]
    uu = [0.01 + 0.5 * sum(d[:i]) / sum(d) for i in range(len(pts))]
    vv = [v0 + (v1 - v0) * k / 4 for k in range(5)]
    off = [(0, -r), (r, 0), (0, r), (-r, 0)]  # y, z: a corner down, on the shelf
    vs = [(x, y + a, r + b) for x, y in pts for a, b in off]
    fs, uvs = [], []
    for i in range(len(pts) - 1):
        for k in range(4):
            j = (k + 1) % 4
            fs.append((base + 4 * i + k, base + 4 * i + j, base + 4 * i + 4 + j, base + 4 * i + 4 + k))
            uvs.append([(uu[i], vv[k]), (uu[i], vv[k + 1]), (uu[i + 1], vv[k + 1]), (uu[i + 1], vv[k])])
    e = base + 4 * (len(pts) - 1)
    fs.append((e, e + 1, e + 2, e + 3))
    uvs.append([(0.6, v0), (0.63, v0), (0.63, v1), (0.6, v1)])
    return vs, fs, uvs, ["cord"] * len(fs)


def dump(obs):
    """Triangles in UV space, with positions in mm, for make_textures.py."""
    out = {k: [] for k in ("uv", "pos", "mat")}
    for o in obs:
        me = o.data
        me.calc_loop_triangles()
        uv = np.zeros(len(me.loops) * 2)
        me.uv_layers["UVMap"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for t in me.loop_triangles:
            out["uv"].append(uv[list(t.loops)])
            out["pos"].append([(o.matrix_world @ me.vertices[v].co)[:] for v in t.vertices])
            out["mat"].append(t.material_index)
    np.savez(os.path.join(WORK, "tris.npz"), mats=MATS, uv=np.array(out["uv"]), pos=np.array(out["pos"]) * 1000, mat=np.array(out["mat"]))
    return len(out["mat"])


def bake_ao(obs):
    sc = bpy.context.scene
    dup = []
    for o in obs:
        d = o.copy()
        d.data = o.data.copy()
        d.parent = None
        d.matrix_world = o.matrix_world
        sc.collection.objects.link(d)
        dup.append(d)
    for o in obs:
        o.hide_render = True
    bpy.ops.object.select_all(action="DESELECT")
    for d in dup:
        d.select_set(True)
    bpy.context.view_layer.objects.active = dup[0]
    bpy.ops.object.join()
    j = dup[0]
    bpy.ops.mesh.primitive_plane_add(size=2, location=(0, 0, 0))  # the shelf
    j.select_set(True)
    bpy.context.object.select_set(False)
    bpy.context.view_layer.objects.active = j
    shelf = [o for o in sc.objects if o.type == "MESH" and o not in obs and o != j][0]
    img = bpy.data.images.new("ao", AO, AO, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    j.data.materials.clear()
    j.data.materials.append(mat)
    j.data.polygons.foreach_set("material_index", [0] * len(j.data.polygons))
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 256
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.06
    bpy.ops.object.bake(type="AO", margin=4)
    a = np.zeros(AO * AO * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO, AO, 4)[..., 0])
    bpy.data.objects.remove(j)
    bpy.data.objects.remove(shelf)
    for o in obs:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    vs, fs, uvs, ms = lathe(L.FOOT, ["white"] * (len(L.FOOT) - 1), L.SEG_FOOT, L.STRIPS["foot"])
    root = part("NightLight", vs, fs, uvs, ms)
    c = part("cord", *cord(0))
    c.select_set(True)
    root.select_set(True)
    bpy.context.view_layer.objects.active = root
    bpy.ops.object.join()
    glow = part("NightLight_Glow", *lathe(L.shade(), L.SHADE_MATS, L.SEG_SHADE, L.STRIPS["shade"], -L.GLOW_Z))
    for o in (root, glow):
        o.data.transform(Matrix.Scale(0.001, 4))
    glow.parent = root
    glow.location = (0, 0, L.GLOW_Z / 1000)
    bpy.context.view_layer.update()
    print("TRIS", dump([root, glow]))
    bake_ao([root, glow])
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("NightLight")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("nightlight_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("nightlight_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("nightlight_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "nightlight.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "nightlight.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
