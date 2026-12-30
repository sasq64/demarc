"""The light of a round thing, made the same on both sides of a lightmap seam."""

import numpy as np
from bpy_extras import mesh_utils

# How far outside a triangle its texels are still written, in texels.
EDGE = 1.5
# Faces that turn more than this (its cosine) from each other are not joined: a bevel between two sides.
TURN = 0.85


def join(objects, light, size):
    """Where islands meet at a vertex with one normal, give each the mean of their light there, fading
    to the next vertices. Smoothed by itself, each island of a cylinder is one flat stripe."""
    flat = lambda v: v / max(np.linalg.norm(v), 1e-9)
    out, jobs = light.copy(), []
    for o in objects:
        me = o.data
        uv = np.empty(len(me.loops) * 2, np.float64)
        me.uv_layers["Lightmap"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2) * size
        normals = np.empty(len(me.loops) * 3, np.float32)
        me.corner_normals.foreach_get("vector", normals)
        normals = np.round(normals.reshape(-1, 3), 2)
        of = {p: n for n, island in enumerate(mesh_utils.mesh_linked_uv_islands(me)) for p in island}
        me.calc_loop_triangles()
        own = {}
        for t in me.loop_triangles:
            middle = sum(uv[i] for i in t.loops) / 3
            for i in t.loops:
                to = middle - uv[i]
                x, y = (uv[i] + to * min(1, 0.75 / max(np.linalg.norm(to), 1e-9))).astype(int).clip(0, size - 1)
                key = (me.loops[i].vertex_index, tuple(normals[i]))
                own.setdefault(key, {}).setdefault(of[t.polygon_index], []).append((light[y, x], np.array(t.normal)))
        change = {}
        for key, islands in own.items():
            if len(islands) > 1:
                means = {n: (np.mean([l for l, _ in v], 0), flat(sum(f for _, f in v))) for n, v in islands.items()}
                change[key] = {n: np.mean([m for m, g in means.values() if f @ g > TURN], 0) - l for n, (l, f) in means.items()}
        for t in me.loop_triangles:
            keys = [(me.loops[i].vertex_index, tuple(normals[i])) for i in t.loops]
            if any(k in change for k in keys):
                jobs.append(([uv[i] for i in t.loops], [change.get(k, {}).get(of[t.polygon_index], 0.0) for k in keys]))
    # Those inside a triangle last, so that they are its own.
    for edge in (EDGE, 0.0):
        for (a, b, c), add in jobs:
            d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
            lo = np.floor(np.minimum(np.minimum(a, b), c) - edge).astype(int).clip(0, size - 1)
            hi = np.ceil(np.maximum(np.maximum(a, b), c) + edge).astype(int).clip(1, size)
            if (hi - lo).min() <= 0 or abs(d) < 1e-12:
                continue
            xs, ys = np.meshgrid(np.arange(lo[0], hi[0]) + 0.5, np.arange(lo[1], hi[1]) + 0.5)
            u = ((b[1] - c[1]) * (xs - c[0]) + (c[0] - b[0]) * (ys - c[1])) / d
            v = ((c[1] - a[1]) * (xs - c[0]) + (a[0] - c[0]) * (ys - c[1])) / d
            w = np.stack([u, v, 1 - u - v], -1)
            # A weight is the distance to the opposite side over the height.
            heights = abs(d) / np.array([np.linalg.norm(b - c), np.linalg.norm(c - a), np.linalg.norm(a - b)])
            covered = np.all(w * heights >= -edge, -1)
            w = np.clip(w, 0, 1)
            w /= w.sum(-1, keepdims=True)
            mix = sum(w[..., i, None] * np.atleast_1d(add[i]) for i in range(3))
            view = out[lo[1]:hi[1], lo[0]:hi[0]]
            view[covered] = (light[lo[1]:hi[1], lo[0]:hi[0]] + mix.reshape(view.shape))[covered]
    return out
