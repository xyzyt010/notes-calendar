"""Canonical native-vs-web comparer (verG).

Fixes the bug verifier F found in the earlier comparers: they skipped every
non-zero shift with `if ca.size != cb.size: continue`, so dx=dy=0 was an
artefact of the code, not a measurement. This one crops both images to the
common size FIRST and then genuinely searches shifts in +/-R.

Mean is the mean absolute per-channel difference over the inner region
(0..255). %px>12 is the fraction of pixels whose mean channel delta exceeds
12/255 - the "visibly different pixel" rate, which is what a side-by-side
reviewer would actually notice.
"""
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

import sys
import numpy as np
from PIL import Image

R = 12  # shift search radius in pixels


def crop_common(a, b):
    w = min(a.shape[1], b.shape[1])
    h = min(a.shape[0], b.shape[0])
    return a[:h, :w], b[:h, :w]


def inner(a):
    return a[R:a.shape[0] - R, R:a.shape[1] - R]


def best(ca, cb):
    """Search dx,dy in [-R,R]^2; return the offset with the lowest mean."""
    A = inner(ca)
    bestd = bestx = besty = None
    for dy in range(-R, R + 1):
        for dx in range(-R, R + 1):
            B = inner(np.roll(cb, (dy, dx), axis=(0, 1)))
            d = np.abs(A.astype(np.int16) - B.astype(np.int16))
            px = d.mean(axis=2)          # mean channel delta per pixel
            m = float(d.mean())
            if bestd is None or m < bestd:
                bestd, bestx, besty = m, dx, dy
    return bestd, bestx, besty


def stats(ca, cb, dx, dy):
    B = inner(np.roll(cb, (dy, dx), axis=(0, 1)))
    d = np.abs(inner(ca).astype(np.int16) - B.astype(np.int16))
    px = d.mean(axis=2)
    return float(d.mean()), float(100.0 * (px > 12).mean())


def main():
    na, nb = sys.argv[1], sys.argv[2]
    label = sys.argv[3] if len(sys.argv) > 3 else na.split("/")[-1]
    a = np.asarray(Image.open(na).convert("RGB"))
    b = np.asarray(Image.open(nb).convert("RGB"))
    ca, cb = crop_common(a, b)
    m, dx, dy = best(ca, cb)
    mean, big = stats(ca, cb, dx, dy)
    print(f"{label}: sizes {a.shape[1]}x{a.shape[0]} vs {b.shape[1]}x{b.shape[0]}"
          f"  mean= {mean:.3f}  %px>12= {big:.3f}  dx={dx} dy={dy}")
    m0, b0 = stats(ca, cb, 0, 0)
    print(f"    at dx=0 dy=0: mean= {m0:.3f}  %px>12= {b0:.3f}")


if __name__ == "__main__":
    main()
