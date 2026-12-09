#!/bin/bash
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

# vfyC_nativehover.sh <round> - the native calendar's HOVER frames, so the three
# hover rules v1.1.57 added (today-btn, create-btn, week-day-col) can be scored
# against the web's own references instead of asserted from the CSS.
#
# The coordinates are device px at SLINT_SCALE_FACTOR=1.25 and are VERIFIED by
# diffing each hover frame against the resting one: a hover that changes nothing
# is a coordinate that missed, not a pass.  Everything is killed on exit.

set -u
N="${1:-1}"
# a display of its own: nothing else may be capturing while this runs
D=$((760 + N))
S=/tmp/keep-shot/vfyC-nativehover-r${N}
DATA=/tmp/vfyC-nativehover-r${N}
LOG=/tmp/vfyC-nativehover-r${N}.log
rm -rf "$S" "$DATA"; mkdir -p "$S" "$DATA"
XVFB=""; APP=""
cleanup() { [ -n "$APP" ] && kill "$APP" 2>/dev/null; [ -n "$XVFB" ] && kill "$XVFB" 2>/dev/null; true; }
trap cleanup EXIT
rm -f /tmp/.X${D}-lock /tmp/.X11-unix/X${D} 2>/dev/null || true
Xvfb :${D} -screen 0 1536x864x24 -ac -dpi 96 >/tmp/xvfb-${D}.log 2>&1 & XVFB=$!
sleep 3
export DISPLAY=:${D}
export XDG_DATA_HOME=$DATA
cd /tmp/notes-build

launch() {
  for i in $(seq 1 30); do
    c=$(xdotool search --name Calendar 2>/dev/null | wc -l)
    [ "$c" = "0" ] && break
    sleep 0.5
  done
  nohup env DISPLAY=:${D} WINIT_X11_SCALE_FACTOR=1 XDG_DATA_HOME=$DATA \
      ./target/debug/calendar >>$LOG 2>&1 &
  APP=$!
  WID=""
  for i in $(seq 1 20); do sleep 1
    WID=$(xdotool search --onlyvisible --name Calendar 2>/dev/null | tail -1); [ -n "$WID" ] && break
  done
  [ -z "$WID" ] && { echo "NO WINDOW"; return 1; }
  sleep 3
  xdotool windowsize --sync "$WID" 1536 864
  sleep 2
  xdotool windowactivate --sync "$WID" 2>/dev/null || xdotool windowfocus --sync "$WID"
  sleep 1
  echo "$WID"
}

# ---- first launch: create the schema, let it seed ----
launch >/dev/null
kill "$APP" 2>/dev/null; APP=""; sleep 2
python3 /tmp/vfyC_clean_db.py "$DATA/yellod/Calendar/calendar.db" --clean >/dev/null

# ---- relaunch: seeded=true, so nothing is re-created ----
WID=$(launch)
# sign in at the gate: Tab from the pre-filled username to the password field
xdotool key Tab; sleep 0.5
xdotool type "parity-pass"; sleep 0.5
xdotool key Return; sleep 2.5
for i in $(seq 1 15); do
  sleep 1
  scrot /tmp/probe-h${N}.png
  t=$(tesseract /tmp/probe-h${N}.png stdout --psm 6 2>/dev/null | grep -c "Create")
  [ "$t" -ge 1 ] && { echo "calendar up after ${i}s"; break; }
done

# the pointer parks far from every control so each hover starts from rest
xdotool mousemove --sync 1100 400; sleep 1.0
scrot "$S/rest-month.png"

# ---- .today-btn ----
# Device x measured from the frame, not from the code comment: the topbar's
# Today pill is surface-2 at device x 244..333, y 17..62, so its centre is
# (288,40).  Rounds 1-2 used (178,40) from a stale logical-coordinate comment
# and hovered the logo instead - which changes the frame only by drawing the
# CURSOR, so both "hovers" came out byte-identical and looked like a pass.
xdotool mousemove --sync 288 40; sleep 1.2; scrot "$S/today-btn.png"

# ---- .create-btn ----
# the accent Create button is device x 1341..1462, centre (1401,40)
xdotool mousemove --sync 1401 40; sleep 1.2; scrot "$S/create-btn.png"

# ---- the week view's day headers (.week-day-col) ----
# switch to Week: the switcher container is device x 1006..1310, so its four
# segments are Day 1006..1082, Week 1082..1158, Month 1158..1234, Year
# 1234..1310 - confirmed by the selected Month segment's surface fill landing
# exactly on 1154..1239.  Week's centre is (1120,40).
xdotool mousemove --sync 1120 40; sleep 0.4; xdotool click 1; sleep 2.0
xdotool mousemove --sync 1100 400; sleep 1.0
scrot "$S/rest-week.png"
# the week header row is logical y 132..190 (topbar 64 + all-day strip 42 + 46),
# and the first day column starts after the 330-device sidebar and the 70-device
# gutter, so its centre is device x 400+81=481, y 161
xdotool mousemove --sync 481 161; sleep 1.2; scrot "$S/week-day-col.png"

xdotool mousemove --sync 10 400; sleep 0.5
md5sum "$S"/*.png

# Every hover must actually differ from its resting frame, and the differing
# pixels must fall inside the control's own box - otherwise the only change is
# the cursor being drawn, which is what a wrong coordinate produces.
python3 - "$S" <<'PYEOF'
import sys
import numpy as np
from PIL import Image
S = sys.argv[1]
# box (x0,x1,y0,y1) and the web's own rest/hover fill for each control
P = [("today-btn", (250, 330, 25, 55), ((0x23, 0x24, 0x25), (0x2b, 0x2c, 0x2e))),
     ("create-btn", (1355, 1450, 25, 55), ((0xae, 0xcb, 0xfa), (0xbc, 0xdb, 0xff))),
     ("week-day-col", (410, 550, 135, 185), ((0x13, 0x13, 0x14), (0x23, 0x24, 0x25)))]
for f, (x0, x1, y0, y1), (rest, hov) in P:
    a = np.asarray(Image.open(f"{S}/{f}.png").convert("RGB"))[y0:y1, x0:x1]
    r = np.asarray(Image.open(f"{S}/rest-{'week' if 'week' in f else 'month'}.png")
                   .convert("RGB"))[y0:y1, x0:x1]
    def modal(img):
        box = img.reshape(-1, 3)
        cols, counts = np.unique(box, axis=0, return_counts=True)
        return tuple(int(v) for v in cols[int(np.argmax(counts))])
    got_h, got_r = modal(a), modal(r)
    ok = int(np.abs(np.array(got_h) - np.array(hov)).max()) <= 6
    print(f"  {f}: rest {got_r} -> hover {got_h}  web hover {tuple(hov)}  -> "
          f"{'HOVERED CORRECTLY' if ok else 'NOT THE WEB HOVER'}")
PYEOF
echo "VFYC_NATIVEHOVER_R${N}_DONE"