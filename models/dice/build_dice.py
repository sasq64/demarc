"""Build dice.glb (the collection Low) and dice.blend (Low, and High with the numerals cut in).
  blender -b -t 5 --python-exit-code 1 -P build_dice.py"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

RECTS, _ = L.pack()
MM = 0.001
E1 = Vector((0.79, 0.23, 0.57)).normalized()
E2 = E1.cross(Vector((-0.31, 0.88, 0.36))).normalized()


def srgb(c):
    return [((v / 255 + 0.055) / 1.055) ** 2.4 if v > 10 else v / 255 / 12.92 for v in c] + [1.0]


def material():
    mat = bpy.data.materials.new("dice")
    mat.use_nodes = True
    # Closed meshes: one side only.
    mat.use_backface_culling = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("dice_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("dice_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("dice_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def plain(name, color):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    b = mat.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = srgb(color)
    b.inputs["Roughness"].default_value = 0.3
    return mat


def closed(bm):
    return all(len(e.link_faces) == 2 for e in bm.edges)


def low(name, mat, coll):
    d = L.die(name)
    verts, polys = L.mesh(name, L.SEGMENTS[name], L.RINGS.get(name, 1))
    bm = bmesh.new()
    uv = bm.loops.layers.uv.new("UVMap")
    vs = [bm.verts.new(p) for p, _ in verts]
    swatch = RECTS[name, "plain"]
    for ids, fi in polys:
        f = bm.faces.new([vs[i] for i in ids])
        f.smooth = True
        for l in f.loops:
            if fi is None:
                p = (l.vert.co - Vector(d.centre)) * L.PLAIN_SPREAD
                l[uv].uv = swatch.uv(L.PLAIN / 2 + p.dot(E1), L.PLAIN / 2 + p.dot(E2))
            else:
                face = d.faces[fi]
                p = l.vert.co - Vector(face["c"])
                l[uv].uv = RECTS[name, fi].uv(p.dot(Vector(face["u"])) - face["box"][0], p.dot(Vector(face["v"])) - face["box"][1])
    assert closed(bm), name
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bmesh.ops.scale(bm, vec=(MM, MM, MM), verts=bm.verts)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.normals_split_custom_set_from_vertices([n for _, n in verts])
    me.materials.append(mat)
    o = bpy.data.objects.new(name, me)
    coll.objects.link(o)
    o.location = Vector(L.place(name)) * MM
    print("TRIS", name, len(me.polygons))
    return o


_glyphs = {}


def glyph(text, font):
    """The digits as a closed mesh at Blender's size 1, z from -1 to 1, about the middle of their ink."""
    if text in _glyphs:
        return _glyphs[text]
    cu = bpy.data.curves.new("t", "FONT")
    cu.body, cu.font, cu.size, cu.extrude, cu.resolution_u = text, font, 1.0, 1.0, 8
    o = bpy.data.objects.new("t", cu)
    bpy.context.scene.collection.objects.link(o)
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(o)
    bm = bmesh.new()
    bm.from_mesh(me)
    bpy.data.meshes.remove(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    assert closed(bm), "the text %r is not a closed mesh" % text
    xs, ys = [v.co.x for v in bm.verts], [v.co.y for v in bm.verts]
    mx, my = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    print("GLYPH", text, "ink %.3f x %.3f em" % (max(xs) - min(xs), max(ys) - min(ys)))
    _glyphs[text] = ([(v.co.x - mx, v.co.y - my, v.co.z) for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces])
    bm.free()
    return _glyphs[text]


def cutter(face, font):
    """What is cut out of one face: its numerals, from DEPTH under it to above it."""
    c, u, v, n = (Vector(face[k]) for k in "cuvn")
    bm = bmesh.new()

    def add(points, faces):
        vs = [bm.verts.new(c + u * x + v * y + n * (0.5 if z > 0 else -L.DEPTH)) for x, y, z in points]
        for ids in faces:
            bm.faces.new([vs[i] for i in ids])

    for nm in face["numerals"]:
        flat = glyph("1", font)[0]
        em = nm["h"] / (max(p[1] for p in flat) - min(p[1] for p in flat))
        a = math.radians(nm["angle"])
        ca, sa = math.cos(a), math.sin(a)
        turn = lambda x, y: (nm["x"] + ca * x - sa * y, nm["y"] + sa * x + ca * y)
        points, faces = glyph(nm["text"], font)
        add([(*turn(x * em * nm["sx"], y * em), z) for x, y, z in points], faces)
        if nm["bar"]:
            x0, y0, x1, y1 = nm["bar"]
            box = [(*turn(x, y), z) for z in (-1, 1) for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))]
            add(box, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    assert closed(bm)
    for f in bm.faces:
        f.material_index = 1
    return bm


def high(name, white, font, coll):
    d = L.die(name)
    verts, polys = L.mesh(name, L.HIGH_SEGMENTS, L.HIGH_RINGS)
    bm = bmesh.new()
    vs = [bm.verts.new(p) for p, _ in verts]
    for ids, _ in polys:
        bm.faces.new([vs[i] for i in ids])
    assert closed(bm), name
    me = bpy.data.meshes.new(name + "_High")
    bm.to_mesh(me)
    bm.free()
    body = plain("dice_" + name.lower(), L.COLORS[name])
    me.materials.append(body)
    me.materials.append(white)
    o = bpy.data.objects.new(name + "_High", me)
    coll.objects.link(o)
    size = [max(v.co[k] for v in me.vertices) - min(v.co[k] for v in me.vertices) for k in range(3)]
    for i, face in enumerate(d.faces):
        cm = bpy.data.meshes.new("cut")
        cb = cutter(face, font)
        cb.to_mesh(cm)
        cb.free()
        cm.materials.append(body)
        cm.materials.append(white)
        co = bpy.data.objects.new("cut", cm)
        coll.objects.link(co)
        before = len(o.data.polygons)
        mod = o.modifiers.new("cut", "BOOLEAN")
        mod.operation, mod.solver, mod.object = "DIFFERENCE", "MANIFOLD", co
        with bpy.context.temp_override(object=o, active_object=o):
            bpy.ops.object.modifier_apply(modifier=mod.name)
        bpy.data.objects.remove(co)
        bpy.data.meshes.remove(cm)
        after = len(o.data.polygons)
        print("CUT", name, i, face["number"], before, "->", after)
        assert after > before + 8 * len(face["numerals"]), (name, i, "the boolean cut nothing")
    me = o.data
    now = [max(v.co[k] for v in me.vertices) - min(v.co[k] for v in me.vertices) for k in range(3)]
    assert all(abs(a - b) < 1e-4 for a, b in zip(size, now)), (name, "the cutters left something", size, now)
    bm = bmesh.new()
    bm.from_mesh(me)
    assert closed(bm), name + ": open after the cuts"
    assert sum(f.material_index == 1 for f in bm.faces) > 20 * len(d.faces), name + ": the recess is not white"
    bmesh.ops.scale(bm, vec=(MM, MM, MM), verts=bm.verts)
    for f in bm.faces:
        f.smooth = True
    bm.to_mesh(me)
    bm.free()
    me.set_sharp_from_angle(angle=math.radians(40))
    mod = o.modifiers.new("normals", "WEIGHTED_NORMAL")
    mod.keep_sharp, mod.weight = True, 100
    with bpy.context.temp_override(object=o, active_object=o):
        bpy.ops.object.modifier_apply(modifier=mod.name)
    x, y, z = L.place(name)
    o.location = Vector((x, y + L.HIGH_Y, z)) * MM
    print("HIGH", name, "faces", len(me.polygons))


bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.unit_settings.system = "METRIC"
lo = bpy.data.collections.new("Low")
sc.collection.children.link(lo)
mat = material()
total = 0
for name in L.DICE:
    total += len(low(name, mat, lo).data.polygons)
print("TRIS all", total)
bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "dice.glb"), export_format="GLB", export_tangents=True,
                          export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
# Each by itself, as a thing to put in a box of a game.
os.makedirs(os.path.join(HERE, "props"), exist_ok=True)
for o in lo.objects:
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "props", o.name.lower() + ".glb"), export_format="GLB",
                              use_selection=True, export_animations=False, export_yup=True, export_image_format="AUTO",
                              export_cameras=False, export_lights=False)
hi = bpy.data.collections.new("High")
sc.collection.children.link(hi)
white = plain("dice_white", L.WHITE)
white.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.55
font = bpy.data.fonts.load(L.FONT)
for name in L.DICE:
    high(name, white, font, hi)
path = os.path.join(HERE, "dice.blend")
bpy.context.preferences.filepaths.save_version = 0
bpy.ops.wm.save_as_mainfile(filepath=path)
bpy.ops.file.make_paths_relative()
bpy.ops.wm.save_as_mainfile(filepath=path)
