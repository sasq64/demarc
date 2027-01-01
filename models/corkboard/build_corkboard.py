"""Build the notice board. Run through build.sh: blender -b -t 5 --python-exit-code 1 -P build_corkboard.py"""

import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

points, faces, uvs = [], [], []


def quad(corners, places):
    """Anticlockwise from the front."""
    first = len(points)
    points.extend(corners)
    for own in ((0, 1, 2), (0, 2, 3)):
        faces.append([first + i for i in own])
        uvs.append([L.uv(*places[i]) for i in own])


def steps(length):
    n = round(length / L.CELL)
    return [length * i / n for i in range(n + 1)]


def cork():
    xs, zs = steps(L.CORK_W), steps(L.CORK_H)
    at = lambda x, z: Vector((x - L.CORK_W / 2, -L.CORK, z - L.CORK_H / 2))
    for x0, x1 in zip(xs, xs[1:]):
        for z0, z1 in zip(zs, zs[1:]):
            own = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
            quad([at(*p) for p in own], [(L.CORK_AT[0] + x, L.CORK_AT[1] + z) for x, z in own])


def side(along, inward, length, edge, v):
    """One side of the frame, mitred: from its left end, seen from the front with the cork over it."""
    start = -along * length / 2 - inward * edge / 2
    ts = L.across()
    n = round(length / L.CELL)
    for (d0, h0), (d1, h1), t0, t1 in zip(L.PROFILE, L.PROFILE[1:], ts, ts[1:]):
        at = lambda i, d: d + (length - 2 * d) * i / n
        place = lambda s, d, h: start + along * s + inward * d + Vector((0, -h, 0))
        for i in range(n):
            own = [(at(i, d0), d0, h0, t0), (at(i + 1, d0), d0, h0, t0), (at(i + 1, d1), d1, h1, t1), (at(i, d1), d1, h1, t1)]
            quad([place(s, d, h) for s, d, h, _ in own], [(L.EDGE + s, v + t) for s, _, _, t in own])


def material():
    mat = bpy.data.materials.new("CorkBoard")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", f"corkboard_{name}.png"))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("basecolor", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(tex("orm", "Non-Color").outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("normal", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.context.scene.unit_settings.system = "METRIC"
cork()
X, Z = Vector((1, 0, 0)), Vector((0, 0, 1))
for (along, inward, length, edge), v in zip(((X, Z, L.W, L.H), (Z, -X, L.H, L.W), (-X, -Z, L.W, L.H), (-Z, X, L.H, L.W)), L.SIDES):
    side(along, inward, length, edge, v)
me = bpy.data.meshes.new("CorkBoard")
me.from_pydata(points, [], faces)
layer = me.uv_layers.new(name="UVMap")
for p, own in zip(me.polygons, uvs):
    for i, c in zip(p.loop_indices, own):
        layer.data[i].uv = c
me.transform(Matrix.Scale(0.001, 4))
me.update()
ob = bpy.data.objects.new("CorkBoard", me)
bpy.context.collection.objects.link(ob)
me.materials.append(material())
bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "corkboard.glb"), export_format="GLB", export_tangents=True,
                          export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
path = os.path.join(HERE, "corkboard.blend")
bpy.context.preferences.filepaths.save_version = 0
bpy.ops.wm.save_as_mainfile(filepath=path)
bpy.ops.file.make_paths_relative()
bpy.ops.wm.save_as_mainfile(filepath=path)
