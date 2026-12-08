#!/usr/bin/env python3
"""vfyK_focus.py <native.png> <web.png> <label> <x0> <x1> <y0> <y1>

Zoom into one rectangle and say WHAT differs: per-row/per-column delta
profiles and the most common (native colour -> web colour) pairs among the
pixels that differ.  The colour pairs name the element, so "the title text"
versus "a displaced box" stops being a guess.
"""
import sys
from collections import Counter

import numpy as np
from PIL import Image

R = 12


def main():
    na, nb, label = sys.argv[1], sys.argv[2], sys.argv[3]
    x0, x1, y0, y1 = (int(v) for v in sys.argv[4:8])
    a = np.asarray(Image.open(na).convert("RGB")).astype(np.int16)
    b = np.asarray(Image.open(nb).convert("RGB")).astype(np.int16)
    # take IMAGE coordinates and print IMAGE coordinates
    A = a[y0:y1, x0:x1]
    B = b[y0:y1, x0:x1]
    d = np.abs(A - B)
    px = d.mean(axis=2)
    big = px > 12
    print(f"{label}  x {x0}..{x1}  y {y0}..{y1}   mean= {d.mean():.3f}  "
          f"%px>12= {100.0 * big.mean():.3f}  ({int(big.sum())} px)")
    print("  row profile (mean, px>12) every 4 rows:")
    for y in range(0, A.shape[0], 4):
        seg = px[y:y + 4]
        bg = big[y:y + 4]
        if seg.size:
            print(f"    y {y0 + y:4d}  mean= {seg.mean():6.2f}  px>12= {int(bg.sum()):5d}"
                  f"  {'#' * min(60, int(bg.sum() // 5))}")
    print("  column profile (mean, px>12) every 8 columns:")
    for x in range(0, A.shape[1], 8):
        seg = px[:, x:x + 8]
        bg = big[:, x:x + 8]
        if seg.size:
            print(f"    x {x0 + x:4d}  mean= {seg.mean():6.2f}  px>12= {int(bg.sum()):5d}"
                  f"  {'#' * min(60, int(bg.sum() // 5))}")
    pairs = Counter()
    ys, xs = np.nonzero(big)
    for yy, xx in zip(ys.tolist(), xs.tolist()):
        pairs[(tuple(A[yy, xx].tolist()), tuple(B[yy, xx].tolist()))] += 1
    print("  top differing colour pairs (native -> web):")
    for (ca, cb), n in pairs.most_common(14):
        print(f"    {n:6d}  #{ca[0]:02x}{ca[1]:02x}{ca[2]:02x} -> #{cb[0]:02x}{cb[1]:02x}{cb[2]:02x}")
    print("VFYK_FOCUS_DONE")


main()