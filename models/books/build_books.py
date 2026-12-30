"""Build the books, each a node where layout.poses() has it in the room.
  blender -b --python-exit-code 1 -P build_books.py"""

import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

RECTS, _ = L.pack()
DIRS = {"x-": (-1, 0, 0), "x+": (1, 0, 0), "y-": (0, -1, 0), "y+": (0, 1, 0), "z-": (0, 0, -1), "z+": (0, 0, 1)}
BIAS = {"z+": .003, "z-": .003, "x-": .002, "x+": .002, "y-": 0, "y+": 0}


def block(bm, uv, name, box, parts):
    made = bmesh.ops.create_cube(bm, size=1.0)["verts"]
    lo, hi = Vector(box[0::2]), Vector(box[1::2])
    for v in made:
        v.co = Vector([(lo[i] + hi[i]) / 2 + v.co[i] * (hi[i] - lo[i]) for i in range(3)])
    edges = list(dict.fromkeys(e for v in made for e in v.link_edges))  # in the same order every time
    made = bmesh.ops.bevel(bm, geom=edges, offset=L.BEVEL, segments=1, profile=0.5, affect="EDGES", clamp_overlap=True)["faces"]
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
        r = RECTS[name, parts[k]]
        flat = (name, parts[k]) not in RECTS or r.P == L.FLAT[0] and r.Q == L.FLAT[1]
        for l in f.loops:
            l[uv].uv = r.uv(r.P / 2, r.Q / 2) if flat else r.uv(l.vert.co[i] - lo[i], l.vert.co[j] - lo[j])
    bmesh.ops.delete(bm, geom=dead, context="FACES")


def material():
    mat = bpy.data.materials.new("Books")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("books_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("books_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("books_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.context.scene.unit_settings.system = "METRIC"
mat, poses = material(), L.poses()
for book in L.BOOKS:
    bm = bmesh.new()
    uv = bm.loops.layers.uv.new("UVMap")
    for box, parts in L.pieces(book):
        block(bm, uv, book[0], box, parts)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    me = bpy.data.meshes.new(book[0])
    bm.to_mesh(me)
    bm.free()
    me.transform(Matrix.Scale(0.001, 4))
    me.materials.append(mat)
    o = bpy.data.objects.new(book[0], me)
    bpy.context.collection.objects.link(o)
    at, rows = poses[book[0]]
    o.matrix_world = Matrix.Translation(at) @ Matrix(rows).to_4x4()
    print("TRIS", book[0], len(me.polygons))
bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "books.glb"), export_format="GLB", export_tangents=True,
                          export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
path = os.path.join(HERE, "books.blend")
bpy.context.preferences.filepaths.save_version = 0
bpy.ops.wm.save_as_mainfile(filepath=path)
bpy.ops.file.make_paths_relative()
bpy.ops.wm.save_as_mainfile(filepath=path)
