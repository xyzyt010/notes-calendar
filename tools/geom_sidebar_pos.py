"""tmp_sidepos.py - which sidebar element is 3 device px low?

The .side-note's border-top is at native y438 vs web y435.  The note is the last
element in the sidebar's flow, so its y is the sum of everything above it.  Measure
the y of each sidebar landmark in both frames to find where the 3 device px
(2.4 logical px) creeps in.

Landmarks, found by their own colour rather than by coordinate:
  FOLDERS header  - --text-faint #6f747b small caps, the first such band
  TAGS header     - the second --text-faint band
  the tag rows    - --text-dim #9aa0a6 icons, between them
  the side-note   - the --border rule at the bottom
"""
import os

import numpy as np
from PIL import Image

D = os.path.join(os.environ["TEMP"], "fr4", "frames4")


def bands(im, colour, y0, y1, x0, x1, tol=6, minpx=8):
    sub = im[y0:y1, x0:x1]
    m = np.abs(sub - np.array(colour)).max(axis=2) <= tol
    counts = m.sum(axis=1)
    out = []
    i = 0
    while i < len(counts):
        if counts[i] >= minpx:
            j = i
            while j + 1 < len(counts) and counts[j + 1] >= minpx:
                j += 1
            out.append((i + y0, j + y0, int(counts[i:j + 1].sum())))
            i = j + 1
        else:
            i += 1
    return out


for label, rel in (("native", "n/view-all.png"), ("web   ", "w/view-all.png")):
    im = np.asarray(Image.open(os.path.join(D, rel)).convert("RGB")).astype(int)
    print("=" * 74)
    print(label)
    faint = bands(im, (0x6F, 0x74, 0x7B), 80, 500, 20, 320, minpx=8)
    dim = bands(im, (0x9A, 0xA0, 0xA6), 80, 500, 20, 320, minpx=8)
    print("   --text-faint bands in the sidebar (y ranges):")
    for a, b, n in faint[:8]:
        print("      y %3d..%3d (h %2d, %d px)" % (a, b, b - a + 1, n))
    print("   --text-dim bands in the sidebar (y ranges):")
    for a, b, n in dim[:8]:
        print("      y %3d..%3d (h %2d, %d px)" % (a, b, b - a + 1, n))