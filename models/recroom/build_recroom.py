"""Put the rec room together, bake its light and write recroom.blend and recroom.glb.
  blender -b -t 24 --python-exit-code 1 -P build_recroom.py -- [nobake] [only=room,floor] [size=2048] [samples=256]
The bake is that of ../room/build_room.py."""

import math
import os
import sys

import bpy
import numpy as np
from bpy_extras import mesh_utils
from importlib.machinery import SourceFileLoader
from mathutils import Matrix, Vector
from mathutils.geometry import box_fit_2d

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import plan as P

R = SourceFileLoader("room_plan", os.path.join(ROOT, "room", "plan.py")).load_module()  # the desk lamp's bulb
seams = SourceFileLoader("seams", os.path.join(ROOT, "room", "seams.py")).load_module()

OPTS = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
opt = lambda k, d: next((type(d)(o[len(k) + 1:]) for o in OPTS if o.startswith(k + "=")), d)
SIZE, SAMPLES = opt("size", 2048), opt("samples", 256)
ONLY = opt("only", "").split(",") if opt("only", "") else None

# Path, and where each of its root nodes goes: origin and turn about Z in degrees. None is every root; a node
# with None for its place is left out.
PARTS = (
    ("recroom/shell.glb", {None: ((0, 0, 0), 0)}),
    ("desk/desk.glb", {None: P.DESK}),
    ("lamp/lamp.glb", {None: P.DESK_LAMP}),
    ("recchair/recchair.glb", {None: P.DESK_CHAIR}),
    *(("recchair/recchair.glb", {None: c}) for c in P.GAME_CHAIRS),
    *(("bookcase/bookcase.glb", {None: b}) for b in P.BOOKCASES),
    ("rectables/rectables.glb", {"Game_Table": P.GAME_TABLE, "Coffee_Table": P.COFFEE_TABLE,
                                 "End_Table": P.END_TABLE, "TV_Stand": P.TV_STAND}),
    ("sofa/sofa.glb", {None: P.SOFA}),
    ("tv27/tv27.glb", {None: P.TV}),
    ("gameshelf/gameshelf.glb", {None: P.GAME_SHELF}),
    ("painting/painting.glb", {None: P.PAINTING}),
    ("reclamps/reclamps.glb", {"Pendant": (P.PENDANT[0], 0), "Table_Lamp": None,
                               "Floor_Lamp": (P.FLOOR_LAMP[0], 0), "Stair_Light": (P.STAIR_LIGHT[0], 0)}),
)
UNLIT = {"Screen", "bulb"}
# A lightmap holds light / LIGHT_MAX, sRGB encoded.
LIGHT_MAX = 4.0
MIN_TEXELS = 4
THIN, SMOOTH = 24, 40
# What glows when its light is on: the node, and the light its faces then have in the lightmap.
GLOWS = {"room": {"Pendant_Glow": 2.5, "Stair_Light_Glow": 3.5, "Painting_Glow": 4.0},
         "floor": {"Floor_Lamp_Glow": 3.0}}
# The television's picture in its own axes: middle, width, height. Its light is baked white, at this many watts.
PICTURE, TV_WATTS = ((-0.066, -0.2165, 0.268), 0.518, 0.390), 48
LUMA = np.array((0.2126, 0.7152, 0.0722), np.float32)

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene


def collection(name):
    c = bpy.data.collections.new(name)
    sc.collection.children.link(c)
    return c


room, lights = collection("Room"), collection("Lights")


def load(path, places):
    full = os.path.join(ROOT, path)
    if not os.path.exists(full):
        print("MISSING", path)
        return
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=full, merge_vertices=True)
    new = [o for o in bpy.data.objects if o not in before]
    for o in new:
        for c in o.users_collection:
            c.objects.unlink(o)
        room.objects.link(o)
    bpy.context.view_layer.update()
    out = {c for o in new if places.get(o.name.split(".")[0], 0) is None for c in (o, *o.children_recursive)}
    new = [o for o in new if o not in out]
    for o in out:
        bpy.data.objects.remove(o)
    for o in new:
        name = o.name.split(".")[0]
        if None in places:
            if o.parent is None:
                at, turn = places[None][:2]
                o.matrix_world = Matrix.Translation(at) @ Matrix.Rotation(math.radians(turn), 4, "Z") @ o.matrix_world
        elif name in places:
            at, turn = places[name][:2]
            o.matrix_world = Matrix.Translation(at) @ Matrix.Rotation(math.radians(turn), 4, "Z")
        elif o.parent is None and o.type != "EMPTY":
            print("UNPLACED", path, o.name)


