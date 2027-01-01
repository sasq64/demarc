"""Build the painting, its frame and the picture light. Run through build.sh: blender -b -t 5 --python-exit-code 1 -P build_painting.py"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L


class Part:
    def __init__(self):
        self.points, self.faces, self.uvs, self.smooth = [], [], [], []

    def face(self, own, places, inside, smooth):
        """A triangle, turned to face away from `inside`."""
        a, b, c = (self.points[i] for i in own)
        mid = (a + b + c) / 3
        if (b - a).cross(c - a).dot(mid - inside(mid)) < 0:
            own, places = own[::-1], places[::-1]
        self.faces.append(list(own))
        self.uvs.append([L.uv(*p) for p in places])
        self.smooth.append(smooth)

    def grid(self, rows, places, inside, smooth=False):
        """Rows of points with their texels, joined as quads."""
        first, n = len(self.points), len(rows[0])
        self.points.extend(Vector(p) for row in rows for p in row)
        for i in range(len(rows) - 1):
            for j in range(n - 1):
                own = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
                for three in ((0, 1, 2), (0, 2, 3)):
                    self.face([first + own[k][0] * n + own[k][1] for k in three], [places[own[k][0]][own[k][1]] for k in three], inside, smooth)

    def fan(self, ring, places, inside):
        first = len(self.points)
        self.points.extend(Vector(p) for p in ring)
        for i in range(1, len(ring) - 1):
            self.face([first, first + i, first + i + 1], [places[0], places[i], places[i + 1]], inside, False)

    def mesh(self, name, origin=Vector()):
        me = bpy.data.meshes.new(name)
        me.from_pydata([p - origin for p in self.points], [], self.faces)
        layer = me.uv_layers.new(name="UVMap")
        for p, own, smooth in zip(me.polygons, self.uvs, self.smooth):
            p.use_smooth = smooth
            for i, c in zip(p.loop_indices, own):
                layer.data[i].uv = c
        me.transform(Matrix.Scale(0.001, 4))
        me.update()
        ob = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(ob)
        ob.location = origin / 1000
        return ob


def within(at, us, vs):
    """Texels of a chart for shares of its width and height."""
    x, y, w, h = at
    return [[(x + u * w, y + v * h) for u in us] for v in vs]


def steps(length):
    n = max(1, round(length / L.CELL))
    return [length * i / n for i in range(n + 1)]


def canvas(part):
    xs, zs = steps(L.CANVAS_W), steps(L.CANVAS_H)
    rows = [[(x - L.CANVAS_W / 2, -L.CANVAS, L.CANVAS_H / 2 - z) for x in xs] for z in zs]
    part.grid(rows, within(L.CANVAS_AT, [x / L.CANVAS_W for x in xs], [z / L.CANVAS_H for z in zs]), lambda c: c + Vector((0, 1, 0)))


def side(part, along, inward, length, edge, at):
    """One side of the frame, mitred: from its left end, seen from the front with the canvas over it."""
    start = -along * length / 2 - inward * edge / 2
    ts = L.across()
    n = round(length / L.CELL)
    core = lambda c: start + along * (c - start).dot(along) + inward * L.FRAME / 2 + Vector((0, -10, 0))
    x0, y0, w, h = at
    runs = [(k, k + 1) for k in range(len(L.PROFILE) - 1) if not L.COVE[0] <= k < L.COVE[1]] + [L.COVE]
    for a, b in runs:
        rows, places = [], []
        for (d, high), t in zip(L.PROFILE[a:b + 1], ts[a:b + 1]):
            run = [d + (length - 2 * d) * i / n for i in range(n + 1)]
            rows.append([start + along * s + inward * d + Vector((0, -high, 0)) for s in run])
            places.append([(x0 + s / length * w * (length / (L.W if w == L.LONG_AT[2] else L.H)), y0 + t / ts[-1] * h) for s in run])
        part.grid(rows, places, core, b - a > 1)


def hood_axes():
    """Across the hood: toward its opening, and the other way across."""
    o = Vector(L.HOOD_OPEN)
    return o, Vector((1, 0, 0)).cross(o)


def arc(radius, x):
    o, s = hood_axes()
    c = Vector(L.BULB)
    out = []
    for i in range(L.ARC + 1):
        a = math.pi * i / L.ARC
        out.append(c + Vector((x, 0, 0)) + s * (radius * math.cos(a)) - o * (radius * math.sin(a)))
    return out


def lamp(part):
    c = Vector(L.BULB)
    axis = lambda p: Vector((p.x, c.y, c.z))
    half, wall = L.HOOD_LEN / 2, L.HOOD_WALL
    shares = [i / L.ARC for i in range(L.ARC + 1)]
    xs = (-half, 0, half)
    part.grid([[arc(L.HOOD_R, x)[i] for x in xs] for i in range(L.ARC + 1)], within(L.HOOD_AT, (0, 0.5, 1), shares), axis, True)
    inner = (-half + wall, 0, half - wall)
    shell = lambda p: axis(p) + (p - axis(p)).normalized() * L.HOOD_R
    part.grid([[arc(L.HOOD_R - wall, x)[i] for x in inner] for i in range(L.ARC + 1)], within(L.WHITE_AT, (0.1, 0.5, 0.9), [0.1 + 0.8 * t for t in shares]), shell)
    part.smooth[-4 * L.ARC:] = [True] * (4 * L.ARC)
    cap = within(L.BRASS_AT, [0.02 + 0.06 * t for t in shares], [0.1])[0]
    for end in (-1, 1):
        part.fan(arc(L.HOOD_R, end * half), cap, lambda p: c)
        part.fan(arc(L.HOOD_R - wall, end * (half - wall)), within(L.WHITE_AT, [0.2 + 0.6 * t for t in shares], [0.5])[0], lambda p, end=end: c + Vector((end * half, 0, 0)))
    # The rim, flat across the opening.
    o, s = hood_axes()
    ring = lambda r, hx: [c + Vector((x, 0, 0)) + s * y for x, y in ((-hx, -r), (hx, -r), (hx, r), (-hx, r), (-hx, -r))]
    part.grid([ring(L.HOOD_R, half), ring(L.HOOD_R - wall, half - wall)], within(L.BRASS_AT, (0.1, 0.4, 0.45, 0.75, 0.8), (0.75, 0.8)), lambda p: p - o)

    # The plate on the frame's top.
    w, d, h = L.PLATE
    top = L.H / 2
    ring = [(-w / 2, L.PLATE_Y - d / 2), (w / 2, L.PLATE_Y - d / 2), (w / 2, L.PLATE_Y + d / 2), (-w / 2, L.PLATE_Y + d / 2)]
    middle = Vector((0, L.PLATE_Y, top))
    rows = [[(x, y, z) for x, y in ring + ring[:1]] for z in (top, top + h)]
    part.grid(rows, within(L.BRASS_AT, (0.82, 0.86, 0.88, 0.92, 0.94), (0.1, 0.2)), lambda p: middle)
    part.fan([(x, y, top + h) for x, y in ring], within(L.BRASS_AT, (0.82, 0.96, 0.96, 0.82), (0.3,))[0][:2] + within(L.BRASS_AT, (0.96, 0.82), (0.9,))[0], lambda p: middle)

    # The arm, a bent rod from the plate to the hood's back.
    rows, line = [], []
    for i in range(L.ARM_STEPS + 1):
        t = i / L.ARM_STEPS
        y, z = L.arm(t)
        ya, za = L.arm(min(1, t + 0.01))
        yb, zb = L.arm(max(0, t - 0.01))
        way = Vector((0, ya - yb, za - zb)).normalized()
        out = Vector((1, 0, 0)).cross(way)
        line.append(Vector((0, y, z)))
        rows.append([Vector((0, y, z)) + (Vector((1, 0, 0)) * math.cos(a) + out * math.sin(a)) * L.ARM_R for a in (math.tau * k / 6 for k in range(7))])
    nearest = lambda p: min(line, key=lambda q: (q - p).length)
    part.grid(rows, within(L.BRASS_AT, [0.1 + 0.1 * k / 6 for k in range(7)], [0.3 + 0.35 * i / L.ARM_STEPS for i in range(L.ARM_STEPS + 1)]), nearest, True)


def tube(part):
    c = Vector(L.BULB)
    half = L.TUBE_LEN / 2
    ring = lambda x: [c + Vector((x, L.TUBE_R * math.cos(a), L.TUBE_R * math.sin(a))) for a in (math.tau * k / 6 for k in range(7))]
    axis = lambda p: Vector((p.x, c.y, c.z))
    part.grid([ring(-half), ring(half)], within(L.GLOW_AT, [0.1 + 0.8 * k / 6 for k in range(7)], (0.1, 0.9)), axis, True)
    for end in (-1, 1):
        part.fan(ring(end * half)[:6], within(L.GLOW_AT, [0.3 + 0.05 * k for k in range(6)], (0.5,))[0], lambda p: c)


def material():
    mat = bpy.data.materials.new("Painting")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", f"painting_{name}.png"))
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
body, glow = Part(), Part()
canvas(body)
X, Z = Vector((1, 0, 0)), Vector((0, 0, 1))
for along, inward, length, edge, at in ((X, Z, L.W, L.H, L.LONG_AT), (Z, -X, L.H, L.W, L.SHORT_AT), (-X, -Z, L.W, L.H, L.LONG_AT), (-Z, X, L.H, L.W, L.SHORT_AT)):
    side(body, along, inward, length, edge, at)
lamp(body)
tube(glow)
root = body.mesh("Painting")
bulb = glow.mesh("Painting_Glow", Vector(L.BULB))
bulb.parent = root
mat = material()
for ob in (root, bulb):
    ob.data.materials.append(mat)
bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "painting.glb"), export_format="GLB", export_tangents=True,
                          export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
path = os.path.join(HERE, "painting.blend")
bpy.context.preferences.filepaths.save_version = 0
bpy.ops.wm.save_as_mainfile(filepath=path)
bpy.ops.file.make_paths_relative()
bpy.ops.wm.save_as_mainfile(filepath=path)
