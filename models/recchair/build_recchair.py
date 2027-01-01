"""Build the chair. Run through build.sh:
  blender -b --python-exit-code 1 -P build_recchair.py -- geo|final <workdir>"""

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
RECTS, _ = L.pack()
DIRS = {"x-": (-1, 0, 0), "x+": (1, 0, 0), "y-": (0, -1, 0), "y+": (0, 1, 0), "z-": (0, 0, -1), "z+": (0, 0, 1)}
BIAS = {"z+": .003, "z-": .003, "x-": .002, "x+": .002, "y-": 0, "y+": 0}


def make_board(name, box, bevel, seg, cls):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    lo, hi = Vector(box[0::2]), Vector(box[1::2])
    for v in bm.verts:
        v.co = Vector([(lo[i] + hi[i]) / 2 + v.co[i] * (hi[i] - lo[i]) for i in range(3)])
    if bevel:
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=bevel, segments=seg, profile=0.5, affect="EDGES", clamp_overlap=True)
    for axis, at in L.CUTS.get(name, ()):
        no = [0, 0, 0]
        no[axis] = 1
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=[at * c for c in no], plane_no=no)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    uv = bm.loops.layers.uv.new("UVMap")
    keep = [f for f in DIRS if cls.get(f, "mid") != "skip"]
    dead, side = [], {}
    for f in bm.faces:
        n = f.normal
        if any(n.dot(DIRS[k]) > 0.999 for k in DIRS if k not in keep):
            dead.append(f)
        else:
            side[f] = max(keep, key=lambda k: n.dot(DIRS[k]) + BIAS[k])
    for f, k in side.items():
        i, j = L.AXES[k[0]]
        r = RECTS[name, k]
        for l in f.loops:
            l[uv].uv = r.uv(l.vert.co[i] - lo[i], l.vert.co[j] - lo[j])
    if name in L.POSTS:
        for v in bm.verts:
            v.co.y = lo.y + (v.co.y - lo.y) * (L.post_front(v.co.z) - lo.y) / (hi.y - lo.y)
    if name in L.SLATS:
        for v in bm.verts:
            v.co.y -= L.bow(v.co.x)
    bmesh.ops.delete(bm, geom=dead, context="FACES")
    bm.normal_update()
    bmesh.ops.triangulate(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    return ob


def bake_ao(ob):
    sc = bpy.context.scene
    img = bpy.data.images.new("ao", L.SIZE, L.SIZE, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    ob.data.materials.append(mat)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 128
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.3
    sc.render.bake.margin = 4
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.bake(type="AO")
    ob.data.materials.clear()
    a = np.zeros(L.SIZE * L.SIZE * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(L.SIZE, L.SIZE, 4)[..., 0])
    bpy.data.images.remove(img)


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    obs = [make_board(name, box, bevel, seg, cls) for name, _, box, _, bevel, seg, _, cls in L.BOARDS]
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    o = bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.join()
    o.name = o.data.name = "Chair"
    o.data.transform(Matrix.Scale(0.001, 4))
    m = o.modifiers.new("wn", "WEIGHTED_NORMAL")
    m.keep_sharp, m.weight = True, 100
    bpy.ops.object.modifier_apply(modifier="wn")
    print("TRIS", len(o.data.polygons))
    bake_ao(o)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("RecChair")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("recchair_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("recchair_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("recchair_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    o = bpy.data.objects["Chair"]
    o.data.materials.clear()
    o.data.materials.append(material())
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "recchair.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "recchair.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