for path, places in PARTS:
    load(path, places)


def light(name, kind, at, watts, color, aim=None, **kw):
    d = bpy.data.lights.new(name, kind)
    d.energy, d.color = watts, color
    for k, v in kw.items():
        setattr(d, k, v)
    o = bpy.data.objects.new(name, d)
    lights.objects.link(o)
    o.location = at
    if aim is not None:
        o.rotation_euler = Vector(aim).to_track_quat("-Z", "Y").to_euler()
    return o


C = P.LIGHT_COLORS
room_lights = [
    light("Light_Table", "POINT", P.PENDANT[1], 12, C["room"], shadow_soft_size=0.06),
    light("Light_Table_Down", "SPOT", P.PENDANT[1], 260, C["room"], (0, 0, -1), spot_size=math.radians(129), spot_blend=0.3,
          shadow_soft_size=0.05),
    light("Light_Stair", "POINT", P.STAIR_LIGHT[1], 60, C["room"], shadow_soft_size=0.05),
    light("Light_Picture", "AREA", P.PICTURE_LIGHT, 25, (1.0, 0.85, 0.68), (0, 0.4226, -0.9063), shape="RECTANGLE", size=0.30,
          size_y=0.016),
]
floor = [light("Light_Floor", "POINT", P.FLOOR_LAMP[1], 90, C["floor"], shadow_soft_size=0.05)]
lamp = [light("Light_Lamp", "SPOT", Vector(P.DESK_LAMP[0]) + Vector(R.BULB), R.BULB_WATTS, C["lamp"], R.BULB_AIM,
              spot_size=math.radians(R.BULB_ANGLE), spot_blend=R.BULB_BLEND, shadow_soft_size=R.BULB_SIZE)]
turn = Matrix.Translation(P.TV[0]) @ Matrix.Rotation(math.radians(P.TV[1]), 4, "Z")
tv = [light("Light_TV", "AREA", turn @ (Vector(PICTURE[0]) + Vector((0, -0.012, 0))), TV_WATTS, C["tv"],
            turn.to_3x3() @ Vector((0, -1, 0)), shape="RECTANGLE", size=PICTURE[1], size_y=PICTURE[2])]
tube = []

w = bpy.data.worlds.new("dark")
sc.world = w
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (0, 0, 0, 1)
sc.unit_settings.system = "METRIC"
sc.render.engine = "CYCLES"
sc.cycles.samples = SAMPLES
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "AgX"

# One material for all copies of a part.
for o in room.all_objects:
    for slot in o.material_slots:
        first = bpy.data.materials.get(slot.material.name.split(".")[0])
        if first and first is not slot.material:
            slot.material = first
tris = sum(len(p.vertices) - 2 for o in room.all_objects if o.type == "MESH" for p in o.data.polygons)
print("triangles", tris, "meshes", sum(o.type == "MESH" for o in room.all_objects))

def root(o):
    return root(o.parent) if o.parent else o


# Each drawer, where it is when shut, and where when out.
DRAWERS = []
for o in room.all_objects:
    far = P.DRAWERS.get(root(o).name.split(".")[0])
    if far and o.type == "MESH" and o.name.startswith("Drawer_"):
        shut = o.matrix_world.copy()
        way = (shut.to_3x3() @ Vector(P.DRAWER_WAY)).normalized()
        DRAWERS.append((o, shut, Matrix.Translation(way * far) @ shut))
print("drawers", [(o.name, root(o).name) for o, _, _ in DRAWERS])


