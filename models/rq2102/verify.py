"""Check the exported rq2102.glb: blender -b --python-exit-code 1 -P verify.py"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "rq2102.glb"))
for o in bpy.data.objects:
    o.animation_data_clear()
    o.rotation_mode = "QUATERNION"
bpy.data.objects["Lid"].rotation_quaternion = Quaternion()
bpy.context.view_layer.update()
obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
tris = sum(len(p.vertices) - 2 for o in obs.values() for p in o.data.polygons)
mm = lambda o: [o.matrix_world @ v.co * 1000 for v in o.data.vertices]
span = lambda pts: [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
box = span([p for o in obs.values() for p in mm(o)])
body = span(mm(obs["Body"]))
print("meshes", sorted(obs), "tris", tris, "box", [round(v, 2) for v in box], "body", [round(v, 2) for v in body],
      "images", [(i.name, tuple(i.size)) for i in bpy.data.images if i.size[0]])
keys = ["Key_" + k for k in L.KEYS]
assert sorted(obs) == sorted(["Body", "Lid", "Volume", "Handle"] + keys)
assert tris <= L.TRIANGLES
assert all(max(abs(s - 1) for s in o.scale) < 1e-6 for o in bpy.data.objects)
assert abs(box[4]) < 1e-2, "not on the table"
low = [p for p in mm(obs["Body"]) if p.z < L.FOOT - .01]
assert low and all(min((p.to_2d() - Vector(f)).length for f in L.FEET) < L.FOOT_R + .01 for p in low), "it does not stand on its feet alone"
assert all(any((p.to_2d() - Vector(f)).length < L.FOOT_R + .01 and p.z < .01 for p in low) for f in L.FEET), "a foot is off the table"
assert abs(body[1] - body[0] - L.W) < 1 and abs(body[3] - body[2] - L.D) < 1 and abs(box[5] - L.H) < 1, "not its size"
assert box[1] - box[0] < L.W + 1 and abs(box[2] - (L.YF - L.HANDLE[2])) < .1 and abs(box[3] - L.YR) < .1
assert sorted(m.name for m in bpy.data.materials) == ["rq2102", "window"]
assert all(tuple(i.size) == (L.SIZE, L.SIZE) for i in bpy.data.images if i.size[0])
assert bpy.data.materials["window"].surface_render_method == "BLENDED"
assert [m.name for m in obs["Lid"].data.materials if m] == ["rq2102", "window"] or len(obs["Lid"].data.materials) == 2
uv = [l.uv for o in obs.values() for l in o.data.uv_layers[0].data]
assert all(0 <= c <= 1 for u in uv for c in u)
EPS = .02


def in_body(p, eps=EPS):
    """Inside the body's plastic: under its top, and not in the well or the keys' bay."""
    if not (-L.HW < p.x < L.HW and L.YF < p.y < L.YR and p.z < L.top_at(p.x, p.y) - eps):
        return False
    for x0, x1, y0, y1, floor in (L.WELL, L.BAY):
        if x0 - eps <= p.x <= x1 + eps and y0 - eps <= p.y <= y1 + eps and p.z >= floor - eps:
            return False
    return True


def edges(o):
    """Points along every edge, in mm: corners alone miss a wall that an edge crosses."""
    m, v = o.matrix_world, o.data.vertices
    return [m @ v[e.vertices[0]].co.lerp(v[e.vertices[1]].co, t / 6) * 1000 for e in o.data.edges for t in range(7)]


# The keys: each turns about its own origin, the rear edge, and stays in the bay and clear of its neighbours
for i, n in enumerate(keys):
    k = obs[n]
    at = k.matrix_world.translation * 1000
    x0, x1 = L.key_x(i)
    assert (at - Vector(((x0 + x1) / 2, L.KEY_Y[1], L.KEY_PIVOT_Z))).length < 1e-3, n + " is not on its pivot"
    for step in range(5):
        k.rotation_quaternion = Quaternion((1, 0, 0), L.KEY_PRESS * step / 4)
        bpy.context.view_layer.update()
        pts = edges(k)
        assert not any(in_body(p) for p in pts), "%s goes into the body at %d/4" % (n, step)
        s = span(pts)
        front = max(p.z for p in pts if p.y < s[2] + .5)
        up = front if step == 0 else up
        assert s[0] >= x0 - 1e-3 and s[1] <= x1 + 1e-3 and x1 < L.key_x(i + 1)[0], n + " meets its neighbour"
    down = up - front
    assert s[5] - s[4] > 10, n + " is a slab"
    k.rotation_quaternion = Quaternion()
print("a pressed key's front edge goes down %.1f mm" % down)
assert 3 < down < 6

# The door turns about its origin, the hinge, and clears the body all the way
lid = obs["Lid"]
hinge = Vector((0, *L.HINGE))
assert (lid.matrix_world.translation * 1000 - hinge).length < 1e-3
STEPS = 14
for step in range(STEPS + 1):
    lid.rotation_quaternion = Quaternion((1, 0, 0), L.LID_OPEN * step / STEPS)
    bpy.context.view_layer.update()
    assert not any(in_body(p) for p in edges(lid)), "the door goes into the body at %d/%d" % (step, STEPS)
front = max(p.z for p in mm(lid))
brackets = [p for p in mm(lid) if p.z < L.DECK - 5]
assert len(brackets) >= 32 and min(p.z for p in brackets) > L.WELL[4], "the door's holder is missing"
print("the open door's front edge is %.1f mm over the table" % front)
lid.rotation_quaternion = Quaternion()
bpy.context.view_layer.update()

# The handle slides straight out, the wheel turns in place
h = obs["Handle"]
assert (h.matrix_world.translation * 1000 - Vector((0, L.YF, (L.HANDLE[3] + L.HANDLE[4]) / 2))).length < 1e-3
assert L.HANDLE_OUT < L.HANDLE[6], "the handle comes off"
v = obs["Volume"]
assert all(abs((p - v.matrix_world.translation * 1000).to_2d().length - L.VOLUME[2]) < .7 for p in mm(v) if abs(p.z - L.VOLUME[1]) < 1), "the wheel is not round about its origin"

# The cassette: where it lies, that it fits under the shut door, shows in the window, and gets in and out of the open door
slot = bpy.data.objects["Tape_Slot"]
assert (slot.matrix_world.translation * 1000 - Vector(L.TAPE_AT)).length < 1e-3
q = slot.matrix_world.to_quaternion()
assert (q @ Vector((0, 1, 0)) - Vector((0, 1, 0))).length < 1e-5 and (q @ Vector((0, 0, 1)) - Vector((0, 0, 1))).length < 1e-5, "the cassette is not label up, heads to the keys"
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "../media/cassette.glb"))
new = set(bpy.data.objects) - before
root = next(o for o in new if o.parent is None)
tape = [o for o in new if o.type == "MESH"]


def tape_points(m):
    root.matrix_world = m
    bpy.context.view_layer.update()
    return [p for o in tape for p in edges(o)]


rest = Matrix.Translation(Vector(L.TAPE_AT) / 1000)
pts = tape_points(rest)
s = span(pts)
print("cassette", [round(b - a, 2) for a, b in zip(s[::2], s[1::2])], "at", [round(v, 2) for v in s])
assert all(abs(b - a - t) < .3 for a, b, t in zip(s[::2], s[1::2], L.TAPE)), "the cassette is not the size the recorder is built for"
assert not any(in_body(p) for p in pts), "the cassette does not fit the well"
assert s[5] <= L.DECK + EPS, "the cassette is in the door"
ra, rb, ya, yb, la, lb, lip = L.RAIL
assert s[0] >= -ra and s[1] <= ra and s[4] >= lb - EPS and lip < s[1] and all(ya - EPS <= a and b <= yb + EPS for a, b in L.BRACKETS)
assert s[2] < L.BRACKETS[0][1] and s[3] > L.BRACKETS[1][0], "the cassette is not in the door's rails"
inside = lambda p, b, e=EPS: b[0] + e < p.x < b[1] - e and b[2] + e < p.y < b[3] - e and b[4] + e < p.z < b[5] - e
assert not any(inside(p, s) for p in edges(lid)), "the door is in the cassette"
win = span([p for o in tape if o.name.startswith("Window") for p in mm(o)])
pane = L.WINDOW
assert pane[0] < win[0] and win[1] < pane[1] and pane[2] < win[2] and win[3] < pane[3], "the cassette's window is not under the door's"
turn = lambda a: Matrix.Translation(hinge / 1000) @ Matrix.Rotation(a, 4, "X") @ Matrix.Translation(-hinge / 1000)
# with the door, from shut to open
for step in range(STEPS + 1):
    a = L.LID_OPEN * step / STEPS
    assert not any(in_body(p) for p in tape_points(turn(a) @ rest)), "the cassette meets the body as the door turns, at %d/%d" % (step, STEPS)
# and out of the open door, along it: in the door's own frame it only slides, so the shut door's rails are what could stop it
lid_pts = edges(lid)
for step in range(STEPS + 1):
    out = Matrix.Translation(Vector((0, -L.TAPE_OUT * step / STEPS / 1000, 0)))
    assert not any(in_body(p) for p in tape_points(turn(L.LID_OPEN) @ out @ rest)), "the cassette meets the body on its way out, at %d/%d" % (step, STEPS)
    b = span(tape_points(out @ rest))
    assert not any(inside(p, b) for p in lid_pts), "the door is in the cassette's way out, at %d/%d" % (step, STEPS)
assert b[3] < L.LID[2], "the cassette is not out of the door at the end of its way"
print("ok")
