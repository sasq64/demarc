"""Check the exported dice.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bmesh
import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

TOL = 0.2  # mm

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "dice.glb"))
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects}
assert sorted(obs) == sorted(L.DICE), sorted(obs)
assert all(o.type == "MESH" and o.parent is None for o in obs.values())
images = [i for i in bpy.data.images if i.size[0]]
print("images", [(i.name, tuple(i.size)) for i in images])
assert len(bpy.data.materials) == 1 and bpy.data.materials[0].name == "dice"
assert len(images) == 3 and all(tuple(i.size) == (L.SIZE, L.SIZE) for i in images)
assert sorted(i.name.split(".")[0] for i in images) == ["dice_basecolor", "dice_normal", "dice_orm"]
rects, scale = L.pack()
assert L.DENSITY["face"] * scale <= 0.1, "under 10 texels a mm"


def span(pts, way):
    way = Vector(way).normalized()
    return max(p.dot(way) for p in pts) - min(p.dot(way) for p in pts)


total = 0
for name in L.DICE:
    o, d = obs[name], L.die(name)
    me = o.data
    assert (o.location * 1000 - Vector(L.place(name))).length < 1e-3, (name, tuple(o.location))
    assert max(abs(s - 1) for s in o.scale) < 1e-6, name + " is scaled"
    assert o.matrix_world.to_quaternion().angle < 1e-6, name + " is turned"
    tris = sum(len(p.vertices) - 2 for p in me.polygons)
    total += tris
    assert all(len(p.vertices) == 3 for p in me.polygons) and tris <= L.BUDGET, (name, tris)
    assert len(me.materials) == 1
    pts = [v.co * 1000 for v in me.vertices]
    low = min(p.z for p in pts)
    assert abs(low) < 1e-3 and sum(p.z < 1e-3 for p in pts) >= 3, (name, "not resting on a face at z = 0", low)
    assert max(Vector((p.x, p.y)).length for p in pts) < 15, name + " is not over its origin"
    for i, f in enumerate(d.faces):
        out = max(p.dot(Vector(f["n"])) for p in pts) - Vector(f["c"]).dot(Vector(f["n"]))
        assert abs(out) < 1e-3, (name, i, "face off its plane by", out)
    V = [Vector(p) for p in d.V]
    if name == "D4":
        a, b = d.faces[next(i for i, f in enumerate(d.faces) if f["n"][2] < -0.99)]["on"][:2]
        size = {"edge": (span(pts, V[a] - V[b]), L.D4_EDGE)}
    elif name == "D10":
        axis = (V[0] - V[1]).normalized()
        across = V[2] - V[7]
        size = {"length": (span(pts, axis), L.D10_LENGTH), "width": (span(pts, across - axis * across.dot(axis)), L.D10_WIDTH)}
    else:
        size = {"flats": (span(pts, (0, 0, 1)), {"D6": L.D6_FLATS, "D8": L.D8_FLATS, "D12": L.D12_FLATS, "D20": L.D20_FLATS}[name])}
    for what, (got, want) in size.items():
        assert abs(got - want) < TOL, (name, what, got, want)
    if name in L.SUM:
        for i, f in enumerate(d.faces):
            assert f["number"] + d.faces[L.opposite(d, i)]["number"] == L.SUM[name], (name, f["number"])
        assert sorted(f["number"] for f in d.faces) == list(range(0 if name == "D10" else 1, len(d.faces) + (0 if name == "D10" else 1)))
        assert abs(max(p.z for p in pts) - 2 * d.rho) < 1e-3
    else:
        assert all(sorted(f["number"]) != sorted(g["number"]) for f in d.faces for g in d.faces if f is not g)
    # Each flat face is there, and drawn from its own chart.
    uv = me.uv_layers[0].data
    assert all(0 <= c <= 1 for l in uv for c in l.uv), name + ": UVs outside 0..1"
    for i, f in enumerate(d.faces):
        r = rects[name, i]
        w, h = r.size()
        flat = [p for p in me.polygons if p.normal.dot(Vector(f["n"])) > 0.99999 and abs((p.center * 1000 - Vector(f["c"])).dot(Vector(f["n"]))) < 1e-3]
        assert len(flat) == len(f["on"]) - 2, (name, i, len(flat))
        for p in flat:
            for k in p.loop_indices:
                c, row = uv[k].uv.x * L.SIZE, (1 - uv[k].uv.y) * L.SIZE
                assert r.x + 3 <= c <= r.x + w - 3 and r.y + 3 <= row <= r.y + h - 3, (name, i, "UV off its chart")
    for nm in (n for f in d.faces for n in f["numerals"]):
        assert nm["text"] in "0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20".split()
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-7)
    assert all(len(e.link_faces) == 2 for e in bm.edges), name + " is not closed"
    assert abs(bm.calc_volume()) > 0
    bm.free()
    print(name, "tris", tris, "sizes", {k: round(v[0], 2) for k, v in size.items()}, "height %.2f" % max(p.z for p in pts))
assert L.LEAST_ALL <= total <= L.BUDGET_ALL, total
print("tris", total, "texels per mm %.1f" % (1 / (L.DENSITY["face"] * scale)))
print("ok")
