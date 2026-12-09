"""tmp_sidecol.py - the sidebar's contents, colour run by colour run.

Scan a vertical line down the MIDDLE of the sidebar (x=160, well inside its
264 logical px = 330 device px width) and print every run of the --border colour.
The sidebar's own right rule is at x ~328, so it cannot contaminate this scan, and
the .side-note's border-top is the one horizontal rule that crosses x=160.
"""
import os

import numpy as np
from PIL import Image

D = os.path.join(os.environ["TEMP"], "fr4", "frames4")
COL = np.array([0x2B, 0x2C, 0x2E])

for label, rel in (("native", "n/view-all.png"), ("web   ", "w/view-all.png")):
    im = np.asarray(Image.open(os.path.join(D, rel)).convert("RGB")).astype(int)
    col = im[80:845, 160]
    m = np.abs(col - COL).max(axis=1) <= 5
    runs = []
    i = 0
    while i < len(m):
        if m[i]:
            j = i
            while j + 1 < len(m) and m[j + 1]:
                j += 1
            runs.append((i + 80, j + 80, j - i + 1))
            i = j + 1
        else:
            i += 1
    print("=" * 60)
    print("%s: %d run(s) of --border down x=160, y 80..844" % (label, len(runs)))
    for a, b, w in runs:
        print("   y %d..%d (h %d)" % (a, b, w))