def inside_faces(o):
    """The faces of a drawer that are seen only when it is out: all but what faces the front, or is before it."""
    way = Vector(P.DRAWER_WAY)
    return {p.index for p in o.data.polygons if p.center.dot(way) < -0.003 and p.normal.dot(way) < 0.5}


mats = lambda o: {s.material.name.split(".")[0] for s in o.material_slots if s.material}
lit = [o for o in room.all_objects if o.type == "MESH" and not mats(o) <= UNLIT]
unlit = [o for o in room.all_objects if o.type == "MESH" and mats(o) <= UNLIT]
for o in unlit:
    if mats(o) & {"glass", "bulb"}:
        o.visible_shadow = False
for name in [n for g in GLOWS.values() for n in g] + ["Screen"]:
    if name in bpy.data.objects:
        bpy.data.objects[name].visible_shadow = False

# The lightmap's UVs, one layout for all.
bpy.ops.object.select_all(action="DESELECT")
for o in lit:
    if o.data.users > 1:
        o.data = o.data.copy()
    first = o.data.uv_layers[0]
    uv = o.data.uv_layers.new(name="Lightmap")
    o.data.uv_layers.active = uv
    first.active_render = True
    o.select_set(True)
bpy.context.view_layer.objects.active = lit[0]
bpy.ops.object.mode_set(mode="EDIT")
bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.0, scale_to_bounds=False)
bpy.ops.uv.select_all(action="SELECT")
bpy.ops.uv.average_islands_scale()
pack = lambda: bpy.ops.uv.pack_islands(margin=5 / SIZE, margin_method="FRACTION", rotate=True, rotate_method="CARDINAL")
pack()
bpy.ops.object.mode_set(mode="OBJECT")


def widen(texels):
    """Stretch each island that is thinner than that across, and say how many were. A sliver
    between the texels' middles is baked from its margin alone, which shows as spots."""
    thin = 0
    for o in lit:
        me = o.data
        uv = np.empty(len(me.loops) * 2, np.float64)
        me.uv_layers.active.data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for island in mesh_utils.mesh_linked_uv_islands(me):
            loops = [i for p in island for i in me.polygons[p].loop_indices]
            a = box_fit_2d([tuple(p) for p in uv[loops]])
            turn = np.array([[math.cos(a), math.sin(a)], [-math.sin(a), math.cos(a)]])
            at = uv[loops] @ turn
            low, size = at.min(0), np.ptp(at, 0) * SIZE
            grow = np.where((size < texels) & (size > 1e-6), texels / np.maximum(size, 1e-6), 1)
            thin += size.min() < MIN_TEXELS
            uv[loops] = ((at - low) * grow + low) @ turn.T
        me.uv_layers.active.data.foreach_set("uv", uv.ravel())
    return thin


# Packing shrinks them again, a little less each time.
for _ in range(4):
    print("islands thinner than", MIN_TEXELS, "texels:", widen(MIN_TEXELS * 1.1))
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.uv.select_all(action="SELECT")
    pack()
    bpy.ops.object.mode_set(mode="OBJECT")
print("islands thinner than", MIN_TEXELS, "texels:", widen(0))


def denoise(img):
    raw = os.path.join(bpy.app.tempdir, img.name + ".exr")
    img.filepath_raw, img.file_format = raw, "OPEN_EXR"
    img.save()
    g = bpy.data.node_groups.new("denoise", "CompositorNodeTree")
    g.interface.new_socket("Image", in_out="OUTPUT", socket_type="NodeSocketColor")
    i, d, o = (g.nodes.new(t) for t in ("CompositorNodeImage", "CompositorNodeDenoise", "NodeGroupOutput"))
    i.image = img
    g.links.new(i.outputs[0], d.inputs[0])
    g.links.new(d.outputs[0], o.inputs[0])
    sc.compositing_node_group = g
    r = sc.render
    r.resolution_x = r.resolution_y = SIZE
    r.resolution_percentage = 100
    r.image_settings.file_format = "OPEN_EXR"
    r.filepath = raw[:-4] + "_dn.exr"
    bpy.ops.render.render(write_still=True)
    sc.compositing_node_group = None
    r.image_settings.file_format = "PNG"
    r.image_settings.color_depth = "8"
    out = bpy.data.images.load(r.filepath)
    out.colorspace_settings.name = "Linear Rec.709"
    return out


