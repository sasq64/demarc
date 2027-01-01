"""Paint the gameshelf's textures: python3 make_textures.py <workdir>
The pine is the desk's: its painter is run here over this model's boards."""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout  # before the desk's painter asks for its own

DESK = os.path.join(HERE, "..", "desk", "make_textures.py")
exec(compile(open(DESK).read().split("\ndef main():")[0], DESK, "exec"))


def main():
    rects, scale = L.pack()
    M = N * SS
    col = np.empty((M, M, 3), F)
    col[:] = FILL
    H, rough, mpp = np.zeros((M, M), F), np.full((M, M), .45, F), np.ones((M, M), F)
    cover = np.zeros((M, M), bool)
    for (name, face), r in rects.items():
        w, h = r.size()
        sl = (slice(r.y * SS, (r.y + h) * SS), slice(r.x * SS, (r.x + w) * SS))
        col[sl], H[sl], rough[sl] = paint_board(name, face, r)
        mpp[sl], cover[sl] = r.mpp / SS, True
    gx = (np.roll(H, -1, 1) - np.roll(H, 1, 1)) / (2 * mpp)
    gy = (np.roll(H, -1, 0) - np.roll(H, 1, 0)) / (2 * mpp)
    nm = np.stack([-gx, gy, np.ones_like(H)], -1)
    nm[~cover] = (0, 0, 1)
    nm = half(nm / np.linalg.norm(nm, axis=-1, keepdims=True))
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)
    ao = np.load(os.path.join(WORK, "ao.npy"))[::-1]
    ao = np.where(half(cover.astype(F)) > 0, np.clip(ao, 0, 1), 1).astype(F)
    C = half(col) * (np.maximum(ao, .02) ** .3)[..., None]
    orm = np.stack([ao, half(rough), np.zeros_like(ao)], -1)
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(C, "gameshelf_basecolor.png")
    sv(orm, "gameshelf_orm.png")
    sv(nm * .5 + .5, "gameshelf_normal.png")
    print("atlas scale %.3f, covered %.0f%%" % (scale, 100 * cover.mean()))


main()
