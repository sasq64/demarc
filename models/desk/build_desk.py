"""Build the desk. Run through build.sh:
  blender -b --python-exit-code 1 -P build_desk.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
RECTS, _ = L.pack()
DIRS = {"x-": (-1, 0, 0), "x+": (1, 0, 0), "y-": (0, -1, 0), "y+": (0, 1, 0), "z-": (0, 0, -1), "z+": (0, 0, 1)}
BIAS = {"z+": .003, "z-": .003, "y-": .002, "y+": .002, "x-": 0, "x+": 0}


def to_object(bm, name):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    return ob


def make_board(name, box, bevel, seg, cls):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    lo, hi = Vector(box[0::2]), Vector(box[1::2])
    for v in bm.verts:
        v.co = Vector([(lo[i] + hi[i]) / 2 + v.co[i] * (hi[i] - lo[i]) for i in range(3)])
    if bevel:
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=bevel, segments=seg, profile=0.5, affect="EDGES", clamp_overlap=True)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    uv = bm.loops.layers.uv.new("UVMap")
    keep = [f for f in DIRS if cls.get(f, "mid") != "skip"]
    dead = []
    for f in bm.faces:
        n = f.normal
        if any(n.dot(DIRS[k]) > 0.999 for k in DIRS if k not in keep):
            dead.append(f)
            continue
        k = max(keep, key=lambda k: n.dot(DIRS[k]) + BIAS[k])
        i, j = L.AXES[k[0]]
        r = RECTS[name, k]
        for l in f.loops:
            l[uv].uv = r.uv(l.vert.co[i] - lo[i], l.vert.co[j] - lo[j])
    bmesh.ops.delete(bm, geom=dead, context="FACES")
    return to_object(bm, name)


def make_knob(name, x, y, z):
    bm = bmesh.new()
    n, prof = L.KNOB_SEG, L.KNOB
    rings = []
    for r, h in prof[:-1]:
        rings.append([bm.verts.new((x + r * math.cos(2 * math.pi * i / n), y - h, z + r * math.sin(2 * math.pi * i / n))) for i in range(n)])
    tip = bm.verts.new((x, y - prof[-1][1], z))
    uv = bm.loops.layers.uv.new("UVMap")
    arc = L.knob_arc()
    strip, disc = RECTS[name, "strip"], RECTS[name, "disc"]
    c = L.STRIP_R + 1
    for k in range(len(rings) - 1):
        for i in range(n):
            f = bm.faces.new((rings[k][i], rings[k + 1][i], rings[k + 1][(i + 1) % n], rings[k][(i + 1) % n]))
            for l, (kk, ii) in zip(f.loops, ((k, i), (k + 1, i), (k + 1, i + 1), (k, i + 1))):
                if k < L.KNOB_RIM:
                    l[uv].uv = strip.uv(ii / n * 2 * math.pi * L.STRIP_R, arc[kk])
                else:
                    l[uv].uv = disc.uv(l.vert.co.x - x + c, l.vert.co.z - z + c)
    for i in range(n):
        f = bm.faces.new((rings[-1][i], tip, rings[-1][(i + 1) % n]))
        for l in f.loops:
            l[uv].uv = disc.uv(l.vert.co.x - x + c, l.vert.co.z - z + c)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return to_object(bm, name)


def join(obs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    if len(obs) > 1:
        bpy.ops.object.join()
    obs[0].name = obs[0].data.name = name
    return obs[0]


def bake_ao(body, drawers):
    sc = bpy.context.scene
    img = bpy.data.images.new("ao", L.SIZE, L.SIZE, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    for o in [body] + drawers:
        o.data.materials.append(mat)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 128
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.3
    sc.render.bake.margin = 4

    def bake(obs):
        bpy.ops.object.select_all(action="DESELECT")
        for o in obs:
            o.select_set(True)
        bpy.context.view_layer.objects.active = obs[0]
        bpy.ops.object.bake(type="AO")

    # The body with the drawers in, then the drawers as they look pulled out.
    sc.render.bake.use_clear = True
    bake([body])
    sc.render.bake.use_clear = False
    body.hide_render = True
    for d in drawers:
        for e in drawers:
            e.hide_render = e is not d
        bake([d])
    for o in [body] + drawers:
        o.hide_render = False
        o.data.materials.clear()
    a = np.zeros(L.SIZE * L.SIZE * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(L.SIZE, L.SIZE, 4)[..., 0])
    bpy.data.images.remove(img)


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    parts = {}
    for name, node, box, _, bevel, seg, _, cls in L.BOARDS:
        parts.setdefault(node, []).append(make_board(name, box, bevel, seg, cls))
    for name, node, x, y, z in L.KNOBS:
        parts[node].append(make_knob(name, x, y, z))
    root = bpy.data.objects.new("Desk", None)
    bpy.context.collection.objects.link(root)
    root.empty_display_size = 0.2
    obs = []
    for node, ps in parts.items():
        o = join(ps, node)
        o.data.transform(Matrix.Scale(0.001, 4))
        o.parent = root
        if node != "Desk_Body":
            i = int(node[-1]) - 1
            z0, z1 = L.DRAWERS[i]
            org = Vector((sum(L.DRAWER_X) / 2000, L.DRAWER_Y[0] / 1000, (z0 + z1) / 2000))
            o.data.transform(Matrix.Translation(-org))
            o.location = org
        bpy.context.view_layer.objects.active = o
        m = o.modifiers.new("wn", "WEIGHTED_NORMAL")
        m.keep_sharp, m.weight = True, 100
        bpy.ops.object.modifier_apply(modifier="wn")
        obs.append(o)
    bpy.context.view_layer.update()
    for o in obs:
        o.data.calc_loop_triangles()
        print("TRIS", o.name, len(o.data.loop_triangles))
    print("TRIS total", sum(len(o.data.loop_triangles) for o in obs))
    bake_ao(obs[0], obs[1:])
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("Desk")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("desk_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("desk_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("desk_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(mat)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "desk.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "desk.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
