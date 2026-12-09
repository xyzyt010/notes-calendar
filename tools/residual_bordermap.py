"""tmp_bordermap.py - where does the native paint #2b2c2e (--border) and the web not?

The classifier found 2,348 px of native #2b2c2e among the "real difference" set -
by far the largest single fixable item on the notes board.  Map those pixels by
row and by column so the rule that paints them can be named.
"""
import os
from collections import Counter

import numpy as np
from PIL import Image

D = os.path.join(os.environ["TEMP"], "fr4", "frames4")
a = np.asarray(Image.open(os.path.join(D, "n", "view-all.png")).convert("RGB")).astype(int)
b = np.asarray(Image.open(os.path.join(D, "w", "view-all.png")).convert("RGB")).astype(int)
h = min(a.shape[0], b.shape[0])
w = min(a.shape[1], b.shape[1])
a, b = a[:h, :w], b[:h, :w]

COLS = [(0x2B, 0x2C, 0x2E), (0x23, 0x24, 0x25), (0x9A, 0xA0, 0xA6),
        (0xE8, 0xEA, 0xED), (0x6F, 0x74, 0x7B)]

for col in COLS:
    nat = (np.abs(a - np.array(col)).max(axis=2) <= 3)
    web = (np.abs(b - np.array(col)).max(axis=2) <= 3)
    only_native = nat & ~web
    if not only_native.any():
        print("#%02x%02x%02x : not present in the native-only set" % col)
        continue
    ys, xs = np.nonzero(only_native)
    print("=" * 84)
    print("#%02x%02x%02x  native-only: %d px" % (col[0], col[1], col[2], only_native.sum()))
    # cluster by row band
    rowc = Counter((ys // 20 * 20).tolist())
    print("   rows:", " ".join("y%d:%d" % (k, v) for k, v in sorted(rowc.items())[:14]))
    colc = Counter((xs // 20 * 20).tolist())
    print("   cols:", " ".join("x%d:%d" % (k, v) for k, v in sorted(colc.items())[:14]))
    # and the biggest connected-ish runs
    print("   bbox x %d..%d  y %d..%d" % (xs.min(), xs.max(), ys.min(), ys.max()))