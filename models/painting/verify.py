"""Check the exported painting.glb: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy
import numpy as np
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path[:0] = [HERE, os.path.join(HERE, "../recroom")]
import layout as L
import plan

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "painting.glb"))
bpy.context.view_layer.update()
assert sorted(o.name for o in bpy.data.objects) == ["Painting", "Painting_Glow"]
root, glow = bpy.data.objects["Painting"], bpy.data.objects["Painting_Glow"]
assert glow.parent == root and root.parent is None
for ob in (root, glow):
    assert all(abs(s - 1) < 1e-6 for s in ob.matrix_world.to_scale()), "a node is scaled"
assert root.matrix_world.translation.length < 1e-6
tris = {ob.name: len(ob.data.polygons) for ob in (root, glow)}
print("tris", tris, sum(tris.values()))
assert 300 <= sum(tris.values()) <= 900
assert all(len(p.vertices) == 3 for ob in (root, glow) for p in ob.data.polygons)
assert [m.name for m in bpy.data.materials] == ["Painting"]
assert sorted(tuple(i.size) for i in bpy.data.images if i.size[0]) == [(L.SIZE, L.SIZE)] * 3
assert all(-1e-6 <= c <= 1 + 1e-6 for ob in (root, glow) for l in ob.data.uv_layers[0].data for c in l.uv)

# The box: the frame is the plan's, the lamp reaches over and in front of it.
pts = [ob.matrix_world @ v.co for ob in (root, glow) for v in ob.data.vertices]
box = [f(p[i] for p in pts) for i in range(3) for f in (min, max)]
print("box", [round(v, 4) for v in box])
at, turn, (w, h, d) = plan.PAINTING
assert turn == 0 and abs(at[1] - plan.ROOM[3]) < 1e-6
assert abs(box[0] + w / 2) < 1e-5 and abs(box[1] - w / 2) < 1e-5 and abs(box[4] + h / 2) < 1e-5
assert abs(box[3]) < 1e-5 and -0.24 <= box[2] and h / 2 < box[5] <= 0.72
frame = [p for p in pts if p.z <= h / 2 + 1e-6]
assert min(p.y for p in frame) > -d - 1e-5 and any(abs(p.y + d) < 1e-5 for p in frame)

# The canvas faces the room, and the frame is proud of it.
cw, ch, cy = L.CANVAS_W / 1000, L.CANVAS_H / 1000, -L.CANVAS / 1000
for x in (-cw / 2 + 0.002, 0.0003, cw / 2 - 0.002):
    for z in (-ch / 2 + 0.002, 0.0004, ch / 2 - 0.002):
        hit, to, n, _ = root.ray_cast(Vector((x, -1, z)), Vector((0, 1, 0)))
        assert hit and abs(to.y - cy) < 1e-5 and n.y < -0.99, (x, z, hit, to, n)
for x, z in ((w / 2 - 0.015, 0.3), (-w / 2 + 0.015, 0.3), (0.3, h / 2 - 0.015), (0.3, -h / 2 + 0.015)):
    hit, to, n, _ = root.ray_cast(Vector((x, -1, z)), Vector((0, 1, 0)))
    assert hit and abs(to.y + d) < 1e-5 and n.y < -0.99, (x, z, hit, to, n)

# The bulb: where the plan has the light, inside the glow node, clear of the rest, and it sees the canvas.
bulb = glow.matrix_world.translation
want = Vector(plan.PICTURE_LIGHT) - Vector(at)
assert (bulb - want).length < 1e-5 and (bulb - Vector(L.BULB) / 1000).length < 1e-5, (bulb, want)
gp = [glow.matrix_world @ v.co - bulb for v in glow.data.vertices]
assert max(abs(p.x) for p in gp) < 0.16 and max(Vector((p.y, p.z)).length for p in gp) < 0.01, "the glow node holds more than the tube"
_, near, _, _ = root.closest_point_on_mesh(bulb)
assert (near - bulb).length > 0.015, "something is at the bulb's place"
open_to = Vector(L.HOOD_OPEN)
hood = [p for p in (root.matrix_world @ v.co for v in root.data.vertices) if abs((p - bulb).yz.length - L.HOOD_R / 1000) < 1e-4]
assert hood and all((p - bulb).dot(open_to) < 1e-5 for p in hood), "the hood is not behind its opening"
for x in (-0.8, 0, 0.8):
    for z in (0.40, 0, -0.47):
        to = Vector((x, cy, z))
        hit, got, n, _ = root.ray_cast(bulb, to - bulb)
        assert hit and (got - to).length < 1e-4, ("the bulb does not see the canvas at", x, z, got)
hit, got, _, _ = root.ray_cast(bulb, -open_to)
assert hit and (got - bulb).length < 0.021, "no hood over the bulb"

# The picture: cool and light, so that what it throws back cools the room.
img = next(i for i in bpy.data.images if i.size[0] and i.colorspace_settings.name == "sRGB")
px = np.array(img.pixels[:], np.float32).reshape(L.SIZE, L.SIZE, 4)[::-1, :, :3]
x, y, cw_, ch_ = L.CANVAS_AT
assert cw_ * ch_ >= 0.85 * L.SIZE ** 2
pic = px[y + 30:y + ch_ - 30, x + 30:x + cw_ - 30]
mean = pic.reshape(-1, 3).mean(0) * 255
dark = float(((pic @ np.array((0.3, 0.6, 0.1), np.float32)) < 80 / 255).mean())
warm = float((pic[..., 0] > pic[..., 2] + 0.06).mean())
print("picture mean sRGB", [round(float(c), 1) for c in mean], "dark", round(dark, 3), "warm", round(warm, 4))
assert all(abs(m - t) <= 20 for m, t in zip(mean, (0x7f, 0xa7, 0xc2))), mean
assert dark <= 0.2 and warm <= 0.02
# Metal has texels, and so faces, of its own.
orm = next(i for i in bpy.data.images if i.size[0] and i.name.endswith("_orm"))
metal = np.array(orm.pixels[:], np.float32).reshape(L.SIZE, L.SIZE, 4)[::-1, :, 2]
n = 0
for ob in (root, glow):
    uv = ob.data.uv_layers[0].data
    for p in ob.data.polygons:
        got = [metal[min(L.SIZE - 1, int((1 - uv[i].uv.y) * L.SIZE)), min(L.SIZE - 1, int(uv[i].uv.x * L.SIZE))] > 0.5 for i in p.loop_indices]
        assert all(got) or not any(got), "a face is half metal"
        n += all(got)
assert n > 50 and not any(metal[y:y + ch_, x:x + cw_].ravel() > 0.5)
print("metal faces", n)
print("ok")
