"""Lay reference photos beside renders: python3 -B compare.py <directory of photos> <directory of renders>
The photos are named in the README and not in the repo; the renders are render.py's, named as below.
Writes renders/<name>_comparison.jpg, and renders/modes_comparison.jpg of the stand-in beside the real disks."""

import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
H = 600
# name: the pictures in a row; a photo's crop box may follow its name
SHEETS = {
    "closed": (("a33.jpg", None), ("low_n=0.png", None), ("b03.jpg", None), ("front_n=0.png", None)),
    "open": (("g03.jpg", None), ("hero_open_n=0.png", None), ("h04.jpg", None), ("rear_open_n=0.png", None)),
    "filled": (("a08.jpg", None), ("low.png", None), ("b31.jpg", (800, 0, 2100, 2000)), ("top_n=0.png", None)),
    "modes": (("hero.png", None), ("hero_real.png", None), ("hero_n=37.png", None), ("hero_n=37_real.png", None)),
}

photos, renders = sys.argv[1], sys.argv[2]
for name, row in SHEETS.items():
    ims = []
    for file, crop in row:
        path = os.path.join(renders if file.endswith(".png") else photos, file)
        im = Image.open(path).convert("RGB")
        if crop:
            im = im.crop(crop)
        ims.append(im.resize((round(im.width * H / im.height), H), Image.LANCZOS))
    sheet = Image.new("RGB", (sum(i.width for i in ims) + 8 * (len(ims) - 1), H), (255, 0, 255))
    x = 0
    for im in ims:
        sheet.paste(im, (x, 0))
        x += im.width + 8
    os.makedirs(os.path.join(HERE, "renders"), exist_ok=True)
    sheet.save(os.path.join(HERE, "renders", name + "_comparison.jpg"), quality=88)
    print(name)
