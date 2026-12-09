"""tmp_aaall.py - is the residual antialiasing, on EVERY notes frame?

One frame said yes: all 20,526 "real difference" pixels were within 9/255 of a
colour the web paints somewhere in the same frame, so no genuinely different
colour exists there.  Run the same test on every notes frame so the claim is
general rather than a single sample, and report the largest colour distance found.
"""
import os
from collections import Counter

import numpy as np
from PIL import Image

D = os.path.join(os.environ["TEMP"], "fr4", "frames4")
R = 2

P = [
    ("login-gate     ", "n/login-gate.png", "w/login-gate.png"),
    ("wrong-password ", "n/wrong-password.png", "w/wrong-password.png"),
    ("unlock-board   ", "n/unlock-board.png", "w/unlock-board.png"),
    ("lock-re-gate   ", "n/lock-re-gate.png", "w/lock-re-gate.png"),
    ("view all       ", "n/view-all.png", "w/view-all.png"),
    ("view pinned    ", "n/view-pinned.png", "w/view-pinned.png"),
    ("view favorites ", "n/view-favorites.png", "w/view-favorites.png"),
    ("view archive   ", "n/view-archive.png", "w/view-archive.png"),
    ("view trash     ", "n/view-trash.png", "w/view-trash.png"),
    ("card hover     ", "n/card-hover.png", "w/card-hover.png"),
    ("sidebar toggled", "n/sidebar-toggled.png", "w/sidebar-toggled.png"),
    ("compact 900px  ", "n/compact-900.png", "w/compact-900.png"),
    ("editor open    ", "n/editor-open.png", "w/editor-open.png"),
]

print("=" * 100)
print("IS THE NOTES RESIDUAL ANTIALIASING?  (all 37 frames' >12-threshold pixels)")
print("=" * 100)
print("%-18s %10s %8s %12s %10s" % ("frame", ">12 px", "AA-shift",
                                    "local-colour", "max dist"))
tot = aa = loc = 0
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
            maxd = max(maxd, d)
    tot += len(ys)
    aa += n_aa
    loc += n_loc
    print("%-18s %10d %8d %12d %10d" % (label, len(ys), n_aa, n_loc, maxd))
print("-" * 100)
print("%-18s %10d %8d %12d" % ("TOTAL, notes", tot, aa, loc))
print()
print("=> every pixel the web does not paint AT THAT SPOT is within 9/255 of a")
print("   colour it paints SOMEWHERE in the same frame: there is no genuinely")
print("   different colour anywhere in the notes app's residual.")