#!/usr/bin/env python3
"""vfyK_extra.py — the states the verification loop never covered, compared."""
import subprocess
import sys

D = "/tmp/keep-shot/vfyK-native-r250"
W = "/tmp/keep-shot/vfyK-web-k-r240"
E = "/tmp/keep-shot/vfy-webeditor-r1"
PAIRS = [
    ("editor-open    ", f"{D}/60-editor-open.png", f"{E}/10-editor.png"),
    ("head-pin-hover ", f"{D}/61-head-pin-hover.png", f"{W}/head-pin-hover.png"),
    ("head-fav-hover ", f"{D}/62-head-fav-hover.png", f"{W}/head-fav-hover.png"),
    ("head-archive   ", f"{D}/63-head-archive-hover.png", f"{W}/head-archive-hover.png"),
    ("head-color     ", f"{D}/64-head-color-hover.png", f"{W}/head-color-hover.png"),
    ("head-copy      ", f"{D}/65-head-copy-hover.png", f"{W}/head-copy-hover.png"),
    ("head-trash     ", f"{D}/66-head-trash-hover.png", f"{W}/head-trash-hover.png"),
    ("colorpop       ", f"{D}/70-colorpop.png", f"{W}/colorpop.png"),
    ("swatch-hover   ", f"{D}/71-swatch-hover.png", f"{W}/swatch-hover.png"),
    ("copy-flash     ", f"{D}/72-copy-flash.png", f"{W}/copy-flash.png"),
    ("search-hit     ", f"{D}/80-search-hit.png", f"{W}/search-hit.png"),
    ("search-none    ", f"{D}/81-search-none.png", f"{W}/search-none.png"),
]

for label, na, nb in PAIRS:
    r = subprocess.run([sys.executable, "/tmp/gcmp.py", na, nb, label.strip()],
                       capture_output=True, text=True)
    for line in r.stdout.strip().splitlines():
        print("  " + line)
    if r.returncode != 0:
        print(f"  {label} ERR {r.stderr.strip()[-160:]}")
print("VFYK_EXTRA_DONE")