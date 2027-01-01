"""Build the waste paper bin. Run through build.sh:
  blender -b -t 5 --python-exit-code 1 -P build_trashcan.py -- geo|final <workdir>"""

import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
AO = 512


def lathe():
    """Turn the profile about Z from the seam at +Y: triangles, their UVs and a normal for each vertex."""
    n, prof, vv = L.SEG, L.PROFILE, L.vs()
    uu = [L.U0 + (L.U1 - L.U0) * k / n for k in range(n + 1)]
    ang = [math.pi / 2 + 2 * math.pi * k / n for k in range(n)]
    vs, ns, rings = [], [], []
    for r, z, nr, nz, _ in prof:
        h = math.hypot(nr, nz)
        if r < 1e-6:
            rings.append([len(vs)])
            vs.append((0, 0, z))
            ns.append((0, 0, 1))
            continue
        rings.append(list(range(len(vs), len(vs) + n)))
        vs += [(r * math.cos(a), r * math.sin(a), z) for a in ang]
        ns += [(nr / h * math.cos(a), nr / h * math.sin(a), nz / h) for a in ang]
    fs, uvs = [], []
    for i in range(len(prof) - 1):
        a, b = rings[i], rings[i + 1]
        for k in range(n):
            j = (k + 1) % n
            p, q = (uu[k], vv[i]), (uu[k + 1], vv[i])
            if len(b) == 1:
                fs.append((a[k], a[j], b[0]))
                uvs.append([p, q, ((uu[k] + uu[k + 1]) / 2, vv[i + 1])])
                continue
            s, t = (uu[k + 1], vv[i + 1]), (uu[k], vv[i + 1])
            fs += [(a[k], a[j], b[j]), (a[k], b[j], b[k])]
            uvs += [[p, q, s], [p, s, t]]
    return vs, fs, uvs, ns


def part(name, vs, fs, uvs, ns):
    me = bpy.data.meshes.new(name)
    me.from_pydata(vs, [], fs)
    me.polygons.foreach_set("use_smooth", [True] * len(fs))
    uv = me.uv_layers.new(name="UVMap")
    for p, f in zip(me.polygons, uvs):
        for li, c in zip(p.loop_indices, f):
            uv.data[li].uv = c
    me.transform(Matrix.Scale(0.001, 4))
    me.update()
    assert all(p.normal.dot(ns[v]) > 0.3 for p in me.polygons for v in p.vertices), "a face is turned"
    me.normals_split_custom_set_from_vertices(ns)
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    return ob


def bake_ao(ob):
    sc = bpy.context.scene
    bpy.ops.mesh.primitive_plane_add(size=3, location=(0, 0, 0))  # the floor
    floor = bpy.context.object
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    img = bpy.data.images.new("ao", AO, AO, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    ob.data.materials.append(mat)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 256
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.3
    bpy.ops.object.bake(type="AO", margin=4)
    a = np.zeros(AO * AO * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO, AO, 4)[..., 0])
    bpy.data.objects.remove(floor)
    ob.data.materials.clear()
    bpy.data.materials.remove(mat)
    bpy.data.images.remove(img)


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    ob = part("TrashCan", *lathe())
    print("TRIS", len(ob.data.polygons))
    bake_ao(ob)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("TrashCan")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("trashcan_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("trashcan_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("trashcan_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    ob = bpy.data.objects["TrashCan"]
    ob.data.materials.clear()
    ob.data.materials.append(material())
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "trashcan.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "trashcan.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
