"""geomcmp2.py - positional geometry, with a precise rule detector.

geomcmp.py's rule measurement took the span between the first and last row
containing the colour, so a 1px rule next to a 26px statusbar measured 26px tall
and nearly everything read as "MOVED".  This version finds the CONTIGUOUS band
with the most pixels, which is the actual element, and prints the band's height so
a rule is a rule and a filled panel is a panel.
"""
import os

import numpy as np
from PIL import Image

D = os.path.join(os.environ.get("SXS_TREE",
                                os.path.join(os.environ["TEMP"], "fr4")), "frames4")
TOL = 1


def load(rel):
    return np.asarray(Image.open(os.path.join(D, rel)).convert("RGB")).astype(int)


def best_band(im, colour, y0, y1, x0, x1, tol=4, minw=100):
    """The contiguous row band of `colour` holding the most pixels."""
    sub = im[y0:y1, x0:x1]
    m = np.abs(sub - np.array(colour)).max(axis=2) <= tol
    counts = m.sum(axis=1)
    bands = []
    i = 0
    n = len(counts)
    while i < n:
        if counts[i] > 0:
            j = i
            while j + 1 < n and counts[j + 1] > 0:
                j += 1
            bands.append((i, j, int(counts[i:j + 1].sum())))
            i = j + 1
        else:
            i += 1
    bands = [b for b in bands if b[2] >= minw]
    return max(bands, key=lambda b: b[2]) if bands else None


def widest_cols(im, colour, y0, y1, x0, x1, tol=4, minw=100):
    sub = im[y0:y1, x0:x1]
    m = np.abs(sub - np.array(colour)).max(axis=2) <= tol
    cols = m.any(axis=0)
    runs = []
    i = 0
    n = len(cols)
    while i < n:
        if cols[i]:
            j = i
            while j + 1 < n and cols[j + 1]:
                j += 1
            if j - i + 1 >= minw:
                runs.append((i + x0, j + x0, j - i + 1))
            i = j + 1
        else:
            i += 1
    return max(runs, key=lambda r: r[2]) if runs else None


def topbar_rule(im):
    c = widest_cols(im, (0x2B, 0x2C, 0x2E), 70, 90, 0, 1536, minw=800)
    if not c:
        return None
    b = best_band(im, (0x2B, 0x2C, 0x2E), 70, 90, c[0], c[1] + 1, minw=800)
    if not b:
        return None
    return (c[0], c[1], b[0] + 70, b[1] + 70, c[2], b[1] - b[0] + 1)


def statusbar_rule(im):
    c = widest_cols(im, (0x2B, 0x2C, 0x2E), 812, 840, 0, 1536, minw=800)
    if not c:
        return None
    b = best_band(im, (0x2B, 0x2C, 0x2E), 812, 840, c[0], c[1] + 1, minw=800)
    if not b:
        return None
    return (c[0], c[1], b[0] + 812, b[1] + 812, c[2], b[1] - b[0] + 1)


def search_pill(im, ylo=10, yhi=76, xhi=1536):
    c = widest_cols(im, (0x23, 0x24, 0x25), ylo, yhi, 0, xhi, minw=200)
    if not c:
        return None
    b = best_band(im, (0x23, 0x24, 0x25), ylo, yhi, c[0], c[1] + 1, minw=200)
    if not b:
        return None
    return (c[0], c[1], b[0] + ylo, b[1] + ylo, c[2], b[1] - b[0] + 1)


def sidebar_rule(im):
    """The sidebar's right rule: the tallest contiguous band in x 250..290."""
    sub = im[80:840, 250:290]
    m = np.abs(sub - np.array([0x2B, 0x2C, 0x2E])).max(axis=2) <= 4
    counts = m.sum(axis=0)
    best, bi = -1, None
    i = 0
    while i < len(counts):
        if counts[i] > 0:
            j = i
            while j + 1 < len(counts) and counts[j + 1] > 0:
                j += 1
            if counts[i:j + 1].sum() > best:
                best, bi = int(counts[i:j + 1].sum()), (i + 250, j + 250)
            i = j + 1
        else:
            i += 1
    if bi is None:
        return None
    x0, x1 = bi
    b = best_band(im, (0x2B, 0x2C, 0x2E), 80, 840, x0, x1 + 1, minw=1)
    if not b:
        return (x0, x1, None, None, x1 - x0 + 1, None)
    return (x0, x1, b[0] + 80, b[1] + 80, x1 - x0 + 1, b[1] - b[0] + 1)


