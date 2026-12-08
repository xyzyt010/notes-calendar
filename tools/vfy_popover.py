#!/usr/bin/env python3
"""vfyK_pop.py — locate the colour popover on both sides and compare.

Both the web (.color-pop { background:var(--surface-2) }) and the native
(Theme.surface-2) fill the popover with #232425, so the box can be found by
that colour alone on either side.  Then the swatches are located inside it, so
a position error is separable from a layout error.

Web CSS: .color-pop { position:absolute; top:46px; left:0 } inside
.color-wrap, which wraps #colorBtn - i.e. it hangs off the droplet button's
own top-left corner.  .editor-head has padding 0 14px, gap 2px, and the
droplet is the 4th of six 40px buttons.
"""
import sys

import numpy as np
from PIL import Image

FILL = (0x23, 0x24, 0x25)


def find_box(a, ylo=100):
    """the largest connected region of #232425 below ylo (the popover, not the
    topbar's hover circles, which are the same colour)"""
    h, w, _ = a.shape
    m = (np.abs(a.astype(int) - np.array(FILL)).max(axis=2) <= 3)
    seen = np.zeros_like(m, dtype=bool)
    best = (0, None)
    from collections import deque
    for y in range(ylo, h, 2):
        for x in range(0, w, 2):
            if m[y, x] and not seen[y, x]:
                q = deque([(y, x)])
                seen[y, x] = True
                n = 0
                x0 = x1 = x
                y0 = y1 = y
                while q:
                    cy, cx = q.popleft()
                    n += 1
                    x0 = min(x0, cx); x1 = max(x1, cx)
                    y0 = min(y0, cy); y1 = max(y1, cy)
                    for dy in (-1, 0, 1):
                        for dx in (-1, 0, 1):
                            ny, nx = cy + dy, cx + dx
                            if 0 <= ny < h and 0 <= nx < w and m[ny, nx] and not seen[ny, nx]:
                                seen[ny, nx] = True
                                q.append((ny, nx))
                if n > best[0]:
                    best = (n, (x0, y0, x1, y1))
    return best


def swatches(a, box):
    """saturated swatch columns inside the popover box"""
    x0, y0, x1, y1 = box
    sub = a[y0:y1 + 1, x0:x1 + 1].astype(int)
    sat = sub.max(axis=2) - sub.min(axis=2)
    col = (sat > 25).sum(axis=0)
    # find the runs of columns containing saturated ink
    on = col > 3
    idx = np.flatnonzero(np.diff(np.concatenate(([0], on.view(np.int8), [0]))))
    runs = []
    for s, e in idx.reshape(-1, 2):
        runs.append((x0 + int(s), x0 + int(e) - 1, int(e - s)))
    return runs


def main():
    for p in sys.argv[1:]:
        a = np.asarray(Image.open(p).convert("RGB"))
        n, box = find_box(a)
        print(f"{p}")
        if box is None:
            print("   no #232425 popover found")
            continue
        x0, y0, x1, y1 = box
        print(f"   popover box: x {x0}..{x1}  y {y0}..{y1}   ({x1-x0+1} x {y1-y0+1})")
        runs = swatches(a, box)
        print(f"   saturated swatch columns: {len(runs)}")
        for r in runs:
            print(f"      x {r[0]}..{r[1]}  ({r[2]} px wide)")
    print("VFYK_POP_DONE")


main()