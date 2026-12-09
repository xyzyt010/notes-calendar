#!/bin/bash
# verK_hoverrows.sh <round> — hover each sidebar row in turn on the native and
# report WHICH row the #232425 fill lands on. Fresh Xvfb + fresh data dir.
set -u
N="${1:-280}"
PW="${2:-parity-pass}"
D=$((640 + N))
S=/tmp/keep-shot/verK-hoverrows-r${N}
DATA=/tmp/verK-hoverrows-r${N}
LOG=/tmp/verK-hoverrows-r${N}.log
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

launch >/dev/null
kill "$APP" 2>/dev/null; APP=""; sleep 2
python3 /tmp/parity_seed_native.py "$DATA/notes.db" | tail -1
python3 /tmp/mkverifier.py "$PW" > /tmp/verif.txt
python3 /tmp/login_cfg.py "$DATA" "$(cat /tmp/verif.txt)" | tail -1

WID=$(launch)
type_pw "$PW"
for i in $(seq 1 15); do
  sleep 1
  scrot /tmp/probe-hr-${N}.png
  t=$(tesseract /tmp/probe-hr-${N}.png stdout --psm 6 2>/dev/null | grep -c "Search your notes")
  if [ "$t" -ge 1 ]; then echo "board up after ${i}s"; break; fi
done

# row centres (device): row0 156, row1 203, row2 251, row3 299, row4 346
for r in "row0 156" "row1 203" "row2 251" "row3 299" "row4 346"; do
  set -- $r
  xdotool mousemove --sync 150 $2; sleep 1.0; scrot "$S/hover-$1.png"
  echo "hovered $1 at device y=$2 -> $S/hover-$1.png"
done
xdotool mousemove --sync 1100 400; sleep 0.5

# also: where is the ACTIVE row's fill on the resting board?
scrot "$S/rest.png"

md5sum "$S"/*.png
echo "VERK_HOVERROWS_R${N}_DONE"