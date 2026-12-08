#!/usr/bin/env python3
"""vfyK_aa.py <native.png> <web.png> [label] — is the residual inside the glyphs?

Chrome's screenshot carries FreeType subpixel (RGB) antialiasing; Slint's
software renderer paints grayscale coverage.  The fringes sit on both sides
of every glyph edge and differ per channel, so a per-pixel metric on text is
dominated by them even when the type, position and colour are identical.

This splits the frame into "glyph" pixels (high local gradient, i.e. an edge
of some glyph or rule) and "flat" pixels (backgrounds, fills, borders), and
reports the residual for each:

  flat mean ~ 0     -> every surface, border, radius and position agrees
  glyph mean >> flat -> the residual is the antialiasing model, not layout

It also reports the residual restricted to pixels that are flat on the NATIVE
side AND flat on the WEB side, which is the strictest version: places where
both renderers drew a plain, un-antialiased colour.
"""
import sys

import numpy as np
from PIL import Image

R = 12


def inner(a):
    return a[R:a.shape[0] - R, R:a.shape[1] - R]


def grad(a):
    """max per-channel local gradient magnitude over a 3x3 neighbourhood"""
    g = np.zeros(a.shape[:2])
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            if dy == 0 and dx == 0:
                continue
            s = np.roll(np.roll(a, dy, axis=0), dx, axis=1)
            g = np.maximum(g, np.abs(a.astype(int) - s.astype(int)).max(axis=2))
    return g


def stat(A, B, mask=None):
    d = np.abs(A.astype(np.int16) - B.astype(np.int16))
    px = d.mean(axis=2)
    if mask is not None:
        if mask.sum() == 0:
            return 0.0, 0.0, 0
        px = px[mask]
    return float(d.mean() if mask is None else float(px).__class__ and float(
        (np.abs(A.astype(np.int16) - B.astype(np.int16)).mean(axis=2))[mask].mean())), \
        float(100.0 * (px > 12).mean()), int((px > 12).sum())


def main():
    na, nb = sys.argv[1], sys.argv[2]
    label = sys.argv[3] if len(sys.argv) > 3 else "frame"
    a = np.asarray(Image.open(na).convert("RGB"))
    b = np.asarray(Image.open(nb).convert("RGB"))
    h = min(a.shape[0], b.shape[0]); w = min(a.shape[1], b.shape[1])
    A = inner(a[:h, :w])
    B = inner(b[:h, :w])
    ga = grad(A)
    gb = grad(B)
    d = np.abs(A.astype(np.int16) - B.astype(np.int16))
    px = d.mean(axis=2)
    print(f"{label}: {w}x{h}")
    print(f"  ALL PIXELS      mean= {d.mean():6.3f}  %px>12= {100.0 * (px > 12).mean():6.3f}"
          f"  ({int((px > 12).sum())} px)")
    for name, mask in [
        ("glyph edges (either side gradient > 8)", (ga > 8) | (gb > 8)),
        ("flat on BOTH sides (gradient <= 8)", (ga <= 8) & (gb <= 8)),
        ("flat on BOTH sides (gradient <= 3)", (ga <= 3) & (gb <= 3)),
        ("flat both, and padded (gradient<=5, 3x3 dilate)", None),
    ]:
        if mask is None:
            base = (ga <= 5) & (gb <= 5)
            m = base.copy()
            for dy in (-1, 0, 1):
                for dx in (-1, 0, 1):
                    m |= np.roll(np.roll(base, dy, axis=0), dx, axis=1)
            mask = m
        n = int(mask.sum())
        if n == 0:
            continue
        mm = d.mean(axis=2)[mask].mean()
        big = 100.0 * ((px[mask]) > 12).mean()
        cnt = int(((px[mask]) > 12).sum())
        print(f"  {name:46s} mean= {mm:6.3f}  %px>12= {big:6.3f}  ({cnt} px of {n})")
    print("VFYK_AA_DONE")


main()