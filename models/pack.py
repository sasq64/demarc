"""What the packs for minimarc have in common: a magic, the length of the JSON, the JSON, then the data it points
into. Needs numpy, Pillow and astc-encoder-py."""

import json
import struct
import zlib
from io import BytesIO

import numpy as np
from astc_encoder import ASTCConfig, ASTCContext, ASTCImage, ASTCProfile, ASTCSwizzle, ASTCType
from PIL import Image

QUALITY = 80

linear = lambda c: np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
srgb = lambda c: np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-9) ** (1 / 2.4) - 0.055)


def turn(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


class Glb:
    def __init__(self, path):
        raw = open(path, "rb").read()
        n = struct.unpack_from("<I", raw, 12)[0]
        self.doc, self.blob = json.loads(raw[20:20 + n]), raw[28 + n:]

    def view(self, i):
        v = self.doc["bufferViews"][i]
        return self.blob[v.get("byteOffset", 0):][:v["byteLength"]]

    def array(self, i):
        a = self.doc["accessors"][i]
        kind = {5126: "<f4", 5123: "<u2", 5125: "<u4"}[a["componentType"]]
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        return np.frombuffer(self.view(a["bufferView"]), kind).reshape(-1, width)[:a["count"]]

    def image(self, texture):
        source = self.doc["images"][self.doc["textures"][texture["index"]]["source"]]
        return np.asarray(Image.open(BytesIO(self.view(source["bufferView"]))).convert("RGB"))


def encode(job):
    """All levels of a linear RGBA image, or of the x and y of a normal map, which go to red and alpha."""
    name, block, level = job
    normal = level.shape[2] == 2
    if normal:
        level = np.dstack([level[..., :1]] * 3 + [level[..., 1:]])
    config = ASTCConfig(ASTCProfile.LDR if normal else ASTCProfile.LDR_SRGB, block, block, 1, QUALITY)
    context, out, size = ASTCContext(config), b"", len(level)
    assert level.shape == (size, size, 4) and size & (size - 1) == 0 and block in (4, 8)
    while True:
        s = len(level)
        texels = level if normal else np.dstack([srgb(level[..., :3]), level[..., 3]])
        data = np.round(np.clip(texels, 0, 1) * 255).astype(np.uint8).tobytes()
        out += context.compress(ASTCImage(ASTCType.U8, s, s, 1, data), ASTCSwizzle.from_str("rgba"))
        if s == 1:
            return name, {"size": size, "block": block}, out
        level = level.reshape(s // 2, 2, s // 2, 2, 4).mean((1, 3))


class Data:
    def __init__(self):
        self.bytes = b""

    def add(self, b):
        self.bytes += b"\0" * (-len(self.bytes) % 4)
        start = len(self.bytes)
        self.bytes += b
        return [start, len(self.bytes)]

    def add_texture(self, info, texels):
        return {**info, "data": self.add(zlib.compress(texels, 9))}


def write(path, magic, head, data):
    head = json.dumps(head).encode()
    head += b" " * (-len(head) % 4)
    with open(path, "wb") as f:
        f.write(magic + struct.pack("<I", len(head)) + head + data.bytes)
