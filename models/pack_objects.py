#!/usr/bin/env python3
"""Write packs/<model>.pack, which minimarc draws, of the models in objects.py: all of them, or those named.
  uv run --no-project --with astc-encoder-py --with numpy --with pillow python pack_objects.py [model ...]

A pack has the meshes with a texture as one, each node a part of it, and two ASTC textures at half the model's size, deflated: the colour with
the occlusion as its alpha, and the normals. A vertex is its position, and apart from that 32 bytes: normal and
tangent as 4 snorm16, u and v, and what it shines by itself as 3 unorm16 with how much it is metal as the fourth."""

import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from pack import Data, Glb, encode, linear, turn, write

OWN = "../crates/demarc-vr/models"
MODELS = {
    "phone": f"{OWN}/phone.bin", "mouse": "a1352/a1352.glb", "books": "books/books.glb", "boombox": "boombox/boombox.glb", "tac2": "tac2/tac2.glb",
    "c64": "c64/c64.glb", "a1200": "a1200/a1200.glb", "spectrum": "spectrum/spectrum.glb", "atari800xl": "atari800xl/atari800xl.glb", "atarist": "atarist/atarist.glb", "1084": "1084/1084.glb", "1702": "1702/1702.glb", "sc1224": "sc1224/sc1224.glb", "1950": "1950/1950.glb", "cm14": f"{OWN}/crt.glb", "tv": f"{OWN}/tv.glb",
    "cassette": "media/cassette.glb", "floppy525": "media/floppy525.glb", "floppy35": "media/floppy35.glb", "cartridge": "media/cartridge.glb",
    "magholder": "magholder/magholder.glb", "diskbox35": "diskbox35/diskbox35.glb", "diskbox525": "diskbox525/diskbox525.glb",
    "trashcan": "trashcan/trashcan.glb", "corkboard": "corkboard/corkboard.glb", "1541": "1541/1541.glb", "atari1050": "atari1050/atari1050.glb", "a1010": "a1010/a1010.glb", "rq2102": "rq2102/rq2102.glb", "ps2_55sx": "ps2_55sx/ps2_55sx.glb", "modelm": "modelm/modelm.glb", "bigscreen": "bigscreen/bigscreen.glb",
}
TINTED = ("Shell", "Shell_Far")  # the nodes whose colour is chosen at runtime: their normals' fourth number is 1
TINTED_IN = {"diskbox35": ("Base", "Lid"), "diskbox525": ("Base", "Lid")}  # and those of one model only
LABEL = "_label"  # a material that ends so has its picture made at runtime: its textures are left out
CLEAR = "_lid"  # a material without textures that ends so is seen through: its part is <node>_Clear, its colour what it shines
LAMP = "LED_"  # nodes that are switched at runtime: packed with the glow they have when on
DARK = ("Led_Drive",)  # nodes whose own glow is left out: lights that are off
LAMP_IN = ("a1010",)  # the models whose DARK nodes are switched at runtime too
APART = ("books",)  # each node is an object, and stays around its own origin


class Mesh:
    def __init__(self, tinted=()):
        self.vertices, self.indices, self.parts, self.count, self.metal, self.tinted = [], [], [], 0, None, TINTED + tuple(tinted)

    def add(self, name, at, quat, position, normal, tangent, uv, glow, indices):
        first = self.count
        self.count += len(position)
        tinted = np.full((len(position), 1), float(name in self.tinted))
        self.vertices.append(np.hstack([position, normal, tangent, uv, np.broadcast_to(glow, (len(position), 3)), tinted]))
        self.indices.append(first + indices.astype(np.int64).ravel())
        self.parts.append({"name": name, "at": [float(v) for v in at], "turn": [float(v) for v in quat], "vertices": [first, self.count]})


def product(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz)


