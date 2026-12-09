#!/bin/bash
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

# notes12states.sh <round> - the native notes app's 12 previously-uncaptured
# STATES, so they can be scored against the web's own references.
#
# Until v1.1.58 these twelve frames existed on the web side only
# (verK_webcap.py captures them) and the native side had never captured them, so
# the only "verification" of them was a source audit.  This is the native half.
#
# The coordinates are DEVICE px at SLINT_SCALE_FACTOR=1.25 and every one of them
# is measured, not guessed:
#   search box    device (700,36)   - from tools/hovertest2.sh's working focus step
#   first card    device (430,168)  - from tools/hovertest2.sh's working card click
#   the six editor-head buttons, from the web's OWN getBoundingClientRect output
#                (verK_webcap.py "head rects", CSS px, x1.25 for device):
#     pinBtn     CSS (698,91.5)   -> device ( 872, 114)
#     favBtn     CSS (740,91.5)   -> device ( 925, 114)
#     archiveBtn CSS (782,91.5)   -> device ( 977, 114)
#     colorBtn   CSS (824,91.5)   -> device (1030, 114)
#     copyBtn    CSS (866,91.5)   -> device (1082, 114)
#     trashBtn   CSS (908,91.5)   -> device (1135, 114)
#   the colour popover's first swatch, CSS (815,126.5,20,28) -> device centre
#                (1031,176)
#
# Fresh Xvfb + fresh data dir; the seeded fixture and the app-lock config are
# written before the relaunch, exactly as verK_hoverrows.sh does it.
set -u
N="${1:-1}"
PW="${2:-parity-pass}"
D=$((660 + N))
S=/tmp/keep-shot/notes12-r${N}
DATA=/tmp/notes12-r${N}
LOG=/tmp/notes12-r${N}.log
rm -rf "$S" "$DATA"; mkdir -p "$S" "$DATA"
XVFB=""; APP=""
cleanup() { [ -n "$APP" ] && kill "$APP" 2>/dev/null; [ -n "$XVFB" ] && kill "$XVFB" 2>/dev/null; true; }
trap cleanup EXIT
rm -f /tmp/.X${D}-lock /tmp/.X11-unix/X${D} 2>/dev/null || true
Xvfb :${D} -screen 0 1536x864x24 -ac -dpi 96 >/tmp/xvfb-${D}.log 2>&1 & XVFB=$!
sleep 3
export DISPLAY=:${D}
cd /tmp/notes-build

launch() {
  for i in $(seq 1 30); do
    c=$(xdotool search --name Notes 2>/dev/null | wc -l)
    [ "$c" = "0" ] && break
    sleep 0.5
  done
  nohup env DISPLAY=:${D} WINIT_X11_SCALE_FACTOR=1 YELLOD_NOTES_DEBUG=1 \
      YELLOD_NOTES_DATA_DIR=$DATA ./target/debug/notes >>$LOG 2>&1 &
  APP=$!
  WID=""
  for i in $(seq 1 20); do sleep 1
    WID=$(xdotool search --onlyvisible --name Notes 2>/dev/null | tail -1); [ -n "$WID" ] && break
  done
  [ -z "$WID" ] && { echo "NO WINDOW"; return 1; }
  sleep 3
  xdotool windowsize --sync "$WID" 1536 864
  sleep 2
  xdotool windowactivate --sync "$WID" 2>/dev/null || xdotool windowfocus --sync "$WID"
  sleep 1
  echo "$WID"
}

type_pw() {
  xdotool mousemove --sync 767 503; sleep 0.4
  xdotool click 1; sleep 0.6
  for b in $(seq 1 20); do xdotool key BackSpace; done
  sleep 0.2
  xdotool type --delay 20 "$1"; sleep 0.5
  xdotool key Return; sleep 1.8
}

launch >/dev/null
kill "$APP" 2>/dev/null; APP=""; sleep 2
python3 /tmp/parity_seed_native.py "$DATA/notes.db" | tail -1
python3 /tmp/mkverifier.py "$PW" > /tmp/verif.txt
python3 /tmp/login_cfg.py "$DATA" "$(cat /tmp/verif.txt)" | tail -1

WID=$(launch)
type_pw "$PW"
for i in $(seq 1 15); do
  sleep 1
  scrot /tmp/probe-12-${N}.png
  t=$(tesseract /tmp/probe-12-${N}.png stdout --psm 6 2>/dev/null | grep -c "Search your notes")
  if [ "$t" -ge 1 ]; then echo "board up after ${i}s"; break; fi
done
xdotool mousemove --sync 1100 400; sleep 0.6

