#!/usr/bin/env python3
"""vfyK_blobs.py <png> <x0> <x1> <y0> <y1> — saturated-region report (no scipy).

For each horizontal band of the rectangle, report how many pixels are
saturated (max-min >= minsat), their x extent and their mean colour.  A
photograph or emoji strip shows up as a wide, densely coloured band; coloured
text shows up as a text-width run of small counts.
"""
import sys

import numpy as np
from PIL import Image


def main():
    p = sys.argv[1]
    x0, x1, y0, y1 = (int(v) for v in sys.argv[2:6])
    minsat = int(sys.argv[6]) if len(sys.argv) > 6 else 40
    a = np.asarray(Image.open(p).convert("RGB")).astype(int)
    sub = a[y0:y1, x0:x1]
    sat = sub.max(axis=2) - sub.min(axis=2)
    mask = sat >= minsat
    print(f"{p}  x {x0}..{x1} y {y0}..{y1}  minsat={minsat}")
    # contiguous y bands containing any saturated pixel
    rows = mask.any(axis=1)
    idx = np.flatnonzero(np.diff(np.concatenate(([0], rows.view(np.int8), [0]))))
    for s, e in idx.reshape(-1, 2):
        ya, yb = y0 + int(s), y0 + int(e)
        band = mask[int(s):int(e)]
        cnt = int(band.sum())
        xs = np.nonzero(band.any(axis=0))[0]
        cols = sub[int(s):int(e)][band]
        m = cols.mean(axis=0)
        print(f"  band y {ya:4d}..{yb:4d}  h={int(e - s):3d}  saturated px={cnt:6d}"
              f"  x {x0 + int(xs[0]):4d}..{x0 + int(xs[-1]):4d}"
              f"  mean #{int(m[0]):02x}{int(m[1]):02x}{int(m[2]):02x}"
              f"  density={cnt / max(1, int(e - s) * (xs[-1] - xs[0] + 1)):.3f}")
    print("VFYK_BLOBS_DONE")


main()