"""Build the TAC-2 joystick. Run through build.sh:
  blender -b --python-exit-code 1 -P build_tac2.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
MATS = "case plate under step dark boot shaft neck ball button bezel foot".split()
M = {n: i for i, n in enumerate(MATS)}
SEG, EDGE = 7, 10  # points of a corner, parts of a side
AO_SIZE = 1024


def new_obj(name, verts, faces, ids):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    me.polygons.foreach_set("material_index", ids)
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    return ob


def rect(h, r, y=0.0):
    """A rounded square of half the side h about (0, y), counter-clockwise from
    the right side: always the same number of points."""
    out = []
    for cx, cy, a in ((h - r, h - r, 0), (r - h, h - r, 90), (r - h, r - h, 180), (h - r, r - h, 270)):
        arc = [(cx + r * math.cos(math.radians(a + 90 * i / SEG)), cy + r * math.sin(math.radians(a + 90 * i / SEG))) for i in range(SEG + 1)]
        if out:
            p, q = out[-1], arc[0]
            out += [(p[0] + (q[0] - p[0]) * k / EDGE, p[1] + (q[1] - p[1]) * k / EDGE) for k in range(1, EDGE)]
        out += arc
    p, q = out[-1], out[0]
    out += [(p[0] + (q[0] - p[0]) * k / EDGE, p[1] + (q[1] - p[1]) * k / EDGE) for k in range(1, EDGE)]
    # Begin in the middle of the right side, so that a ring's seam is not at a corner
    k = len(out) - EDGE // 2
    out = out[k:] + out[:k]
    return [(x, v + y) for x, v in out]


FLAT = rect(L.W - L.ROUND, L.CORNER - L.ROUND, L.BASE_Y)
ANGLES = [math.atan2(y, x) for x, y in FLAT]


def circle(r):
    return [(r * math.cos(a), r * math.sin(a)) for a in ANGLES]


def loft(name, rings, mats, cap0=None, cap1=None):
    """Bands between rings of (x, y, z), each band with a material. Rings go
    counter-clockwise seen from outside the first one."""
    n = len(rings[0])
    vs = [v for r in rings for v in r]
    fs, ids = [], []
    for k in range(len(rings) - 1):
        for i in range(n):
            j = (i + 1) % n
            fs.append((k * n + i, (k + 1) * n + i, (k + 1) * n + j, k * n + j))
            ids.append(M[mats[k]])
    if cap0:
        fs.append(tuple(range(n)))
        ids.append(M[cap0])
    if cap1:
        base = (len(rings) - 1) * n
        fs.append(tuple(reversed(range(base, base + n))))
        ids.append(M[cap1])
    return new_obj(name, vs, fs, ids)


def lathe(name, profile, mats, seg, at=(0, 0), cap=None, close=False):
    """Turn (radius, z) about the vertical through `at`, from the top down."""
    rings = [[(at[0] + r * math.cos(2 * math.pi * i / seg), at[1] + r * math.sin(2 * math.pi * i / seg), z) for i in range(seg)] for r, z in profile]
    return loft(name, rings, mats, cap, "dark" if close else None)


def fillet(a, b, c, d, n):
    """Around the corner b of a profile, from d before it to d after it."""
    a, b, c = (Vector(p) for p in (a, b, c))
    p, q = b + (a - b).normalized() * d, b + (c - b).normalized() * d
    return [tuple(p * (1 - t) ** 2 + b * 2 * t * (1 - t) + q * t * t) for t in (i / n for i in range(n + 1))]


def join(obs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    if len(obs) > 1:
        bpy.ops.object.join()
    obs[0].name = obs[0].data.name = name
    return obs[0]


# ---------------------------------------------------------------- parts

def body():
    top = L.H
    rings = [[(x, y, top + z) for x, y in circle(r)] for r, z in L.DOME]
    mats = ["plate"] * (len(L.DOME) - 1)
    # The flat of the plate, and its edge as a band of its own: what is metal goes by triangle
    for inset, mat in ((L.PLATE_EDGE, "plate"), (0, "case")):
        rings.append([(x, y, top) for x, y in rect(L.PLATE - inset, L.PLATE_R - inset)])
        mats.append(mat)
    # The flat top, out to where its edge begins to round
    last = rect(L.PLATE, L.PLATE_R)
    for t in (.5, 1):
        rings.append([(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, top) for a, b in zip(last, FLAT)])
        mats.append("case")
    for a in (15, 30, 45, 60, 75, 90):
        d = L.ROUND * math.sin(math.radians(a))
        z = top - L.ROUND + L.ROUND * math.cos(math.radians(a))
        rings.append([(x, y, z) for x, y in rect(L.W - L.ROUND + d, L.CORNER - L.ROUND + d, L.BASE_Y)])
        mats.append("case")

    def ring(inset, z, mat):
        rings.append([(x, y, z) for x, y in rect(L.W - inset, L.CORNER - inset, L.BASE_Y)])
        mats.append(mat)

    ring(0, L.SEAM + .5, "case")
    ring(.35, L.SEAM, "case")
    ring(L.STEP, L.SEAM, "step")
    low = L.STEP + L.TAPER
    ring(low - .15, L.BOTTOM + 2.2, "under")
    ring(low + .5, L.BOTTOM + .7, "under")
    ring(low + 1.8, L.BOTTOM, "under")
    for h in (36, 22, 8):
        rings.append([(x, y, L.BOTTOM) for x, y in rect(h, min(L.CORNER - low - 1.8, h * .45), L.BASE_Y)])
        mats.append("under")
    obs = [loft("body", rings, mats, None, "under")]

    for s in (-1, 1):
        at = (s * L.BUTTON[0], L.BUTTON[1])
        z = top + L.BEZEL_H
        prof = [(L.BUTTON_R + .35, top - 3.0), (L.BUTTON_R + .35, z - .15), (L.BUTTON_R + .6, z), (L.BEZEL_R - .5, z), (L.BEZEL_R, z - .5), (L.BEZEL_R, top - L.ROUND)]
        obs.append(lathe("bezel", prof, ["dark", "bezel", "bezel", "bezel", "bezel"], 24, at))
    for sx in (-1, 1):
        for sy in (-1, 1):
            at = (sx * L.FOOT, sy * L.FOOT + L.BASE_Y)
            prof = [(L.FOOT_R, L.BOTTOM + .3), (L.FOOT_R, .3), (L.FOOT_R - .3, 0)]
            obs.append(lathe("foot", prof, ["foot", "foot"], 14, at, close=True))
            obs[-1].data.polygons[len(obs[-1].data.polygons) - 1].material_index = M["foot"]
    return finish(join(obs, "Joystick_Body"))


def button(s):
    """About its own origin, on the base's top."""
    r, h = L.BUTTON_R, L.BUTTON_H
    prof = [(3.6, h - .16), (7.2, h - .04), (9.0, h - .12), (r - .4, h - .75), (r, h - 1.7), (r, -3.6)]
    ob = lathe("Button_" + ("Right" if s > 0 else "Left"), prof, ["button"] * 5, 24, cap="button")
    return finish(ob)


