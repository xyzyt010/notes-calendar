"""tmp_classify.py - what ARE the remaining differing pixels on the notes board?

The notes login/views/card-hover frames have shown almost no >12-threshold
movement across three rounds of fixes.  The question is whether what is left is
(a) sub-pixel text antialiasing - the software rasteriser placing a glyph edge a
fraction off Chrome's, in which case nothing in the app can close it, or
(b) real colour/geometry differences that a fix could.

The test is decisive per pixel: for each differing pixel, look for the native's
exact colour inside a 2px-dilated neighbourhood in the WEB frame.  Found -> the
same ink exists locally, so the difference is WHERE it was drawn (antialiasing).
Not found -> a colour the web never paints there (a real difference).
"""
import os
from collections import Counter

import numpy as np
from PIL import Image

D = os.path.join(os.environ["TEMP"], "fr4", "frames4")
NAT = os.path.join(D, "n", "view-all.png")
WEB = os.path.join(D, "w", "view-all.png")
R = 2          # search radius, device px
THRESH = 12

a = np.asarray(Image.open(NAT).convert("RGB")).astype(int)
b = np.asarray(Image.open(WEB).convert("RGB")).astype(int)
h = min(a.shape[0], b.shape[0])
w = min(a.shape[1], b.shape[1])
a, b = a[:h, :w], b[:h, :w]

m = np.abs(a - b).max(axis=2) > THRESH
ys, xs = np.nonzero(m)
print("=" * 88)
print("notes board (all notes): %d differing px (%.3f%%)" % (m.sum(), 100.0 * m.sum() / (h * w)))

# For each differing pixel, does the native colour appear within R of the same
# spot in the web frame?
shift = unfixable = 0
resid_colours = Counter()
for y, x in zip(ys.tolist(), xs.tolist()):
    y0, y1 = max(0, y - R), min(h, y + R + 1)
    x0, x1 = max(0, x - R), min(w, x + R + 1)
    patch = b[y0:y1, x0:x1].reshape(-1, 3)
    nat_col = a[y, x]
    if (np.abs(patch - nat_col).max(axis=1) <= 3).any():
        shift += 1
    else:
        unfixable += 1
        resid_colours[tuple(nat_col)] += 1

print("=" * 88)
print("CLASSIFICATION")
print("  same ink, drawn a few px away  (sub-pixel antialiasing) : %6d px  (%.1f%%)"
      % (shift, 100.0 * shift / m.sum()))
print("  a colour the web does not paint there (real difference) : %6d px  (%.1f%%)"
      % (unfixable, 100.0 * unfixable / m.sum()))
print()
print("The distinct native colours in the 'real difference' set, by pixel count:")
for col, n in resid_colours.most_common(14):
    print("   #%02x%02x%02x  x%d" % (col[0], col[1], col[2], n))