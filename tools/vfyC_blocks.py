#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

"""vfyC_blocks.py <png> — where are the surface-filled blocks in the month grid?

Finds runs of --surface (#1b1c1d) and --accent (#aecbfa) in the content area
(x >= 330) and reports each connected band, so a filled cell, a chip, or a
whole panel can be told apart without an image viewer.
"""
import sys

import numpy as np
from PIL import Image

BG = (0x13, 0x13, 0x14)
SURFACE = (0x1B, 0x1C, 0x1D)
ACCENT = (0xAE, 0xCB, 0xFA)


def runs(mask):
    idx = np.flatnonzero(np.diff(np.concatenate(([0], mask.view(np.int8), [0]))))
    return [(int(s), int(e) - 1) for s, e in idx.reshape(-1, 2)]


def main():
    for p in sys.argv[1:]:
        a = np.asarray(Image.open(p).convert("RGB")).astype(int)
        print(f"{p}")
        sub = a[:, 330:]
        for name, col, tol in (("surface #1b1c1d", SURFACE, 2),
                               ("accent #aecbfa", ACCENT, 30)):
            m = (np.abs(sub - np.array(col)).max(axis=2) <= tol)
            ys = np.nonzero(m.any(axis=1))[0]
            if len(ys) == 0:
                print(f"   {name}: none")
                continue
            # contiguous y bands
            bands = runs(m.any(axis=1))
            print(f"   {name}: {int(m.sum())} px, y bands {bands[:14]}")
            for y0, y1 in bands[:14]:
                rowm = m[y0:y1 + 1]
                xs = np.nonzero(rowm.any(axis=0))[0]
                if len(xs) == 0:
                    continue
                # x runs within the band
                xr = runs(rowm.any(axis=0))
                wide = [r for r in xr if r[1] - r[0] > 20]
                print(f"      y {y0}..{y1}: x runs >20px: "
                      f"{[(330 + s, 330 + e) for s, e in wide][:10]}")
    print("VFYC_BLOCKS_DONE")


main()
