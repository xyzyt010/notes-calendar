#!/usr/bin/env python3
"""verK_hoverrows.py <dir> — which row carries the #232425 hover fill?"""
import glob
import os
import sys

import numpy as np
from PIL import Image

ROWS = [(132, 180, "row0 All notes"), (180, 227, "row1 Pinned"),
        (227, 275, "row2 Favorites"), (275, 322, "row3 Archive"),
        (322, 370, "row4 Trash"), (370, 417, "row5 TAGS")]
HOVER = (0x23, 0x24, 0x25)


def main():
    files = sorted(glob.glob(os.path.join(sys.argv[1], "*.png")))
    for p in files:
        a = np.asarray(Image.open(p).convert("RGB")).astype(int)
        m = (np.abs(a - np.array(HOVER)).max(axis=2) <= 3)
        hits = []
        for y0, y1, name in ROWS:
            n = int(m[y0:y1 + 1, 15:301].sum())
            if n > 300:
                hits.append(f"{name} ({n} px)")
        # the active row's accent-soft fill (a blend of #aecbfa29 over #131314)
        act = (np.abs(a - np.array((0x3a, 0x3f, 0x45))).max(axis=2) <= 6)
        ah = []
        for y0, y1, name in ROWS:
            n = int(act[y0:y1 + 1, 15:301].sum())
            if n > 300:
                ah.append(f"{name} ({n} px)")
        print(f"{os.path.basename(p)}")
        print(f"    #232425 fill on: {', '.join(hits) if hits else 'none'}")
        print(f"    accent-soft fill on: {', '.join(ah) if ah else 'none'}")


main()