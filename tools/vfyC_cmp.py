#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

"""vfyC_cmp.py - the native calendar vs the deployed web calendar, all frames.

Usage:
    vfyC_cmp.py [--native ROUND] [--web ROUND] [--dir /tmp/keep-shot]

Both rounds MUST be from the same session: the web calendar's "today" cell and
the notes' date label roll over at midnight, so a pair captured across midnight
is not a pair at all (a Dec-8 reference against a Dec-9 capture cost the month
view 3.23 vs 2.86 in v1.1.53).

The rounds are arguments, not constants, because a hardcoded round number is
exactly how a fresh capture gets compared against the previous round's
reference and every number downstream of it becomes fiction.
"""
import argparse
import glob
import os
import subprocess
import sys

P = argparse.ArgumentParser()
P.add_argument("--native", default="286")
P.add_argument("--web", default="273")
P.add_argument("--dir", default="/tmp/keep-shot")
P.add_argument("--cmp", default="/tmp/gcmp.py")
A = P.parse_args()

N = f"{A.dir}/vfyC-native-r{A.native}"
W = f"{A.dir}/vfyC-web-r{A.web}"

if not os.path.isdir(N):
    sys.exit(f"native round dir missing: {N}")
if not os.path.isdir(W):
    sys.exit(f"web round dir missing: {W}")

# The frame set is whatever the two rounds actually share, so adding a frame to
# the harness needs no edit here.  Fixed order anyway, so runs diff cleanly.
ORDER = [
    "00-login-gate", "10-month", "11-day", "12-week", "13-year", "14-year-next",
    "20-modal", "21-modal-open", "30-sidebar-toggled", "40-today",
]
names = sorted({os.path.basename(p) for p in glob.glob(f"{N}/*.png")} &
               {os.path.basename(p) for p in glob.glob(f"{W}/*.png")})
names.sort(key=lambda s: (ORDER.index(s) if s in ORDER else 99, s))

if not names:
    sys.exit("no shared frames - the two rounds captured different things")

print(f"native r{A.native} vs web r{A.web} - {len(names)} shared frames")
for n in names:
    label = n[:-4]
    r = subprocess.run([sys.executable, A.cmp, f"{N}/{n}", f"{W}/{n}", label],
                       capture_output=True, text=True)
    for line in r.stdout.strip().splitlines():
        print("  " + line)
    if r.returncode != 0:
        print(f"  {label} ERR {r.stderr.strip()[-160:]}")
print("VFYK_CMP_DONE")