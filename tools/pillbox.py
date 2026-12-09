"""tmp_pillbox.py - the search pill's exact box, native vs web.

1,901 px of native-only #232425 sit in the topbar (rows y20:518, y40:395).  If the
native pill's box differs from the web's by a pixel in width, height or position,
that is geometry and it is fixable.  Find the pill's ink box on each side to the
pixel.
"""
import os

import numpy as np
from PIL import Image

D = os.path.join(os.environ["TEMP"], "fr4", "frames4")
SURF2 = np.array([0x23, 0x24, 0x25])
TOL = 4


def pillbox(p):
    im = np.asarray(Image.open(p).convert("RGB")).astype(int)
    band = im[10:76]
    m = np.abs(band - SURF2).max(axis=2) <= TOL
    # keep only the widest run of columns - the pill - and not the Today pill etc.
    cols = m.any(axis=0)
    runs = []
    i = 0
    n = len(cols)
    while i < n:
        if cols[i]:
            j = i
            while j + 1 < n and cols[j + 1]:
                j += 1
            runs.append((i, j, j - i + 1))
            i = j + 1
        else:
            i += 1
    runs = [r for r in runs if r[2] > 200]
    if not runs:
        return None
    x0, x1, _ = max(runs, key=lambda r: r[2])
    sub = m[:, x0:x1 + 1]
    rows = sub.any(axis=1)
    ys = np.nonzero(rows)[0]
    return (x0, x1, ys.min() + 10, ys.max() + 10,
            x1 - x0 + 1, ys.max() - ys.min() + 1)


for label, rel in (("native", os.path.join("n", "view-all.png")),
                   ("web   ", os.path.join("w", "view-all.png"))):
    b = pillbox(os.path.join(D, rel))
    print("%s pill ink box: x %d..%d (w%d)  y %d..%d (h%d)"
          % (label, b[0], b[1], b[4], b[2], b[3], b[5]))
    if label.strip() == "native":
        nb = b
    else:
        wb = b
print()
print("native vs web: dx_left=%d dx_right=%d dy_top=%d dy_bottom=%d"
      % (nb[0] - wb[0], nb[1] - wb[1], nb[2] - wb[2], nb[3] - wb[3]))
print("width  native %d vs web %d  (%+d device px, %+.1f logical px)"
      % (nb[4], wb[4], nb[4] - wb[4], (nb[4] - wb[4]) / 1.25))
print("height native %d vs web %d  (%+d device px, %+.1f logical px)"
      % (nb[5], wb[5], nb[5] - wb[5], (nb[5] - wb[5]) / 1.25))