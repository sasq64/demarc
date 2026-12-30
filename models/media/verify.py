"""Check the exported .glb files: blender -b --python-exit-code 1 -P verify.py"""

import os
import sys

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

for model, pieces in L.PIECES.items():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, model + ".glb"))
    bpy.context.view_layer.update()
    obs = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
    tris = sum(len(p.vertices) - 2 for o in obs.values() for p in o.data.polygons)
    images = {i.name: tuple(i.size) for i in bpy.data.images if i.size[0]}
    print(model, sorted(obs), "tris", tris, images)
    labels = L.LABELS[model]
    want = {node for node, _, _ in pieces.values()} | set(labels) | ({"Window"} if model == "cassette" else set())
    assert set(obs) == want, (set(obs), want)
    assert L.ROOTS[model] in bpy.data.objects and all(o.parent.name == L.ROOTS[model] for o in obs.values())
    assert tris <= L.TRIANGLES[model], tris
    assert all(max(abs(s - 1) for s in o.scale) < 1e-6 and o.location.length < 1e-9 for o in bpy.data.objects)
    assert all(size == ((L.LABEL_SIZE,) * 2 if "label" in name else (L.SIZE,) * 2) for name, size in images.items()), images
    pts = [o.matrix_world @ v.co for o in obs.values() for v in o.data.vertices]
    lo, hi = ([f(p[i] for p in pts) for i in range(3)] for f in (min, max))
    size = [(b - a) * 1000 for a, b in zip(lo, hi)]
    assert all(abs(a - b) < 0.3 for a, b in zip(size, L.SIZES[model])), size
    assert abs(lo[0] + hi[0]) < 2e-4 and abs(lo[1] + hi[1]) < 2e-4 and abs(lo[2]) < 2e-4, "its origin is not in the middle of its back"
    for name, o in obs.items():
        uv = [l.uv for l in o.data.uv_layers[0].data]
        assert all(-1e-6 <= c <= 1 + 1e-6 for u in uv for c in u), name
        if name in labels:
            x0, x1, y0, y1, z, back = labels[name]
            ends = [f(u[i] for u in uv) for i in (0, 1) for f in (min, max)]
            assert all(abs(a - b) < 1e-5 for a, b in zip(ends, (0, 1, 0, 1))), (name, ends)
            assert all((p.normal.z < -0.99) == back and abs(p.normal.z) > 0.99 for p in o.data.polygons), name
            # upright: u runs to the reader's right, v up the model
            for l in o.data.loops:
                co, u = o.data.vertices[l.vertex_index].co * 1000, o.data.uv_layers[0].data[l.index].uv
                right = (x1 - co.x) if back else (co.x - x0)
                assert abs(u[0] - right / (x1 - x0)) < 1e-4 and abs(u[1] - (co.y - y0) / (y1 - y0)) < 1e-4, name
            assert len(o.data.materials) == 1 and o.data.materials[0].name == f"{model}_{name.lower()}"
        elif name != "Window":
            assert o.data.materials[0].name == model
print("ok")
