#!/usr/bin/env python3
"""vfyK_ascii.py <png> <x0> <x1> <y0> <y1> [cols] [rows]

Render a rectangle of a PNG as ASCII (luminance buckets) so a region can be
eyeballed without an image viewer.  Coordinates are IMAGE pixels.
"""
import sys

import numpy as np
from PIL import Image

RAMP = " .:-=+*#%@"


def main():
    p = sys.argv[1]
    x0, x1, y0, y1 = (int(v) for v in sys.argv[2:6])
    cols = int(sys.argv[6]) if len(sys.argv) > 6 else 96
    rows = int(sys.argv[7]) if len(sys.argv) > 7 else 28
    a = np.asarray(Image.open(p).convert("RGB")).astype(float)
    lum = a.mean(axis=2)
    h, w = lum.shape
    xs = np.linspace(x0, x1, cols + 1).astype(int)
    ys = np.linspace(y0, y1, rows + 1).astype(int)
    # also emit a hue/sat marker so a coloured block is obvious
    mx = a.max(axis=2); mn = a.min(axis=2)
    sat = (mx - mn)
    print(f"{p}  x {x0}..{x1} y {y0}..{y1}  ({w}x{h})")
    hdr = "     " + "".join(str((xs[i] // 100) % 10) if i % 10 == 0 else " " for i in range(cols))
    print(hdr)
    for r in range(rows):
        ya, yb = ys[r], ys[r + 1]
        line = []
        for c in range(cols):
            xa, xb = xs[c], xs[c + 1]
            blk = lum[ya:yb, xa:xb]
            s = sat[ya:yb, xa:xb]
            if blk.size == 0:
                line.append(" ")
                continue
            v = blk.mean()
            i = int((255 - v) / 256 * len(RAMP))
            i = max(0, min(len(RAMP) - 1, i))
            ch = RAMP[i]
            if s.mean() > 25:
                ch = "C"          # saturated -> a colour, not grey text
            line.append(ch)
        print(f"{ya:4d} " + "".join(line))
    print("     legend: darker char = darker pixel, C = saturated colour")


main()