def island_map():
    """Each texel's island, counted from 1, and whether that one is thin."""
    ids, n = np.zeros((SIZE, SIZE), np.int32), 0
    glows = {k: np.zeros((SIZE, SIZE), np.float32) for k in GLOWS}
    inside = {o.name: (inside_faces(o), np.zeros((SIZE, SIZE), bool)) for o, _, _ in DRAWERS}
    for o in lit:
        faces, within = inside.get(o.name, ((), None))
        glow = next((k for k, g in GLOWS.items() if o.name in g), None)
        me = o.data
        uv = np.empty(len(me.loops) * 2, np.float64)
        me.uv_layers.active.data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2) * SIZE
        of = {}
        for island in mesh_utils.mesh_linked_uv_islands(me):
            n += 1
            of.update((p, n) for p in island)
        me.calc_loop_triangles()
        for t in me.loop_triangles:
            a, b, c = (uv[i] for i in t.loops)
            lo = np.floor(np.minimum(np.minimum(a, b), c)).astype(int).clip(0, SIZE - 1)
            hi = np.ceil(np.maximum(np.maximum(a, b), c)).astype(int).clip(1, SIZE)
            d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
            if (hi - lo).min() <= 0 or abs(d) < 1e-12:
                continue
            xs, ys = np.meshgrid(np.arange(lo[0], hi[0]) + 0.5, np.arange(lo[1], hi[1]) + 0.5)
            u = ((b[1] - c[1]) * (xs - c[0]) + (c[0] - b[0]) * (ys - c[1])) / d
            v = ((c[1] - a[1]) * (xs - c[0]) + (a[0] - c[0]) * (ys - c[1])) / d
            covered = (u >= 0) & (v >= 0) & (u + v <= 1)
            ids[lo[1]:hi[1], lo[0]:hi[0]][covered] = of[t.polygon_index]
            if glow:
                glows[glow][lo[1]:hi[1], lo[0]:hi[0]][covered] = GLOWS[glow][o.name]
            if t.polygon_index in faces:
                within[lo[1]:hi[1], lo[0]:hi[0]][covered] = True
    core = ids > 0
    for _ in range(THIN):
        core = core & np.all([np.roll(core, s, a) & (np.roll(ids, s, a) == ids) for s, a in AROUND], 0)
    thick = np.zeros(n + 1, bool)
    thick[ids[core]] = True
    print("islands", n, "thick", thick.sum(), "texels in thin ones", ((ids > 0) & ~thick[ids]).mean())
    return ids, (ids > 0) & ~thick[ids], glows, {k: v for k, (_, v) in inside.items()}


AROUND = ((1, 0), (-1, 0), (1, 1), (-1, 1))
if "nobake" not in OPTS:
    ISLAND, IS_THIN, GLOW, INSIDE = island_map()


def smooth(light):
    """Even out the thin islands, each by itself: they are too small for the denoiser, which
    leaves them blotched, and the light on a skirting board or a curtain rod changes slowly."""
    same = [(np.roll(ISLAND, s, a) == ISLAND)[..., None] for s, a in AROUND]
    for _ in range(SMOOTH):
        near = sum(np.roll(light, s, a) * k for (s, a), k in zip(AROUND, same))
        light = np.where(IS_THIN[..., None], (light + near) / (1 + sum(same)), light)
    return light


def fill(light, grow=0):
    """Give the texels between the islands the light of those nearest, or the smaller levels of
    the lightmap darken every island's edge. `grow` is how many texels get an island's own light
    first, as the cells of the levels can end right at its edge. Not before the denoiser: it
    takes the streaks for detail."""
    weight = (ISLAND > 0).astype(np.float32)[..., None]
    light, levels = light * weight, []
    for _ in range(grow):
        near, count = (sum(np.roll(a, s, axis) for s, axis in AROUND) for a in (light, weight))
        light = np.where(weight > 0, light, near / np.maximum(count, 1))
        weight = np.maximum(weight, np.minimum(count, 1))
    while len(light) > 1:
        levels.append((light, weight))
        n = len(light) // 2
        light, weight = (a.reshape(n, 2, n, 2, -1).sum((1, 3)) for a in (light, weight))
        light, weight = light / np.maximum(weight, 1), np.minimum(weight, 1)
    for own, weight in reversed(levels):
        light = np.where(weight > 0, own, light.repeat(2, 0).repeat(2, 1))
    return light


