#!/usr/bin/env python3
"""Split c64.glb for web/index.html: geometry alone, and smaller textures."""

import base64
import json
import os
import struct

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
data = open(os.path.join(HERE, "c64.glb"), "rb").read()
n = struct.unpack_from("<I", data, 12)[0]
doc, blob = json.loads(data[20:20 + n]), data[28 + n:]
drop = {i["bufferView"] for i in doc["images"]}
views, out, remap = [], b"", {}
for i, v in enumerate(doc["bufferViews"]):
    if i in drop:
        continue
    o = v.get("byteOffset", 0)
    b = blob[o:o + v["byteLength"]]
    remap[i] = len(views)
    views.append({**v, "byteOffset": len(out)})
    out += b + bytes(-len(b) % 4)
for a in doc["accessors"]:
    a["bufferView"] = remap[a["bufferView"]]
for k in ("images", "textures", "samplers"):
    doc.pop(k, None)
doc["bufferViews"], doc["buffers"] = views, [{"byteLength": len(out)}]
doc["materials"] = [{"name": "C64"}]
js = json.dumps(doc, separators=(",", ":")).encode()
js += b" " * (-len(js) % 4)
glb = struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(out))
glb += struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(out), b"BIN\0") + out
# As JSON, since claude.ai does not serve .glb files to visitors on a public link
with open(os.path.join(HERE, "web", "geometry.json"), "w") as f:
    json.dump({"glb": base64.b64encode(glb).decode()}, f)
for name, q in (("basecolor", 90), ("normal", 95), ("orm", 90)):
    im = Image.open(os.path.join(HERE, "textures", f"c64_{name}.png")).convert("RGB")
    im.save(os.path.join(HERE, "web", f"{name}.jpg"), quality=q, subsampling=0)
