"""tmp_scan865.py - the web frame is 865 tall, the native 864.  Re-scan uncropped.

The comparison crops both to 864, so the web's LAST row is never compared.  If the
web's statusbar rule sits on that row it would be invisible to a cropped scan,
which is exactly what happened: the web showed no rule near the bottom at all.
Scan the full 865 and measure the y133 rule's width so both can be named.
"""
import os

import numpy as np
from PIL import Image

D = os.path.join(os.environ["TEMP"], "fr4", "frames4")
COL = np.array([0x2B, 0x2C, 0x2E])

for label, rel in (("native", "n/view-all.png"), ("web   ", "w/view-all.png")):
    im = np.asarray(Image.open(os.path.join(D, rel)).convert("RGB")).astype(int)
    H, W, _ = im.shape
    print("=" * 74)
    print("%s: %dx%d" % (label, W, H))
    for x in (800, 160):
        col = im[:, x]
        m = np.abs(col - COL).max(axis=1) <= 6
        runs = []
        i = 0
        while i < len(m):
            if m[i]:
                j = i
                while j + 1 < len(m) and m[j + 1]:
                    j += 1
                runs.append((i, j, j - i + 1))
                i = j + 1
            else:
                i += 1
        print("   x=%-4d runs: %s" % (x, "  ".join("y%d..%d(h%d)" % r for r in runs)))
    # the y133 rule's width, on whichever side has it
    for y in (133, 832, 833, 864):
        if y >= H:
            continue
        row = im[y, :]
        m = np.abs(row - COL).max(axis=1) <= 6
        if m.sum() > 50:
            xs = np.nonzero(m)[0]
            print("   y=%-4d width: x%d..%d (w %d)" % (y, xs.min(), xs.max(),
                                                       xs.max() - xs.min() + 1))