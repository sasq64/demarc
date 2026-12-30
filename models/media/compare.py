"""Lay a reference photo beside the render of the same side, and one over the other.
  python3 -B compare.py <directory of photos> <directory of renders>
The renders are render.py's `front` and `back`; the photos are named in the README and not in the repo.
Writes renders/<model>_<view>_comparison.jpg."""

import os
import sys

from PIL import Image

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

PX, MARGIN = 8, 4  # as render.py
# model, view -> photo, the object's box in it, quarter turns
PHOTOS = {
    ("cassette", "front"): ("cassette/Compact_Cassette_05.jpg", (245, 178, 1743, 1121), 2),
    ("floppy525", "front"): ("f525/5_25_inch_floppy_disk.jpg", (29, 35, 1078, 1087), 0),
    ("floppy525", "back"): ("f525/5_25_inch_floppy_disk_back.jpg", (27, 34, 1076, 1086), 0),
    ("floppy35", "front"): ("f35/3_5__Floppy_Disk__Front_.jpg", (114, 96, 1806, 1830), 0),
    ("floppy35", "back"): ("f35/3_5__Floppy_Disk__Back_.jpg", (120, 48, 1741, 1695), 0),
    ("cartridge", "front"): ("cart/CBM64CartridgeInternationalSoccer.jpg", (37, 71, 1436, 1890), 0),
}

photos, renders = sys.argv[1], sys.argv[2]
for (model, view), (name, box, turns) in PHOTOS.items():
    w, h = (round(v * PX) for v in L.SIZES[model][:2])
    photo = Image.open(os.path.join(photos, name)).convert("RGB").crop(box).rotate(90 * turns, expand=True).resize((w, h), Image.LANCZOS)
    m = MARGIN * PX
    render = Image.open(os.path.join(renders, f"{model}_{view}.png")).convert("RGB").crop((m, m, m + w, m + h))
    sheet = Image.new("RGB", (3 * w + 16, h), (255, 0, 255))
    for i, im in enumerate((photo, render, Image.blend(photo, render, 0.5))):
        sheet.paste(im, (i * (w + 8), 0))
    os.makedirs(os.path.join(HERE, "renders"), exist_ok=True)
    sheet.save(os.path.join(HERE, "renders", f"{model}_{view}_comparison.jpg"), quality=88)
    print(model, view)
