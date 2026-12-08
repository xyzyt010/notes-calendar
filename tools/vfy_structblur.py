#!/usr/bin/env python3
"""vfyK_struct.py <native.png> <web.png> [label] — STRUCTURAL vs AA residual.

The two renderers antialias differently: Chrome's headless screenshot carries
FreeType's subpixel RGB fringing on every glyph edge, Slint's software
renderer paints grayscale coverage.  Those fringes are 1 px wide and
per-channel, so they dominate any per-pixel metric on text-heavy frames while
being invisible to a reviewer looking at the page.

So every frame is measured twice:
  raw    - the canonical metric (gcmp.py), which counts the fringes
  blur3  - the same metric after a 3x3 box blur on both sides, which cancels
           a 1 px fringe but keeps anything structural (an offset edge, a
           missing rule, a wrong radius)
  blur5  - the same at 5x5, which survives even a 2-3 px misalignment

If blur3/blur5 are near zero, the residual is antialiasing, not layout.
"""
import sys

import numpy as np
from PIL import Image

R = 12


def inner(a):
    return a[R:a.shape[0] - R, R:a.shape[1] - R]


def box(a, k):
    if k <= 1:
        return a
    h, w, _ = a.shape
    p = np.pad(a, ((k // 2, k // 2), (k // 2, k // 2), (0, 0)), mode="edge")
    out = np.zeros_like(a)
    for dy in range(k):
        for dx in range(k):
            out += p[dy:dy + h, dx:dx + w]
    return out / (k * k)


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
    h = min(a.shape[0], b.shape[0]); w = min(a.shape[1], b.shape[1])
    A = inner(a[:h, :w]).astype(np.float64)
    B = inner(b[:h, :w]).astype(np.float64)
    dx, dy = best_offset(A, B)
    print(f"{label}: {w}x{h}  best shift dx={dx} dy={dy}")
    for k in (1, 3, 5, 7):
        Ab = box(A, k)
        Bb = box(B, k)
        Bb = np.roll(Bb, (dy, dx), axis=(0, 1))
        m, big, n = stat(Ab, Bb)
        print(f"  blur{k}: mean= {m:7.3f}  %px>12= {big:7.3f}  ({n} px)")
    # per-band structural (blur3) so the survivor is located
    Bb3 = np.roll(box(B, 3), (dy, dx), axis=(0, 1))
    Ab3 = box(A, 3)
    print("  --- blur3 bands (structural survivors) ---")
    H = Ab3.shape[0]
    for name, y0, y1 in [("topbar", 0, 80), ("sidebar", 80, 838),
                         ("list-header", 80, 122), ("grid/cards", 122, 700),
                         ("editor-head", 80, 150), ("editor-title", 150, 205),
                         ("editor-tagrow", 205, 245),
                         ("editor-body", 245, 780),
                         ("editor-foot", 780, 838), ("statusbar", 838, 864)]:
        y0i = max(0, min(H, y0 - R)); y1i = max(0, min(H, y1 - R))
        if y1i <= y0i:
            continue
        m, big, n = stat(Ab3[y0i:y1i], Bb3[y0i:y1i])
        flag = "  <<< structural" if m > 1.0 else ""
        print(f"    {name:14s} y {y0:4d}..{y1:4d}  mean= {m:6.3f}  %px>12= {big:6.3f}  ({n} px){flag}")
    print("VFYK_STRUCT_DONE")


main()