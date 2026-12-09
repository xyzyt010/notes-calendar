#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with powershell tools/sync-harness.ps1

"""notes12cmp.py --native ROUND --web ROUND - the 12 previously-uncaptured notes
states against the deployed app's own references.

The native half is tools/notes12states.sh; the web half is tools/verK_webcap.py,
which has captured these frames all along.  Both halves must come from the same
session, because the notes' date label rolls over at midnight.
"""
import argparse
import subprocess
import sys

P = argparse.ArgumentParser()
P.add_argument("--native", default="1")
P.add_argument("--web", default="322")
A = P.parse_args()

N = f"/tmp/keep-shot/notes12-r{A.native}"
W = f"/tmp/keep-shot/verK-web-r{A.web}"

PAIRS = [
    ("search-focus  ", f"{N}/10-search-focus.png", f"{W}/web-focus-search.png"),
    ("search-hit    ", f"{N}/11-search-hit.png", f"{W}/web-search-hit.png"),
    ("search-none   ", f"{N}/12-search-none.png", f"{W}/web-search-none.png"),
    ("editor-open   ", f"{N}/20-editor-open.png", f"{W}/web-editor.png"),
    ("head-pin-hover", f"{N}/30-head-pinBtn-hover.png", f"{W}/web-head-pinBtn-hover.png"),
    ("head-fav-hover", f"{N}/30-head-favBtn-hover.png", f"{W}/web-head-favBtn-hover.png"),
    ("head-arch-hov ", f"{N}/30-head-archiveBtn-hover.png", f"{W}/web-head-archiveBtn-hover.png"),
    ("head-color-hov", f"{N}/30-head-colorBtn-hover.png", f"{W}/web-head-colorBtn-hover.png"),
    ("head-copy-hov ", f"{N}/30-head-copyBtn-hover.png", f"{W}/web-head-copyBtn-hover.png"),
    ("head-trash-hov", f"{N}/30-head-trashBtn-hover.png", f"{W}/web-head-trashBtn-hover.png"),
    ("colorpop      ", f"{N}/40-colorpop.png", f"{W}/web-colorpop.png"),
    ("swatch-hover  ", f"{N}/50-swatch-hover.png", f"{W}/web-swatch-hover.png"),
    ("copy-flash    ", f"{N}/60-copy-flash.png", f"{W}/web-copy-flash.png"),
]

print(f"native r{A.native} vs web r{A.web} - {len(PAIRS)} states")
for label, na, nb in PAIRS:
    r = subprocess.run([sys.executable, "/tmp/gcmp.py", na, nb, label.strip()],
                       capture_output=True, text=True)
    for line in r.stdout.strip().splitlines():
        print("  " + line)
    if r.returncode != 0:
        print(f"  {label} ERR {r.stderr.strip()[-160:]}")
print("NOTES12CMP_DONE")