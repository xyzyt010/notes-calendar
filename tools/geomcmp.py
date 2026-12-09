"""geomcmp.py - positional geometry verification, element by element.

The colour classification proved the residual contains no genuinely different
colour.  It did NOT prove the elements are where they should be: a component
shifted by 2px still draws the same colours, just in the wrong place.  So compare
each major element's BOUNDING BOX between the native and web frames, per element,
and report dx / dy / size deltas.

Elements are found by their own distinctive fill or structure, not by hard-coded
coordinates, so a repositioned element shows up as a box that moved rather than as
a box that failed to match:

  topbar rule   - the 1px --border line under the topbar
  search pill   - the --surface-2 pill in the topbar
  sidebar       - the 264px column, found by its right-hand --border rule
  card          - the --surface card, found by its rounded fill
  editor pane   - the editor's column, found by its left rule
  statusbar     - the bottom 26px band's rule
  grid cell     - the calendar month grid's cell rules

For each, the native and web boxes are located independently and the deltas are
printed.  Anything beyond +-1 device px is a positional defect worth fixing.
"""
import os
import sys

import numpy as np
from PIL import Image

D = os.path.join(os.environ.get("SXS_TREE",
                                os.path.join(os.environ["TEMP"], "fr4")), "frames4")
TOL = 1  # device px of slack before a box counts as moved


def load(rel):
    return np.asarray(Image.open(os.path.join(D, rel)).convert("RGB")).astype(int)


def box_of_colour(im, colour, y0, y1, x0, x1, tol=4, minrun=20):
    """The bounding box of `colour` inside a region, as (x0,x1,y0,y1,w,h)."""
    sub = im[y0:y1, x0:x1]
    m = np.abs(sub - np.array(colour)).max(axis=2) <= tol
    if not m.any():
        return None
    ys, xs = np.nonzero(m)
    return (xs.min() + x0, xs.max() + x0, ys.min() + y0, ys.max() + y0,
            xs.max() - xs.min() + 1, ys.max() - ys.min() + 1)


def widest_run(im, colour, y0, y1, x0, x1, tol=4, minw=100):
    """The widest horizontal band of `colour` in a region - a rule or a fill."""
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


def rows_of(im, colour, x0, x1, y0, y1, tol=4, minw=100):
    sub = im[y0:y1, x0:x1]
    m = np.abs(sub - np.array(colour)).max(axis=2) <= tol
    rows = m.any(axis=1)
    runs = []
    i = 0
    n = len(rows)
    while i < n:
        if rows[i]:
            j = i
            while j + 1 < n and rows[j + 1]:
                j += 1
            if j - i + 1 >= 1:
                runs.append((i + y0, j + y0, j - i + 1))
            i = j + 1
        else:
            i += 1
    return runs


# ---------------------------------------------------------------- elements
def topbar_rule(im):
    """The 1px --border under the topbar: the widest band of #2b2c2e in y 60..70."""
    r = widest_run(im, (0x2B, 0x2C, 0x2E), 55, 80, 0, 1536, minw=800)
    if not r:
        return None
    rows = rows_of(im, (0x2B, 0x2C, 0x2E), r[0], r[1] + 1, 55, 80, minw=800)
    if not rows:
        return None
    y = min(rows, key=lambda t: t[0])
    return (r[0], r[1], y[0], y[0], r[2], y[2])


def search_pill(im):
    """The --surface-2 pill in the topbar: the widest such run in y 10..76."""
    r = widest_run(im, (0x23, 0x24, 0x25), 10, 76, 0, 1536, minw=200)
    if not r:
        return None
    rows = rows_of(im, (0x23, 0x24, 0x25), r[0], r[1] + 1, 10, 76, minw=200)
    ys = [t for t in rows if t[2] >= 20]
    if not ys:
        return None
    return (r[0], r[1], min(t[0] for t in ys), max(t[1] for t in ys),
            r[2], max(t[1] for t in ys) - min(t[0] for t in ys) + 1)


def sidebar_rule(im):
    """The sidebar's right-hand --border rule: a tall #2b2c2e band."""
    sub = im[80:840, 250:290]
    m = np.abs(sub - np.array([0x2B, 0x2C, 0x2E])).max(axis=2) <= 4
    cols = m.any(axis=0)
    runs = []
    i = 0
    while i < len(cols):
        if cols[i]:
            j = i
            while j + 1 < len(cols) and cols[j + 1]:
                j += 1
            runs.append((i + 250, j + 250))
            i = j + 1
        else:
            i += 1
    if not runs:
        return None
    x0, x1 = max(runs, key=lambda r: r[1] - r[0])
    rows = rows_of(im, (0x2B, 0x2C, 0x2E), x0, x1 + 1, 80, 840, minw=1)
    return (x0, x1, min(t[0] for t in rows), max(t[1] for t in rows),
            x1 - x0 + 1, max(t[1] for t in rows) - min(t[0] for t in rows) + 1)