def stick():
    """About the pivot."""
    R = L.BOOT_R
    up = lambda r: math.sqrt(R * R - r * r)
    prof, mats = [], []

    def add(r, z, mat):
        prof.append((r, z))
        mats.append(mat)

    c = L.BALL_Z - L.PIVOT
    a0 = math.asin(L.NECK_R / L.BALL_R)
    n = 11
    add(L.BALL_R * math.sin(.05), c + L.BALL_R * math.cos(.05), "ball")
    for i in range(1, n + 1):
        a = math.pi - (math.pi - a0) * i / n
        add(L.BALL_R * math.sin(a), c - L.BALL_R * math.cos(a), "ball")
    z = c - L.BALL_R * math.cos(a0)
    mats[-1] = "neck"
    add(L.NECK_R, z - L.NECK_H, "neck")
    add(L.SHAFT_R, z - L.NECK_H, "shaft")
    z0 = up(L.COLLAR_R) + L.COLLAR_H
    for t in (.33, .66, 1):
        add(L.SHAFT_R, z - L.NECK_H + (z0 - z + L.NECK_H) * t, "shaft")
    mats[-1] = "boot"
    add(L.COLLAR_R - .5, z0, "boot")
    add(L.COLLAR_R, z0 - .5, "boot")
    add(L.COLLAR_R, up(L.COLLAR_R), "boot")
    for a in (26, 34, 42, 50, 58):
        add(R * math.sin(math.radians(a)), R * math.cos(math.radians(a)), "boot")
    ob = lathe("Stick", prof, mats[:-1], 32, cap="ball")
    return finish(ob)


def finish(ob):
    me = ob.data
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.set_sharp_from_angle(angle=math.radians(38))
    return ob


# ---------------------------------------------------------------- uv

def density(m, p, n):
    """How closely a triangle is looked at."""
    if m == "plate" or (m == "case" and n.z > .5 and p.z > (L.H - 1.5) / 1000):
        return 1.5
    if m in ("under", "foot"):
        return .55
    if m in ("dark", "step"):
        return .4
    if m in ("ball", "boot", "neck"):
        return .7
    return 1.0


def unwrap(obs):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
        o.data.uv_layers.new(name="UVMap")
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.0, scale_to_bounds=False)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    for o in obs:
        scale_islands(o)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=0.003, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")


