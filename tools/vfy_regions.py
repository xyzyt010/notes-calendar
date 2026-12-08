#!/usr/bin/env python3
"""vfyK_regions.py <native.png> <web.png> [label] — WHERE does the residual live?

Runs the same metric as the canonical comparer (gcmp.py) but breaks the frame
into the app's own horizontal bands and a coarse cell grid, and prints each
region's mean delta and %px>12 so the worst offender is identified instead of
argued about.  Read-only: works on PNGs that already exist.
"""
import sys

import numpy as np
from PIL import Image

R = 12

BANDS = [
    ("topbar            ", 0, 80),
    ("sidebar           ", 80, 838),
    ("list-header       ", 80, 122),
    ("grid / cards      ", 122, 700),
    ("grid lower        ", 700, 838),
    ("editor-head       ", 80, 150),
    ("editor-title      ", 150, 205),
    ("editor-tagrow     ", 205, 245),
    ("editor-body-text  ", 245, 780),
    ("editor-body-lower ", 780, 838),
    ("statusbar         ", 838, 864),
]


def inner(a):
    return a[R:a.shape[0] - R, R:a.shape[1] - R]


def best_offset(A, B):
    bd = bx = by = None
    for dy in range(-R, R + 1):
        for dx in range(-R, R + 1):
            Bs = np.roll(B, (dy, dx), axis=(0, 1))
            m = np.abs(A.astype(np.int16) - Bs.astype(np.int16)).mean()
            if bd is None or m < bd:
                bd, bx, by = m, dx, dy
    return bx, by


def stat(A, B):
    d = np.abs(A.astype(np.int16) - B.astype(np.int16))
    px = d.mean(axis=2)
    return float(d.mean()), float(100.0 * (px > 12).mean()), int((px > 12).sum())


def main():
    na, nb = sys.argv[1], sys.argv[2]
    label = sys.argv[3] if len(sys.argv) > 3 else "frame"
    a = np.asarray(Image.open(na).convert("RGB"))
    b = np.asarray(Image.open(nb).convert("RGB"))
    w = min(a.shape[1], b.shape[1]); h = min(a.shape[0], b.shape[0])
    A = inner(a[:h, :w]); B = inner(b[:h, :w])
    dx, dy = best_offset(A, B)
    print(f"{label}: {w}x{h}  best shift dx={dx} dy={dy}")
    Bs = np.roll(B, (dy, dx), axis=(0, 1))
    m, big, n = stat(A, Bs)
    print(f"  whole frame: mean= {m:.3f}  %px>12= {big:.3f}  ({n} px)")
    print("  --- horizontal bands (inner frame only) ---")
    H = A.shape[0]
    for name, y0, y1 in BANDS:
        y0i = max(0, min(H, y0 - R)); y1i = max(0, min(H, y1 - R))
        if y1i <= y0i:
            continue
        mm, bb, nn = stat(A[y0i:y1i], Bs[y0i:y1i])
        flag = "  <<<" if mm > 3.0 else ""
        print(f"    {name} y {y0:4d}..{y1:4d}  mean= {mm:6.3f}  %px>12= {bb:6.3f}  ({nn} px){flag}")
    print("  --- worst 12x8 cells ---")
    ch, cw = 8, 12
    cells = []
    for cy in range(ch):
        for cx in range(cw):
            ya, yb = cy * H // ch, (cy + 1) * H // ch
            xa, xb = cx * A.shape[1] // cw, (cx + 1) * A.shape[1] // cw
            mm, bb, nn = stat(A[ya:yb, xa:xb], Bs[ya:yb, xa:xb])
            cells.append((mm, bb, nn, cy, cx, xa, xb, ya, yb))
    cells.sort(reverse=True)
    for mm, bb, nn, cy, cx, xa, xb, ya, yb in cells[:12]:
        print(f"    cell r{cy} c{cx}  x {xa:4d}..{xb:4d} y {ya:4d}..{yb:4d}"
              f"  mean= {mm:6.3f}  %px>12= {bb:6.3f}  ({nn} px)")
    print("VFYK_REGIONS_DONE")


main()