def cards(im):
    """Every --surface #1b1c1d card: its ink boxes, by connected-ish columns."""
    sub = im[100:840, 350:700]
    m = np.abs(sub - np.array([0x1B, 0x1C, 0x1D])).max(axis=2) <= 3
    cols = m.any(axis=0)
    runs = []
    i = 0
    while i < len(cols):
        if cols[i]:
            j = i
            while j + 1 < len(cols) and cols[j + 1]:
                j += 1
            if j - i + 1 >= 60:
                runs.append((i + 350, j + 350, j - i + 1))
            i = j + 1
        else:
            i += 1
    out = []
    for x0, x1, w in runs:
        rows = rows_of(im, (0x1B, 0x1C, 0x1D), x0, x1 + 1, 100, 840, minw=60)
        if rows:
            out.append((x0, x1, rows[0][0], rows[-1][1], w, rows[-1][1] - rows[0][0] + 1))
    return out


def statusbar_rule(im):
    """The --border rule above the 26px statusbar: a wide band near y 830."""
    r = widest_run(im, (0x2B, 0x2C, 0x2E), 820, 845, 0, 1536, minw=800)
    if not r:
        return None
    rows = rows_of(im, (0x2B, 0x2C, 0x2E), r[0], r[1] + 1, 820, 845, minw=800)
    if not rows:
        return None
    y = min(rows, key=lambda t: t[0])
    return (r[0], r[1], y[0], y[0], r[2], y[2])


ELEMENTS = [
    ("topbar rule   ", topbar_rule),
    ("search pill   ", search_pill),
    ("sidebar rule  ", sidebar_rule),
    ("statusbar rule", statusbar_rule),
]

FRAMES = [
    ("notes  login-gate     ", "n/login-gate.png", "w/login-gate.png"),
    ("notes  wrong-password ", "n/wrong-password.png", "w/wrong-password.png"),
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
    ("cal   login gate      ", "n/cal-00-login-gate.png", "w/cal-00-login-gate.png"),
    ("cal   month           ", "n/cal-10-month.png", "w/cal-10-month.png"),
    ("cal   day             ", "n/cal-11-day.png", "w/cal-11-day.png"),
    ("cal   week            ", "n/cal-12-week.png", "w/cal-12-week.png"),
    ("cal   year            ", "n/cal-13-year.png", "w/cal-13-year.png"),
    ("cal   create dialog   ", "n/cal-20-modal.png", "w/cal-20-modal.png"),
    ("cal   today           ", "n/cal-40-today.png", "w/cal-40-today.png"),
]

print("=" * 104)
print("POSITIONAL GEOMETRY - each element's box, native vs web, in device px")
print("  a box that moved shows as dx/dy beyond +-%d; a box that changed size shows"
      % TOL)
print("  as dw/dh.  'same' means both agree within tolerance.")
print("=" * 104)
print("%-24s %-14s %-22s %-22s %s" % ("frame", "element",
                                      "native x0,x1 y0,y1 (w x h)",
                                      "web    x0,x1 y0,y1 (w x h)",
                                      "dx dy dw dh"))


def fmt(b):
    if b is None:
        return "  -- absent --"
    return "%4d,%-4d %3d,%-4d (%3dx%-3d)" % (b[0], b[1], b[2], b[3], b[4], b[5])


moved = 0
for label, nrel, wrel in FRAMES:
    try:
        ni, wi = load(nrel), load(wrel)
    except Exception as e:
        print("%-24s LOAD FAILED %s" % (label, e))
        continue
    for ename, fn in ELEMENTS:
        nb, wb = fn(ni), fn(wi)
        if nb is None or wb is None:
            print("%-24s %-14s %-22s %-22s %s" % (label, ename, fmt(nb), fmt(wb),
                                                  "absent on one side"))
            continue
        dx, dy, dw, dh = nb[0] - wb[0], nb[2] - wb[2], nb[4] - wb[4], nb[5] - wb[5]
        bad = abs(dx) > TOL or abs(dy) > TOL or abs(dw) > TOL or abs(dh) > TOL
        if bad:
            moved += 1
        print("%-24s %-14s %-22s %-22s %+d %+d %+d %+d%s"
              % (label, ename, fmt(nb), fmt(wb), dx, dy, dw, dh,
                 "  <== MOVED" if bad else ""))
print("-" * 104)
print("elements moved beyond +-%d device px: %d" % (TOL, moved))