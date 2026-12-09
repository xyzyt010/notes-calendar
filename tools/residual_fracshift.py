"""tmp_fracshift.py - is the residual a FRACTIONAL offset?

gcmp searches integer shifts and reports dx=0 dy=0, so a sub-pixel misalignment is
invisible to it.  If the native's rules and glyph edges sit a constant fraction of
a device pixel off Chrome's, resampling the web frame by that fraction should
collapse the difference - which would say the fix is a layout-origin offset, not
a colour change.  Sweep fractions and report the mean for each.
"""
import os

import numpy as np
from PIL import Image

D = os.path.join(os.environ["TEMP"], "fr4", "frames4")
a = np.asarray(Image.open(os.path.join(D, "n", "view-all.png")).convert("RGB")).astype(int)
b0 = np.asarray(Image.open(os.path.join(D, "w", "view-all.png")).convert("RGB")).astype(int)
h = min(a.shape[0], b0.shape[0])
w = min(a.shape[1], b0.shape[1])
a, b0 = a[:h, :w], b0[:h, :w]


def score(b):
    d = np.abs(a - b)
    return float(d.mean()), float((d.max(axis=2) > 12).mean() * 100.0)


print("=" * 84)
print("notes board (all notes) - mean / %%px>12 as the WEB frame is sub-pixel shifted")
print("=" * 84)
print("  %-22s %8s %10s" % ("web shifted by", "mean", "%px>12"))
for fx, fy in ((0.0, 0.0), (0.5, 0.0), (-0.5, 0.0), (0.0, 0.5), (0.0, -0.5),
               (0.5, 0.5), (0.25, 0.0), (0.25, 0.25), (0.75, 0.25)):
    img = Image.fromarray(b0.astype("uint8"))
    # a positive fx moves the web frame right, i.e. the opposite of the native's
    # offset; PIL's transform with a negative tx moves content right
    img = img.transform((w, h), Image.AFFINE, (1, 0, -fx, 0, 1, -fy),
                        resample=Image.BILINEAR, fillcolor=(19, 19, 20))
    m, p = score(np.asarray(img).astype(int))
    print("  (%+.2f, %+.2f) device px %8.3f %9.3f%%" % (fx, fy, m, p))