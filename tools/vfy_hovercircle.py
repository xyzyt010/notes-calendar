#!/usr/bin/env python3
"""vfyK_circle.py — measure the .iconbtn:hover circle around the editor head's
pin button on both sides.

Web: .iconbtn:hover { background:var(--surface-2) } = #232425 on #131314,
40x40 CSS = 50x50 device, border-radius 50%.
Native: Theme.icon-hover-bg in web-exact dark = #232425, IconButton size 40px
logical = 50x50 device, radius size/2.

Both should paint the SAME circle at the SAME place.  The resting editor frame
on each side is the baseline, so the delta is exactly the hover fill.
"""
import sys

import numpy as np
from PIL import Image

HOVER = (0x23, 0x24, 0x25)
BG = (0x13, 0x13, 0x14)


def circle(a, cx, cy):
    """the run of #232425 around (cx,cy) that is not there in the background"""
    m = (np.abs(a.astype(int) - np.array(HOVER)).max(axis=2) <= 3)
    ys, xs = np.nonzero(m)
    if len(xs) == 0:
        return None, 0
    # keep only pixels near the button
    near = (np.abs(xs - cx) < 40) & (np.abs(ys - cy) < 40)
    xs, ys = xs[near], ys[near]
    if len(xs) == 0:
        return None, 0
    return (int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max())), int(near.sum())


def main():
    # (native hover, native resting, web hover, web resting-ish, label)
    sets = [
        ("pin",
         "/tmp/keep-shot/vfyK-native-r250/61-head-pin-hover.png",
         "/tmp/keep-shot/vfyK-native-r250/60-editor-open.png",
         "/tmp/keep-shot/vfyK-web-k-r240/head-pin-hover.png",
         "/tmp/keep-shot/vfy-webeditor-r1/10-editor.png"),
    ]
    for label, nh, nr, wh, wr in sets:
        for tag, p in (("native-hover", nh), ("native-rest", nr),
                       ("web-hover", wh), ("web-rest", wr)):
            a = np.asarray(Image.open(p).convert("RGB"))
            # the pin button is the 1st of six: 873 + 52.5*i at y 114
            bb, n = circle(a, 873, 114)
            if bb is None:
                print(f"  {tag:13s} no #232425 circle near (873,114)")
            else:
                x0, y0, x1, y1 = bb
                print(f"  {tag:13s} circle x {x0}..{x1} y {y0}..{y1} "
                      f"({x1-x0+1}x{y1-y0+1})  {n} px")
        print()
    print("VFYK_CIRCLE_DONE")


main()