#!/usr/bin/env python3
"""vfyK_pop2.py — count the swatches across one row, by colour changes.

Saturation alone misses the two grey swatches (#1F1F1F default, #2C2D2F), so
walk the middle row of the swatch band and count colour-change runs.
"""
import sys

import numpy as np
from PIL import Image


def runs_along_row(a, y, x0, x1):
    row = a[y, x0:x1].astype(int)
    changes = [0]
    for i in range(1, len(row)):
        if np.abs(row[i] - row[i - 1]).max() > 6:
            changes.append(i)
    changes.append(len(row))
    out = []
    for s, e in zip(changes, changes[1:]):
        if e - s >= 4:
            out.append((x0 + s, x0 + e - 1, tuple(row[s].tolist())))
    return out


def main():
    for p in sys.argv[1:]:
        a = np.asarray(Image.open(p).convert("RGB"))
        print(f"{p}")
        # the swatch band's middle row
        for y in (160, 170, 175, 180):
            r = runs_along_row(a, y, 1040, 1390)
            print(f"   y={y}: {len(r)} runs")
            for s, e, c in r:
                print(f"      x {s}..{e} ({e-s+1}px)  #{c[0]:02x}{c[1]:02x}{c[2]:02x}")
            break
    print("VFYK_POP2_DONE")


main()