#!/usr/bin/env python3
"""vfyK_ghost2.py — the empty-editor ghost's ICON-only extent and ink.

The icon sits above the two text lines.  Scan the band above the text and
report the icon's ink bbox on each side, so a size error is separable from a
colour error.

Web CSS: .empty-editor svg { width:70px; height:70px; stroke:var(--text-faint);
stroke-width:1.7 } on a 24x24 viewBox  ->  a stroke of 1.7*70/24 = 4.958 CSS px
= 6.198 device px, in #6f747b = rgb(111,116,123).
"""
import sys

import numpy as np
from PIL import Image


def icon_ink(a, y0, y1, x0, x1, bg):
    """rows in y0..y1 whose ink differs from the local background colour"""
    sub = a[y0:y1, x0:x1].astype(int)
    d = np.abs(sub - np.array(bg)).max(axis=2)
    m = d > 10
    ys, xs = np.nonzero(m)
    if len(xs) == 0:
        return None, 0
    return (int(xs.min()) + x0, int(ys.min()) + y0,
            int(xs.max()) + x0, int(ys.max()) + y0), int(m.sum())


def main():
    for p in sys.argv[1:]:
        a = np.asarray(Image.open(p).convert("RGB")).astype(int)
        # the editor pane is x 830..1536; centre it
        cx = 830 + (1536 - 830) // 2
        # icon band: well above the text lines
        bb, n = icon_ink(a, 370, 462, cx - 120, cx + 120, (0x13, 0x13, 0x14))
        print(f"{p}")
        if bb is None:
            print("   no icon ink")
            continue
        x0, y0, x1, y1 = bb
        print(f"   icon ink bbox: x {x0}..{x1}  y {y0}..{y1}  ({x1-x0+1} x {y1-y0+1})")
        print(f"   icon ink px: {n}")
        # count of pixels at each candidate colour inside the icon bbox
        sub = a[y0:y1 + 1, x0:x1 + 1]
        for name, tgt in (("web #6f747b", (0x6f, 0x74, 0x7b)),
                          ("native #9aa0a6", (0x9a, 0xa0, 0xa6))):
            d = np.abs(sub - np.array(tgt)).max(axis=2)
            print(f"     px exactly {name}: {int((d <= 3).sum())}")
        # how dark is the ink overall
        mx = sub.max(axis=2)
        print(f"     ink max-channel: min {int(mx.min())} median {int(np.median(mx))} "
              f"max {int(mx.max())}")
    print("VFYK_GHOST2_DONE")


main()