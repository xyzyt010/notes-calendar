"""tmp_aacal.py - is the CALENDAR residual antialiasing too?

The notes app's residual turned out to contain no genuinely different colour at
all.  The calendar's residual is larger (year 3.578, week-day-col 2.515), so run
the same test there: if the calendar still has pixels far from anything the web
paints, those are real differences and a fix could target them.
"""
import os

import numpy as np
from PIL import Image

D = os.path.join(os.environ["TEMP"], "fr4", "frames4")
R = 2

P = [
    ("login gate      ", "n/cal-00-login-gate.png", "w/cal-00-login-gate.png"),
    ("month           ", "n/cal-10-month.png", "w/cal-10-month.png"),
    ("day             ", "n/cal-11-day.png", "w/cal-11-day.png"),
    ("week            ", "n/cal-12-week.png", "w/cal-12-week.png"),
    ("year            ", "n/cal-13-year.png", "w/cal-13-year.png"),
    ("create dialog   ", "n/cal-20-modal.png", "w/cal-20-modal.png"),
    ("sidebar collapsed", "n/cal-30-sidebar-toggled.png", "w/cal-30-sidebar-toggled.png"),
    ("today           ", "n/cal-40-today.png", "w/cal-40-today.png"),
    ("today-btn hover ", "n/hov-today-btn.png", "w/hov-today-btn.png"),
    ("create-btn hover", "n/hov-create-btn.png", "w/hov-create-btn.png"),
    ("week-day hover  ", "n/hov-week-day-col.png", "w/hov-week-day-col.png"),
]

print("=" * 100)
print("IS THE CALENDAR RESIDUAL ANTIALIASING?")
print("=" * 100)
print("%-18s %10s %8s %12s %10s" % ("frame", ">12 px", "AA-shift",
                                    "local-colour", "max dist"))
tot = aa = loc = 0
far = []
for label, np_, wp in P:
    a = np.asarray(Image.open(os.path.join(D, np_)).convert("RGB")).astype(int)
    b = np.asarray(Image.open(os.path.join(D, wp)).convert("RGB")).astype(int)
    h = min(a.shape[0], b.shape[0])
    w = min(a.shape[1], b.shape[1])
    a, b = a[:h, :w], b[:h, :w]
    m = np.abs(a - b).max(axis=2) > 12
    ys, xs = np.nonzero(m)
    web_cols = np.unique(b.reshape(-1, 3), axis=0)
    n_aa = n_loc = 0
    maxd = 0
    for y, x in zip(ys.tolist(), xs.tolist()):
        y0, y1 = max(0, y - R), min(h, y + R + 1)
        x0, x1 = max(0, x - R), min(w, x + R + 1)
        if (np.abs(b[y0:y1, x0:x1].reshape(-1, 3) - a[y, x]).max(axis=1) <= 3).any():
            n_aa += 1
        else:
            n_loc += 1
            d = int(np.abs(web_cols - a[y, x]).max(axis=1).min())
            if d > maxd:
                maxd = d
            if d > 40:
                far.append((label, d, tuple(int(v) for v in a[y, x]),
                            tuple(int(v) for v in web_cols[
                                int(np.argmin(np.abs(web_cols - a[y, x]).max(axis=1)))]),
                            x, y))
    tot += len(ys)
    aa += n_aa
    loc += n_loc
    print("%-18s %10d %8d %12d %10d" % (label, len(ys), n_aa, n_loc, maxd))
print("-" * 100)
print("%-18s %10d %8d %12d" % ("TOTAL, calendar", tot, aa, loc))
print()
if far:
    print("pixels more than 40 from anything the web paints (real differences):")
    seen = {}
    for label, d, col, near, x, y in far:
        seen.setdefault((label, col), [0, d, near, x, y])
        seen[(label, col)][0] += 1
    for (label, col), (n, d, near, x, y) in sorted(seen.items(),
                                                   key=lambda kv: -kv[1][0])[:12]:
        print("   %-16s native #%02x%02x%02x x%-4d nearest web #%02x%02x%02x (%d away)"
              % (label, col[0], col[1], col[2], n, near[0], near[1], near[2], d))
else:
    print("=> the calendar's residual is also entirely antialiasing: no pixel is")
    print("   more than 40/255 from a colour the web paints in the same frame.")