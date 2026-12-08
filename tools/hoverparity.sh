#!/bin/bash
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

# hoverparity.sh <round> — the full hover/focus parity loop: the web with each
# control really hovered/focused (correct CSS coordinates, focus emulation on)
# against the native's matching frames.
set -u
R="${1:-1}"
OUT=/home/hs01/verG
echo "===== hover/focus parity round $R ====="
echo ""
echo "--- web side"
bash /tmp/hoverround3.sh "$R" 2>&1 | grep -E "hovering|focused"
echo ""
echo "--- native side"
bash /tmp/hovertest2.sh "$R" parity-pass 2>&1 | grep -v -i xkbcommon | grep -E "board up|HOVERTEST2"
echo ""
echo "--- comparisons (canonical comparer)"
W=/tmp/keep-shot/webhover-r$R
N=/tmp/keep-shot/hover2-r$R
cmp() { python3 /tmp/gcmp.py "$2" "$3" "$1" 2>/dev/null; }
cmp "resting board      " "$N/10-rest.png"            /tmp/keep-shot/webcap-r91/web-board-drift.png
cmp "card hover         " "$N/20-card-hover.png"      "$W/web-hover-card.png"
cmp "hamburger hover    " "$N/21-hamburger-hover.png" "$W/web-hover-menu.png"
cmp "sidebar row hover  " "$N/22-sidebar-hover.png"   "$W/web-hover-side3.png"
cmp "new-note hover     " "$N/23-newbtn-hover.png"    "$W/web-hover-new.png"
cmp "search focus       " "$N/24-search-focus.png"    "$W/web-focus-search.png"
cmp "editor open        " "$N/30-editor.png"          /tmp/keep-shot/vfy-webeditor-r1/10-editor.png
echo ""
echo "--- hashes"
md5sum "$N"/*.png 2>/dev/null
echo "HOVERPARITY_R${R}_DONE"