def read_glb(path, apart, tinted, dark):
    glb, mesh, textured, found = Glb(path), Mesh(tinted), [], []

    def walk(nodes, quat, at):
        for node in (glb.doc["nodes"][i] for i in nodes):
            assert "scale" not in node, node["name"]
            p = turn(quat) @ np.array(node.get("translation", (0, 0, 0))) + at
            q = product(quat, node.get("rotation", (0, 0, 0, 1)))
            r, move = (np.eye(3), np.zeros(3)) if apart else (turn(q), p)
            for prim in glb.doc["meshes"][node["mesh"]]["primitives"] if "mesh" in node else ():
                material = glb.doc["materials"][prim["material"]]
                look = material.get("pbrMetallicRoughness", {})
                clear = material["name"].endswith(CLEAR)
                if "baseColorTexture" not in look and not clear:
                    print("left out:", node["name"], material["name"])
                    continue
                if LABEL not in material["name"] and not clear:
                    textured.append(material)
                glow = material.get("emissiveFactor", (0, 0, 0))
                if node["name"].startswith(LAMP):
                    glow = material.get("extras", {}).get("emissive_on", glow)
                a = {k: glb.array(v) for k, v in prim["attributes"].items()}
                name = node["name"]
                if clear:
                    name, glow = name + "_Clear", look["baseColorFactor"][:3]
                    a = {"TANGENT": np.zeros((len(a["POSITION"]), 4)), "TEXCOORD_0": np.zeros((len(a["POSITION"]), 2)), **a}
                tangent = np.hstack([a["TANGENT"][:, :3] @ r.T, a["TANGENT"][:, 3:]])
                found.append((2 if LABEL in material["name"] else int(clear), name, p, q, a["POSITION"] @ r.T + move, a["NORMAL"] @ r.T, tangent, a["TEXCOORD_0"],
                              (0, 0, 0) if node["name"] in dark else glow, glb.array(prim["indices"])))
            walk(node.get("children", ()), q, p)

    walk(glb.doc["scenes"][0]["nodes"], (0, 0, 0, 1), np.zeros(3))
    for label, *part in sorted(found, key=lambda part: part[0]):  # what is clear after the rest, and labels last, as Mesh::label draws them
        mesh.add(*part)
    m = textured[0]
    color = linear(glb.image(m["pbrMetallicRoughness"]["baseColorTexture"]) / 255)
    ao, size = glb.image(m["occlusionTexture"])[..., 0] / 255, len(color)
    assert len(ao) <= size, "more occlusion than colour"
    ao = np.repeat(np.repeat(ao, size // len(ao), 0), size // len(ao), 1)
    normal = glb.image(m["normalTexture"])[..., :2] / 255
    while len(normal) > 2048:
        n = len(normal) // 2
        normal = normal.reshape(n, 2, n, 2, 2).mean((1, 3))
    mr = m["pbrMetallicRoughness"].get("metallicRoughnessTexture")
    if mr:
        # A vertex is metal if all of its triangles are, each by its middle.
        metal = glb.image(mr)[..., 2] / 255
        uv, tris = np.vstack(mesh.vertices)[:, 10:12], np.concatenate(mesh.indices).reshape(-1, 3)
        at = np.clip((uv[tris].mean(1) % 1 * len(metal)).astype(int), 0, len(metal) - 1)
        mesh.metal = np.ones(len(uv))
        np.minimum.at(mesh.metal, tris.ravel(), np.repeat(metal[at[:, 1], at[:, 0]], 3))
    return mesh, {"color": np.dstack([color, ao]), "normal": normal}


def read_bin(path):
    """What crates/demarc-vr/models/export.py wrote, laid on its back. It has no textures: the colours are what it shines."""
    raw, mesh = open(path, "rb").read(), Mesh()
    vertices, _ = np.frombuffer(raw[:8], "<u4")
    v = np.frombuffer(raw[8:8 + vertices * 36], "<f4").reshape(-1, 9)
    none = np.zeros((len(v), 4))
    mesh.add("", (0, 0, 0), (0, 0, 0, 1), v[:, [0, 2, 1]] * (1, 1, -1), v[:, [3, 5, 4]] * (1, 1, -1), none, none[:, :2], v[:, 6:], np.frombuffer(raw[8 + vertices * 36:], "<u2"))
    return mesh, {}


def half(image):
    n = len(image) // 2
    return image.reshape(n, 2, n, 2, -1).mean((1, 3))


def pack(name):
    path = os.path.join(HERE, MODELS[name])
    mesh, images = read_bin(path) if path.endswith(".bin") else read_glb(path, name in APART, TINTED_IN.get(name, ()), () if name in LAMP_IN else DARK)
    v, data = np.vstack(mesh.vertices), Data()
    assert len(v) < 65536
    unit = lambda a: np.round(np.clip(np.hstack([a, np.zeros((len(a), 4 - a.shape[1]))]), -1, 1) * 32767).astype("<i2")
    metal = np.zeros(len(v)) if mesh.metal is None else mesh.metal
    glow = np.round(np.clip(np.hstack([v[:, 12:15], metal[:, None]]), 0, 1) * 65535).astype("<u2")
    surface = np.hstack([unit(v[:, [3, 4, 5, 15]]).view("<u2"), unit(v[:, 6:10]).view("<u2"),
                         np.ascontiguousarray(v[:, 10:12], "<f4").view("<u2"), glow])
    head = {"parts": mesh.parts, "positions": data.add(v[:, :3].astype("<f4").tobytes()), "surface": data.add(surface.astype("<u2").tobytes()),
            "indices": data.add(np.concatenate(mesh.indices).astype("<u2").tobytes()), "textures": {}}
    for kind, image in images.items():
        _, info, texels = encode((kind, 4, half(image)))
        head["textures"][kind] = data.add_texture(info, texels)
    os.makedirs(os.path.join(HERE, "packs"), exist_ok=True)
    write(os.path.join(HERE, "packs", name + ".pack"), b"MODL", head, data)
    return f"{name}: {len(v)} vertices, {sum(map(len, mesh.indices)) // 3} triangles, {len(data.bytes) / 1e6:.1f} MB"


if __name__ == "__main__":
    with ProcessPoolExecutor(4) as pool:
        for line in pool.map(pack, sys.argv[1:] or MODELS):
            print(line)
