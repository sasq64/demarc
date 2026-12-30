"""Build the cassette player. Run through build.sh:
  blender -b --python-exit-code 1 -P build_boombox.py -- geo|final <workdir>"""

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
RECTS, _ = L.pack()
DIRS = {"x-": (-1, 0, 0), "x+": (1, 0, 0), "y-": (0, -1, 0), "y+": (0, 1, 0), "z-": (0, 0, -1), "z+": (0, 0, 1)}
BIAS = {"z+": .003, "z-": .003, "y-": .002, "y+": .002, "x-": 0, "x+": 0}


def middle(part):
    r = RECTS[part]
    return r.uv(r.P / 2, r.Q / 2)


def block(bm, uv, box, bevel, parts):
    made = bmesh.ops.create_cube(bm, size=1.0)["verts"]
    lo, hi = Vector(box[0::2]), Vector(box[1::2])
    for v in made:
        v.co = Vector([(lo[i] + hi[i]) / 2 + v.co[i] * (hi[i] - lo[i]) for i in range(3)])
    edges = list(dict.fromkeys(e for v in made for e in v.link_edges))  # in the same order every time
    made = bmesh.ops.bevel(bm, geom=edges, offset=bevel, segments=2 if bevel > 3 else 1, profile=0.5, affect="EDGES", clamp_overlap=True)["faces"]
    faces = list(dict.fromkeys(f for g in made for v in g.verts for f in v.link_faces))
    bmesh.ops.recalc_face_normals(bm, faces=faces)
    dead = []
    for f in faces:
        n = f.normal
        if any(n.dot(DIRS[k]) > 0.999 for k in DIRS if k not in parts):
            dead.append(f)
            continue
        k = max(parts, key=lambda k: n.dot(DIRS[k]) + BIAS[k])
        i, j = L.AXES[k[0]]
        r = RECTS[parts[k]]
        for l in f.loops:
            l[uv].uv = middle(parts[k]) if parts[k] in L.FLATS else r.uv(l.vert.co[i] - lo[i], l.vert.co[j] - lo[j])
    bmesh.ops.delete(bm, geom=dead, context="FACES")


def lathe(bm, uv, part, profile, seg, at, out, u, v, c):
    """Turn a profile (radius, height), given from the middle outwards, about `out` at `at`.
    Its UVs are the disc it makes when flattened, around (c, c) of its rectangle."""
    at, out, u, v = (Vector(a) for a in (at, out, u, v))
    r, arc = RECTS[part], [0.0]
    for (r0, h0), (r1, h1) in zip(profile, profile[1:]):
        arc.append(arc[-1] + math.hypot(r1 - r0, h1 - h0))
    ang = [2 * math.pi * i / seg for i in range(seg)]
    tip = bm.verts.new(at + out * profile[0][1])
    rings = [[bm.verts.new(at + out * h + (u * math.cos(a) + v * math.sin(a)) * rad) for a in ang] for rad, h in profile[1:]]
    spot = lambda k, i: r.uv(c + arc[k] * math.cos(ang[i % seg]), c + arc[k] * math.sin(ang[i % seg]))
    made = []
    for i in range(seg):
        f = bm.faces.new((tip, rings[0][i], rings[0][(i + 1) % seg]))
        for l, t in zip(f.loops, (r.uv(c, c), spot(1, i), spot(1, i + 1))):
            l[uv].uv = t
        made.append(f)
        for k in range(len(rings) - 1):
            f = bm.faces.new((rings[k][i], rings[k + 1][i], rings[k + 1][(i + 1) % seg], rings[k][(i + 1) % seg]))
            for l, t in zip(f.loops, (spot(k + 1, i), spot(k + 2, i), spot(k + 2, i + 1), spot(k + 1, i + 1))):
                l[uv].uv = t
            made.append(f)
    for f in made:
        if f.normal.dot(f.calc_center_median() - at) < 0:
            f.normal_flip()


def tube(bm, uv, part, a, b, radius, seg):
    a, b = Vector(a), Vector(b)
    made = bmesh.ops.create_cone(bm, cap_ends=True, segments=seg, radius1=radius, radius2=radius, depth=(b - a).length,
                                 matrix=Matrix.Translation((a + b) / 2) @ (b - a).to_track_quat("Z", "Y").to_matrix().to_4x4())["verts"]
    for f in {f for v in made for f in v.link_faces}:
        for l in f.loops:
            l[uv].uv = middle(part)


def mesh():
    bm = bmesh.new()
    uv = bm.loops.layers.uv.new("UVMap")
    for _, box, bevel, parts in L.BLOCKS:
        block(bm, uv, box, bevel, parts)
    c = L.cone_arc()[-1] + 1
    for s in (-1, 1):
        lathe(bm, uv, "speaker", L.CONE, L.CONE_SEG, (s * L.SPEAKER[0], -L.HD, L.SPEAKER[1]), (0, -1, 0), (1, 0, 0), (0, 0, 1), c)
    rad, far, seg, y, z = L.KNOB
    lathe(bm, uv, "knob", ((0, far), (rad - 4, far), (rad, far - 1.5), (rad, 0)), seg, (L.HW, y, z), (1, 0, 0), (0, 1, 0), (0, 0, 1), rad + far + 1)
    (x, y), way, tubes = L.AERIAL
    at, way = Vector((x, y, L.H)), Vector(way)
    tube(bm, uv, "black", at - Vector((0, 0, 1)), at + Vector((0, 0, 5)), 6.0, 12)
    for radius, length in tubes:
        tube(bm, uv, "chrome", at, at + way * length, radius, L.AERIAL_SEG)
        at = at + way * length
    tube(bm, uv, "chrome", at, at + way * 5, 3.0, L.AERIAL_SEG)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    me = bpy.data.meshes.new("Boombox")
    bm.to_mesh(me)
    bm.free()
    me.transform(Matrix.Scale(0.001, 4))
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.set_sharp_from_angle(angle=math.radians(40))
    ob = bpy.data.objects.new("Boombox", me)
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
    sc.world.light_settings.distance = 0.1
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
    o = mesh()
    print("TRIS", len(o.data.polygons))
    bake_ao(o)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("Boombox")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("boombox_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("boombox_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("boombox_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    o = bpy.data.objects["Boombox"]
    o.data.materials.clear()
    o.data.materials.append(material())
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "boombox.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "boombox.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
