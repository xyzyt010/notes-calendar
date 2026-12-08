#!/usr/bin/env python3
"""vfyK_rename.py <dir> — repair the states3.sh capture filenames.

The `$([ ... ])` chain in states3.sh produced filenames with literal newlines
in them.  Rename them to a clean scheme and print the mapping.
"""
import os
import sys

NAMES = {
    "60": "60-editor-open",
    "61": "61-head-pin-hover",
    "62": "62-head-fav-hover",
    "63": "63-head-archive-hover",
    "64": "64-head-color-hover",
    "65": "65-head-copy-hover",
    "66": "66-head-trash-hover",
    "70": "70-colorpop",
    "71": "71-swatch-hover",
    "72": "72-copy-flash",
    "80": "80-search-hit",
    "81": "81-search-none",
    "90": "90-newnote",
}

d = sys.argv[1]
for f in sorted(os.listdir(d)):
    if not f.endswith(".png"):
        continue
    key = f[:2]
    if key in NAMES and f != NAMES[key] + ".png":
        dst = os.path.join(d, NAMES[key] + ".png")
        os.rename(os.path.join(d, f), dst)
        print(f"  {f!r} -> {NAMES[key]}.png")
    elif key in NAMES:
        print(f"  {f} already clean")
print("VFYK_RENAME_DONE")