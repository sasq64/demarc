#!/usr/bin/env python3
"""Write a1352-ktx2.glb: a1352.glb with its textures as UASTC KTX2, which Quest
keeps compressed (ASTC 4x4) in memory. Needs `ktx` from Khronos' KTX-Software
on the PATH, or its path as the first argument."""

import json
import os
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
KTX = sys.argv[1] if len(sys.argv) > 1 else "ktx"
OUT = sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp()


def encode(name):
    srgb = name == "a1352_basecolor"
    dst = os.path.join(OUT, name + ".ktx2")
    cmd = [KTX, "create", "--format", "R8G8B8_SRGB" if srgb else "R8G8B8_UNORM", "--assign-tf", "srgb" if srgb else "linear",
           "--assign-primaries", "bt709" if srgb else "none", "--generate-mipmap", "--encode", "uastc", "--uastc-quality", "2",
           "--uastc-rdo", "--uastc-rdo-l", "0.5", "--zstd", "18"]
    if name == "a1352_normal":
        cmd.append("--normalize")
    subprocess.run(cmd + [os.path.join(HERE, "textures", name + ".png"), dst], check=True)
    subprocess.run([KTX, "validate", "--gltf-basisu", dst], check=True)
    return open(dst, "rb").read()


data = open(os.path.join(HERE, "a1352.glb"), "rb").read()
n = struct.unpack_from("<I", data, 12)[0]
doc = json.loads(data[20:20 + n])
blob = data[28 + n:]
with ThreadPoolExecutor() as ex:
    enc = dict(zip([i["name"] for i in doc["images"]], ex.map(encode, [i["name"] for i in doc["images"]])))
new = {i["bufferView"]: enc[i["name"]] for i in doc["images"]}
out = b""
for i, v in enumerate(doc["bufferViews"]):
    o = v.get("byteOffset", 0)
    b = new.get(i, blob[o:o + v["byteLength"]])
    v["byteOffset"], v["byteLength"] = len(out), len(b)
    out += b + bytes(-len(b) % 4)
doc["buffers"][0]["byteLength"] = len(out)
for i in doc["images"]:
    i["mimeType"] = "image/ktx2"
for t in doc["textures"]:
    t["extensions"] = {"KHR_texture_basisu": {"source": t.pop("source")}}
for k in ("extensionsUsed", "extensionsRequired"):
    doc[k] = sorted({*doc.get(k, []), "KHR_texture_basisu"})
js = json.dumps(doc, separators=(",", ":")).encode()
js += b" " * (-len(js) % 4)
with open(os.path.join(HERE, "a1352-ktx2.glb"), "wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(out)))
    f.write(struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(out), b"BIN\0") + out)