# ---------- the three search states ----------
xdotool mousemove --sync 700 36; sleep 0.5; xdotool click 1; sleep 0.8
scrot "$S/10-search-focus.png"
xdotool type --delay 30 "Welcome"; sleep 1.5
# NO Tab here.  It does move focus off the input, which is what the web
# reference shows (its script sets s.value and never focuses, verK_webcap.py:160
# after e.blur() at :223) - but it also moves focus somewhere the following
# BackSpaces and typing turn into a NEW NOTE, so round 613 came out with a
# "zzzzz" note the deployed app does not have and every later frame 0.47 mean
# worse.  The ring asymmetry that remains (native 1598 ring px, web 189) is
# recorded in the log instead of being fixed this way.
scrot "$S/11-search-hit.png"
for b in $(seq 1 20); do xdotool key BackSpace; done
xdotool type --delay 30 "zzzzz"; sleep 1.5
scrot "$S/12-search-none.png"
xdotool key Escape; sleep 1.0
for b in $(seq 1 20); do xdotool key BackSpace; done
xdotool key Escape; sleep 0.8

# ---------- RELAUNCH, so the search input is never focused for the rest ----------
# Measured on the round-601 capture: the pill's accent focus ring is painted on
# every native frame from here to 50-swatch-hover (1380-1598 accent px on the
# pill's own border), while the web side measures 1435 on web-focus-search and 0
# on every later frame, because verK_webcap.py:223 calls e.blur() expressly.
# Escape does not blur it - Slint's SearchBar TextInput handles only "\n"
# (shared-ui/components.slint:489-495) - and no click-based blur is safe either,
# because clicking the editor's title would hand the native frames a caret the
# web's do not have.  A fresh run that never touches the search box is the exact
# equivalent of the web's blur, so that is what this does.
# Kill by the window's PID, not by $APP: `WID=$(launch)` runs launch in a
# command substitution, so $APP still holds the FIRST instance's PID and the
# surviving one is never killed.  Round 610 measured an unchanged focus ring on
# every editor frame for exactly this reason - two instances were running and the
# capture kept talking to the focused one.
if [ -n "$WID" ]; then
  kill "$(xdotool getwindowpid "$WID" 2>/dev/null)" 2>/dev/null
fi
kill "$APP" 2>/dev/null; APP=""; sleep 2
for i in $(seq 1 20); do
  c=$(xdotool search --name Notes 2>/dev/null | wc -l)
  [ "$c" = "0" ] && break
  kill "$(xdotool search --onlyvisible --name Notes 2>/dev/null | tail -1 | xargs -r xdotool getwindowpid 2>/dev/null)" 2>/dev/null
  sleep 0.5
done
WID=$(launch)
# same sign-in: the app lock is configured, so the gate comes back
xdotool mousemove --sync 767 503; sleep 0.4
xdotool click 1; sleep 0.6
for b in $(seq 1 20); do xdotool key BackSpace; done
sleep 0.2
xdotool type --delay 20 "$PW"; sleep 0.5
xdotool key Return
for i in $(seq 1 30); do sleep 1; scrot /tmp/probe-12b-${N}.png
  t=$(tesseract /tmp/probe-12b-${N}.png stdout --psm 6 2>/dev/null | grep -c "Search your notes")
  [ "$t" -ge 1 ] && { echo "board up again after ${i}s"; break; }
done
xdotool mousemove --sync 1100 400; sleep 0.8

# ---------- the editor, then its six head hovers ----------
xdotool mousemove --sync 430 168; sleep 0.6; xdotool click 1; sleep 2.2
xdotool mousemove --sync 1100 400; sleep 0.8
scrot "$S/20-editor-open.png"

for b in "pinBtn 872" "favBtn 925" "archiveBtn 977" "colorBtn 1030" "copyBtn 1082" "trashBtn 1135"; do
  set -- $b
  xdotool mousemove --sync 1100 400; sleep 0.6
  xdotool mousemove --sync "$2" 114; sleep 1.1
  scrot "$S/30-head-$1-hover.png"
done
xdotool mousemove --sync 1100 400; sleep 0.8

# ---------- the colour popover and its first swatch ----------
# a CLICK opens it (selectColor is never called), then it must be closed before
# any later click, because its overlay is position:fixed inset:0
xdotool mousemove --sync 1030 114; sleep 0.5; xdotool click 1; sleep 1.6
scrot "$S/40-colorpop.png"
xdotool mousemove --sync 1031 176; sleep 1.1
scrot "$S/50-swatch-hover.png"
xdotool key Escape; sleep 1.0

# ---------- the copy button's flash ----------
xdotool mousemove --sync 1100 400; sleep 0.6
xdotool mousemove --sync 1082 114; sleep 0.4; xdotool click 1; sleep 0.5
scrot "$S/60-copy-flash.png"

xdotool mousemove --sync 1100 400; sleep 0.5
md5sum "$S"/*.png
echo "NOTES12_R${N}_DONE"