def cal_switcher(im):
    """The calendar's switcher track: the --surface-2 panel in the topbar."""
    c = widest_cols(im, (0x23, 0x24, 0x25), 12, 70, 900, 1536, minw=200)
    if not c:
        return None
    b = best_band(im, (0x23, 0x24, 0x25), 12, 70, c[0], c[1] + 1, minw=200)
    if not b:
        return None
    return (c[0], c[1], b[0] + 12, b[1] + 12, c[2], b[1] - b[0] + 1)


def fmt(b):
    if b is None:
        return "     -- absent --"
    if b[2] is None:
        return "x %d..%d (w%d), no band" % (b[0], b[1], b[4])
    return "%4d,%-4d %3d,%-4d (%3dx%-3d)" % (b[0], b[1], b[2], b[3], b[4], b[5])


FRAMES = [
    ("notes  unlock-board   ", "n/unlock-board.png", "w/unlock-board.png"),
    ("notes  view all       ", "n/view-all.png", "w/view-all.png"),
    ("notes  view pinned    ", "n/view-pinned.png", "w/view-pinned.png"),
    ("notes  card hover     ", "n/card-hover.png", "w/card-hover.png"),
    ("notes  sidebar toggled", "n/sidebar-toggled.png", "w/sidebar-toggled.png"),
    ("notes  compact 900px  ", "n/compact-900.png", "w/compact-900.png"),
    ("notes  editor open    ", "n/editor-open.png", "w/editor-open.png"),
    ("notes  search focus   ", "n/search-focus.png", "w/search-focus.png"),
    ("notes  colour popover ", "n/colorpop.png", "w/colorpop.png"),
    ("notes  copy flash     ", "n/copy-flash.png", "w/copy-flash.png"),
    ("cal   month           ", "n/cal-10-month.png", "w/cal-10-month.png"),
    ("cal   day             ", "n/cal-11-day.png", "w/cal-11-day.png"),
    ("cal   week            ", "n/cal-12-week.png", "w/cal-12-week.png"),
    ("cal   year            ", "n/cal-13-year.png", "w/cal-13-year.png"),
    ("cal   today           ", "n/cal-40-today.png", "w/cal-40-today.png"),
]

EL = [("topbar rule   ", topbar_rule), ("search pill   ", search_pill),
      ("sidebar rule  ", sidebar_rule), ("statusbar rule", statusbar_rule)]

print("=" * 100)
print("POSITIONAL GEOMETRY v2 - contiguous bands, device px, tolerance +-%d" % TOL)
print("=" * 100)
print("%-24s %-14s %-24s %-24s %s" % ("frame", "element", "native", "web",
                                      "dx dy dw dh"))
bad = 0
for label, nrel, wrel in FRAMES:
    ni, wi = load(nrel), load(wrel)
    for ename, fn in EL:
        nb, wb = fn(ni), fn(wi)
        if nb is None or wb is None or nb[2] is None or wb[2] is None:
            print("%-24s %-14s %-24s %-24s %s" % (label, ename, fmt(nb), fmt(wb),
                                                  "absent on one side"))
            continue
        dx, dy = nb[0] - wb[0], nb[2] - wb[2]
        dw, dh = nb[4] - wb[4], nb[5] - wb[5]
        isbad = abs(dx) > TOL or abs(dy) > TOL or abs(dw) > TOL or abs(dh) > TOL
        if isbad:
            bad += 1
        print("%-24s %-14s %-24s %-24s %+d %+d %+d %+d%s"
              % (label, ename, fmt(nb), fmt(wb), dx, dy, dw, dh,
                 "  <== MOVED" if isbad else ""))
    # calendar-only element
    if label.startswith("cal"):
        nb, wb = cal_switcher(ni), cal_switcher(wi)
        if nb and wb:
            dx, dy = nb[0] - wb[0], nb[2] - wb[2]
            dw, dh = nb[4] - wb[4], nb[5] - wb[5]
            isbad = abs(dx) > TOL or abs(dy) > TOL or abs(dw) > TOL or abs(dh) > TOL
            if isbad:
                bad += 1
            print("%-24s %-14s %-24s %-24s %+d %+d %+d %+d%s"
                  % (label, "switcher track", fmt(nb), fmt(wb), dx, dy, dw, dh,
                     "  <== MOVED" if isbad else ""))
print("-" * 100)
print("elements moved beyond +-%d device px: %d" % (TOL, bad))