def bake(name, on):
    """One light's lightmap, without its colour: what it is times `plan.LIGHT_COLORS` is the light."""
    off = [o for o in sum(LIGHTS.values(), []) + tube if o not in on]
    img = bpy.data.images.new("recroom_light_" + name, SIZE, SIZE, float_buffer=True, alpha=False)
    nodes = []
    for mat in {s.material for o in lit for s in o.material_slots if s.material}:
        n = mat.node_tree.nodes.new("ShaderNodeTexImage")
        n.image = img
        mat.node_tree.nodes.active = n
        nodes.append((mat, n))
    for o in on:
        o.hide_render = False
    for o in off:
        o.hide_render = True
    b = sc.render.bake
    b.use_pass_direct = b.use_pass_indirect = True
    b.use_pass_color = False
    b.margin, b.use_clear = 4, True
    bpy.ops.object.bake(type="DIFFUSE")
    px = np.empty(SIZE * SIZE * 4, np.float32)
    img.pixels.foreach_get(px)
    px = px.reshape(SIZE, SIZE, 4)
    # The inside of each drawer has the light of when it alone is out.
    out = np.empty_like(px)
    b.use_clear = False
    for o, shut, far in DRAWERS:
        o.matrix_world = far
        bpy.ops.object.select_all(action="DESELECT")
        o.select_set(True)
        bpy.context.view_layer.objects.active = o
        bpy.ops.object.bake(type="DIFFUSE")
        img.pixels.foreach_get(out.ravel())
        px[INSIDE[o.name]] = out[INSIDE[o.name]]
        o.matrix_world = shut
    for o in lit:
        o.select_set(True)
    for mat, n in nodes:
        mat.node_tree.nodes.remove(n)
    px[..., :3] = fill(px[..., :3])
    img.pixels.foreach_set(px.ravel())
    img = denoise(img)
    img.pixels.foreach_get(px.ravel())
    grey = smooth(px[..., :3]) @ LUMA / (np.array(P.LIGHT_COLORS[name], np.float32) @ LUMA)
    grey = seams.join(lit, grey, SIZE)
    if name in GLOWS:
        grey = np.where(GLOW[name] > 0, GLOW[name], grey)
    px[..., :3] = fill(grey[..., None], 2)
    px = px.reshape(-1, 4)
    print(name, "light: max", px[:, :3].max(), "99.9%", np.percentile(px[:, :3], 99.9))
    v = np.clip(px[:, :3] / LIGHT_MAX, 0, 1)
    px[:, :3] = np.where(v < 0.0031308, v * 12.92, 1.055 * v ** (1 / 2.4) - 0.055)
    px[:, 3] = 1
    out = bpy.data.images.new(name + "_png", SIZE, SIZE, alpha=False)
    out.colorspace_settings.name = "sRGB"
    out.pixels.foreach_set(px.ravel())
    out.filepath_raw = os.path.join(HERE, "textures", f"recroom_light_{name}.png")
    out.file_format = "PNG"
    out.save()


if "nobake" not in OPTS:
    os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)
    bulbs = [o for o in unlit if "bulb" in mats(o)]
    LIGHTS = {"room": room_lights, "lamp": lamp + bulbs, "tv": tv, "floor": floor}
    assert list(LIGHTS) == list(P.LIGHT_COLORS)
    for name, on in LIGHTS.items():
        if ONLY is None or name in ONLY:
            bake(name, on)
    for o in sum(LIGHTS.values(), []) + tube:
        o.hide_render = False

bpy.ops.object.select_all(action="DESELECT")
for o in room.all_objects:
    o.select_set(True)
bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "recroom.glb"), use_selection=True, export_apply=True, export_tangents=True)
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "recroom.blend"))