def scale_islands(o):
    me = o.data
    uv = np.zeros(len(me.loops) * 2)
    me.uv_layers[0].data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    parent = list(range(len(me.polygons)))

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    seen = {}
    for p in me.polygons:
        for li in p.loop_indices:
            k = (me.loops[li].vertex_index, round(uv[li][0], 5), round(uv[li][1], 5))
            if k in seen:
                parent[find(p.index)] = find(seen[k])
            else:
                seen[k] = p.index
    at = o.matrix_world
    score = {}
    for p in me.polygons:
        f = density(MATS[p.material_index], at @ p.center, p.normal)
        s = score.setdefault(find(p.index), {})
        s[f] = s.get(f, 0) + p.area
    best = {k: max(v, key=v.get) for k, v in score.items()}
    for p in me.polygons:
        f = best[find(p.index)]
        for li in p.loop_indices:
            uv[li] *= f
    me.uv_layers[0].data.foreach_set("uv", uv.ravel())


# ---------------------------------------------------------------- stages

def dump(obs):
    """Triangles in UV space, with positions in mm in the joystick's axes, for make_textures.py."""
    out = {k: [] for k in ("uv", "pos", "nrm", "mat")}
    for o in obs:
        me = o.data
        me.calc_loop_triangles()
        co = np.array([o.matrix_world @ v.co for v in me.vertices]) * 1000
        uv = np.zeros(len(me.loops) * 2)
        me.uv_layers[0].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for t in me.loop_triangles:
            out["uv"].append(uv[list(t.loops)])
            out["pos"].append(co[list(t.vertices)])
            out["nrm"].append(t.normal[:])
            out["mat"].append(t.material_index)
    np.savez(os.path.join(WORK, "tris.npz"), mats=MATS, **{k: np.array(v) for k, v in out.items()})
    return len(out["mat"])


def bake_ao(obs):
    sc = bpy.context.scene
    dup = []
    for o in obs:
        d = o.copy()
        d.data = o.data.copy()
        sc.collection.objects.link(d)
        dup.append(d)
        o.hide_render = True
    j = join(dup, "AO")
    img = bpy.data.images.new("ao", AO_SIZE, AO_SIZE, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    j.data.materials.clear()
    j.data.materials.append(mat)
    j.data.polygons.foreach_set("material_index", [0] * len(j.data.polygons))
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 128
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.03
    bpy.ops.object.select_all(action="DESELECT")
    j.select_set(True)
    bpy.context.view_layer.objects.active = j
    bpy.ops.object.bake(type="AO", margin=6)
    a = np.zeros(AO_SIZE * AO_SIZE * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO_SIZE, AO_SIZE, 4)[..., 0])
    bpy.data.objects.remove(j)
    for o in obs:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    root = bpy.data.objects.new("TAC_2", None)
    root.empty_display_size = .02
    bpy.context.collection.objects.link(root)
    parts = [(body(), (0, 0, 0)), (stick(), (0, 0, L.PIVOT)), (button(-1), (-L.BUTTON[0], L.BUTTON[1], L.H)), (button(1), (L.BUTTON[0], L.BUTTON[1], L.H))]
    obs = []
    for o, at in parts:
        o.data.transform(Matrix.Scale(0.001, 4))
        o.location = Vector(at) / 1000
        o.parent = root
        obs.append(o)
    bpy.context.view_layer.update()
    unwrap(obs)
    for o in obs:
        bpy.context.view_layer.objects.active = o
        m = o.modifiers.new("wn", "WEIGHTED_NORMAL")
        m.keep_sharp, m.weight = True, 80
        bpy.ops.object.modifier_apply(modifier="wn")
    print("TRIS", dump(obs), [(o.name, len(o.data.polygons)) for o in obs])
    bake_ao(obs)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("TAC2")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("tac2_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("tac2_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("tac2_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def clip(o, name, path, poses):
    """From rest to a pose, held, and back."""
    for f, k in ((0, 0), (3, 1), (9, 1), (12, 0)):
        setattr(o, path, poses[k])
        o.keyframe_insert(path, frame=f)
    act = o.animation_data.action
    act.name = name
    tr = o.animation_data.nla_tracks.new()
    tr.name = name
    tr.strips.new(name, 0, act).name = name
    o.animation_data.action = None
    setattr(o, path, poses[0])


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mat = material()
    sc = bpy.context.scene
    sc.render.fps = 60
    sc.frame_start, sc.frame_end = 0, 12
    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        o.data.materials.clear()
        o.data.materials.append(mat)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
        if o.name == "Stick":
            o.rotation_mode = "QUATERNION"
            for way, to in L.WAYS.items():
                clip(o, "Stick_" + way, "rotation_quaternion", (Quaternion(), Quaternion(L.tilt_axis(*to), L.TILT)))
        elif o.name.startswith("Button"):
            rest = o.location.copy()
            clip(o, "Fire_" + o.name.split("_")[1], "location", (rest, rest - Vector((0, 0, L.PRESS / 1000))))
    sc.frame_set(0)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "tac2.glb"), export_format="GLB", export_tangents=True, export_animations=True,
                              export_animation_mode="NLA_TRACKS", export_force_sampling=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "tac2.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
