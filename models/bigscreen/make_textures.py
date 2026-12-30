#!/usr/bin/env python3
"""Paint the big screen's textures into textures/: aluminium, black cloth, steel and strap, a quarter each."""

import os
import sys

import numpy as np
from PIL import Image

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
SIZE = 1024
r = np.random.default_rng(12)


def noise(cells):
    g = r.random((cells, cells))
    return np.asarray(Image.fromarray((g * 255).astype(np.uint8)).resize((SIZE // 2, SIZE // 2), Image.BICUBIC)) / 255


color, rough, metal = np.zeros((SIZE, SIZE, 3)), np.zeros((SIZE, SIZE)), np.zeros((SIZE, SIZE))
h = SIZE // 2
for (y, x), base, amp, ro, me in (((0, 0), (0.66, 0.67, 0.69), 0.08, 0.35, 1.0), ((0, h), (0.012, 0.012, 0.014), 0.4, 0.97, 0.0),
                                  ((h, 0), (0.20, 0.21, 0.22), 0.2, 0.5, 1.0), ((h, h), (0.05, 0.05, 0.06), 0.3, 0.8, 0.0)):
    n = (noise(48) * 0.6 + noise(160) * 0.4)[..., None]
    color[y:y + h, x:x + h] = np.array(base) * (1 + amp * (n - 0.5) * 2)
    rough[y:y + h, x:x + h], metal[y:y + h, x:x + h] = ro, me
save = lambda name, a: Image.fromarray(np.round(np.clip(a, 0, 1) * 255).astype(np.uint8)).save(os.path.join(HERE, "textures", name))
os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)
save("bigscreen_basecolor.png", color)
save("bigscreen_normal.png", np.dstack([np.full((SIZE, SIZE), 0.5), np.full((SIZE, SIZE), 0.5), np.ones((SIZE, SIZE))]))
save("bigscreen_orm.png", np.dstack([np.ones((SIZE, SIZE)), rough, metal]))
