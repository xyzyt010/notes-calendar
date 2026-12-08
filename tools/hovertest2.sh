#!/bin/bash
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

# hovertest2.sh <round> — launch, seed, relaunch, unlock, wait for the board,
# then capture the resting board and the pointer/focus states.
set -u
N="${1:-1}"
PW="${2:-parity-pass}"
D=$((560 + N))
S=/tmp/keep-shot/hover2-r${N}
DATA=/tmp/hover2-r${N}
LOG=/tmp/hover2-r${N}.log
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
  nohup env DISPLAY=:${D} WINIT_X11_SCALE_FACTOR=1 YELLOD_NOTES_DEBUG=1 YELLOD_NOTES_DATA_DIR=$DATA YELLOD_NOTES_OPEN_LAST=0 ./target/debug/notes >>$LOG 2>&1 &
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

# first launch just creates the schema
launch >/dev/null
kill "$APP" 2>/dev/null; APP=""; sleep 2
python3 /tmp/parity_seed_native.py "$DATA/notes.db" | tail -1
python3 /tmp/mkverifier.py "$PW" > /tmp/verif.txt
python3 /tmp/login_cfg.py "$DATA" "$(cat /tmp/verif.txt)" | tail -1

WID=$(launch)
type_pw "$PW"

# wait until the board is really up (the pill placeholder is on screen)
for i in $(seq 1 15); do
  sleep 1
  scrot /tmp/probe-${N}.png
  t=$(tesseract /tmp/probe-${N}.png stdout --psm 6 2>/dev/null | grep -c "Search your notes")
  if [ "$t" -ge 1 ]; then echo "board up after ${i}s"; break; fi
done

xdotool mousemove --sync 1100 400; sleep 0.8
scrot "$S/10-rest.png"
xdotool mousemove --sync 430 168; sleep 0.9; scrot "$S/20-card-hover.png"
xdotool mousemove --sync 26 36; sleep 0.9; scrot "$S/21-hamburger-hover.png"
# hover the Archive row (the web sideRow3, CSS y 220..258 -> device y
# 275..322, centre 299) so both sides hover the same row
xdotool mousemove --sync 150 299; sleep 0.9; scrot "$S/22-sidebar-hover.png"
# the + circle measures device x 1412..1459, y 14..61 -> centre 1435,37
xdotool mousemove --sync 1435 37; sleep 0.9; scrot "$S/23-newbtn-hover.png"
xdotool mousemove --sync 700 36; sleep 0.4; xdotool click 1; sleep 1.0; scrot "$S/24-search-focus.png"
xdotool key Escape; sleep 0.5
xdotool mousemove --sync 430 168; sleep 0.4; xdotool click 1; sleep 1.5; scrot "$S/30-editor.png"
xdotool mousemove --sync 870 105; sleep 0.9; scrot "$S/31-editor-pin-hover.png"
xdotool mousemove --sync 1100 400; sleep 0.5

md5sum "$S"/*.png
grep -a applock $LOG | tail -2
echo "HOVERTEST2_R${N}_DONE"
