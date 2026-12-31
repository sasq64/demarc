"""Write a model for the VR room (src/player/vr/scene.rs), with its short shadows
in the vertex colours. Every mesh that renders is taken, the scene's origin is
the middle of the screen.

    blender -b monitor.blend --python export.py -- monitor.bin

Little endian: the vertex count and the index count as u32; a position, a
normal and a linear colour of 3 f32 for each vertex; the indices as u16.
"""
import math
import struct
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

RAYS = 128
REACH = 0.02

path = sys.argv[sys.argv.index("--") + 1]
depsgraph = bpy.context.evaluated_depsgraph_get()
corners = []
points, polygons = [], []
for o in bpy.context.scene.objects:
    if o.type != "MESH" or o.hide_render:
        continue
    e = o.evaluated_get(depsgraph)
    mesh = e.to_mesh()
    mesh.calc_loop_triangles()
    turn = o.matrix_world.to_3x3().inverted().transposed()
    first = len(points)
    points += [o.matrix_world @ v.co for v in mesh.vertices]
    for t in mesh.loop_triangles:
        if t.area < 1e-10:
            continue
        polygons.append([first + v for v in t.vertices])
        color = mesh.materials[t.material_index].diffuse_color[:3]
        for v, n in zip(t.vertices, t.split_normals):
            corners.append((points[first + v], (turn @ Vector(n)).normalized(), color))
    e.to_mesh_clear()
tree = BVHTree.FromPolygons(points, polygons)


def open_sky(at, normal):
    x = normal.orthogonal().normalized()
    y = normal.cross(x)
    total = 0.0
    for i in range(RAYS):
        square = (i + 0.5) / RAYS
        angle = i * math.pi * (3 - math.sqrt(5))
        r = math.sqrt(square)
        ray = x * r * math.cos(angle) + y * r * math.sin(angle) + normal * math.sqrt(1 - square)
        distance = tree.ray_cast(at + normal * 1e-4, ray, REACH)[3]
        total += 1.0 if distance is None else distance / REACH
    return total / RAYS


vertices, indices = {}, []
for at, normal, color in corners:
    key = tuple(round(c, 5) for c in at) + tuple(round(c, 2) for c in normal) + tuple(color)
    if key not in vertices:
        shade = open_sky(at, normal)
        # Blender's z is up and -y the front, the room's y is up and +z the front.
        vertices[key] = (
            len(vertices),
            [at.x, at.z, -at.y, normal.x, normal.z, -normal.y] + [c * shade for c in color],
        )
    indices.append(vertices[key][0])
assert len(vertices) < 65536

with open(path, "wb") as f:
    f.write(struct.pack("<2I", len(vertices), len(indices)))
    for _, values in vertices.values():
        f.write(struct.pack("<9f", *values))
    f.write(struct.pack(f"<{len(indices)}H", *indices))
print(f"{path}: {len(vertices)} vertices, {len(indices) // 3} triangles")
