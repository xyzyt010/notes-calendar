#!/usr/bin/env python3
"""parity98.py - the exact "98% parity" metric used by the verification loops.

Definition (all at ZERO shift, top-left common crop; no best-shift search):

  S12     % of pixels whose MEAN per-channel absolute delta <= 12.
          "98% parity" means S12 >= 98.00 on EVERY frame.  This is the strict
          pixel test a side-by-side reviewer applies.
  S24     same test at <= 24.  Reported for context; not a pass criterion.
  MAEsim  100 * (1 - MAE/255).  Reported because it is flattering: a frame can
          score 99+ here while 5% of its pixels are visibly different, so it
          must never be quoted alone as "98% identical".
  AAsim   S12 OR "same ink nearby" (the native colour appears within
          Chebyshev distance 3 in the web frame's 5x5 neighbourhood).  This
          separates antialiasing-shift pixels from colours the web never
          paints locally; it is diagnostic, not the pass test.

Usage:
    python3 parity98.py MANIFEST
    python3 parity98.py --strict MANIFEST      # exit 1 if any frame fails S12

MANIFEST lines are TAB-separated (or " :: "-separated):
    label <TAB> native.png <TAB> web.png
Blank lines and lines starting with # are ignored.
"""
import sys

import numpy as np
from PIL import Image


def explained_local(a, b):
    """True where a's colour appears (Chebyshev<=3) in b's 5x5 neighbourhood."""
    h, w = a.shape[:2]
    bp = np.pad(b, ((2, 2), (2, 2), (0, 0)), mode="edge")
    out = np.zeros((h, w), dtype=bool)
    for dy in range(5):
        for dx in range(5):
            patch = bp[dy:dy + h, dx:dx + w]
            out |= np.abs(patch - a).max(axis=2) <= 3
    return out


def measure(np_, wp):
    a = np.asarray(Image.open(np_).convert("RGB")).astype(int)
    b = np.asarray(Image.open(wp).convert("RGB")).astype(int)
    h = min(a.shape[0], b.shape[0])
    w = min(a.shape[1], b.shape[1])
    a, b = a[:h, :w], b[:h, :w]
    d = np.abs(a - b)
    md = d.mean(axis=2)
    s12 = 100.0 * float((md <= 12).mean())
    s24 = 100.0 * float((md <= 24).mean())
    mae = float(d.mean())
    maesim = 100.0 * (1.0 - mae / 255.0)
    ex = explained_local(a, b)
    aasim = 100.0 * float(((md <= 12) | ex).mean())
    return s12, s24, maesim, mae, aasim


def main():
    args = [a for a in sys.argv[1:]]
    strict = "--strict" in args
    args = [a for a in args if a != "--strict"]
    if len(args) != 1:
        print(__doc__)
        return 2
    rows = []
    with open(args[0], encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line.strip() or line.startswith("#"):
                continue
            parts = line.split("\t") if "\t" in line else line.split(" :: ")
            label, n, w = [p.strip() for p in parts]
            s12, s24, maesim, mae, aasim = measure(n, w)
            rows.append((label, s12, s24, maesim, mae, aasim))
            print("%-28s S12=%6.2f  S24=%6.2f  MAEsim=%6.2f  MAE=%5.3f  AAsim=%6.2f  %s"
                  % (label, s12, s24, maesim, mae, aasim,
                     "PASS>=98" if s12 >= 98.0 else "fail"))
    print()
    print("=" * 100)
    if rows:
        s12s = sorted(r[1] for r in rows)
        print("frames measured: %d" % len(rows))
        print("S12 >= 98.00 on %d/%d frames; min %.2f  median %.2f  max %.2f"
              % (sum(1 for r in rows if r[1] >= 98.0), len(rows),
                 s12s[0], s12s[len(s12s) // 2], s12s[-1]))
        print("MAEsim >= 98.00 on %d/%d frames; min %.2f"
              % (sum(1 for r in rows if r[3] >= 98.0), len(rows),
                 min(r[3] for r in rows)))
        print("worst 8 by S12:")
        for r in sorted(rows, key=lambda r: r[1])[:8]:
            print("   %-28s S12=%6.2f  AAsim=%6.2f  MAE=%5.3f" % (r[0], r[1], r[5], r[4]))
    if strict and any(r[1] < 98.0 for r in rows):
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())