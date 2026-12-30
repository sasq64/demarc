"""Lay reference photos beside renders, and the two ways of drawing a shut box beside each other.
  python3 -B compare.py <directory of photos> <directory of renders>
The photos are named in the README and not in the repo. Writes renders/*_comparison.jpg."""

import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
photos, renders = sys.argv[1], sys.argv[2]
H = 800
# name -> pictures, each a file and the part of it to show (left, top, right, bottom as shares)
SHEETS = {
    "open": ((photos, "Contenitore_floppy_RPS.jpg", (0, 0, 1, 1)), (renders, "open.png", (.25, 0, .85, 1))),
    "closed": ((photos, "Diskette_box__4_.jpg", (0, 0, 1, 1)), (renders, "closed.png", (.15, .1, .9, .9))),
    "lock": ((photos, "Diskette_box__2_.jpg", (.25, 0, .8, .22)), (renders, "lock.png", (.2, .3, .9, 1))),
    "modes": ((renders, "closed.png", (.15, .1, .9, .9)), (renders, "closed_real.png", (.15, .1, .9, .9))),
    "modes_arm": ((renders, "arm.png", (.15, .1, .85, .9)), (renders, "arm_real.png", (.15, .1, .85, .9))),
}
for name, parts in SHEETS.items():
    ims = []
    for where, file, (a, b, c, d) in parts:
        im = Image.open(os.path.join(where, file)).convert("RGB")
        w, h = im.size
        im = im.crop((round(a * w), round(b * h), round(c * w), round(d * h)))
        ims.append(im.resize((round(im.width * H / im.height), H), Image.LANCZOS))
    sheet = Image.new("RGB", (sum(i.width for i in ims) + 8 * (len(ims) - 1), H), (255, 0, 255))
    x = 0
    for im in ims:
        sheet.paste(im, (x, 0))
        x += im.width + 8
    sheet.save(os.path.join(HERE, "renders", name + "_comparison.jpg"), quality=88)
    print(name)
