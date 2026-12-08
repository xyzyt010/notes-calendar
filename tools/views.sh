#!/bin/bash
# views.sh <round> — capture the native in each sidebar view (all / pinned /
# favorites / archive / trash) for 1:1 comparison with the deployed app's captures
# (verB-web-*.png). Fresh Xvfb + fresh data dir, sequential steps only.
set -u
N="${1:-1}"
D=$((570 + N))
S=/tmp/keep-shot/views-r${N}
DATA=/tmp/views-r${N}
LOG=/tmp/views-r${N}.log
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
python3 /tmp/mkverifier.py parity-pass > /tmp/verif.txt
python3 /tmp/login_cfg.py "$DATA" "$(cat /tmp/verif.txt)" | tail -1

WID=$(launch)
type_pw parity-pass
for i in $(seq 1 15); do
  sleep 1
  scrot /tmp/probe-v${N}.png
  t=$(tesseract /tmp/probe-v${N}.png stdout --psm 6 2>/dev/null | grep -c "Search your notes")
  [ "$t" -ge 1 ] && { echo "board up after ${i}s"; break; }
done
xdotool mousemove --sync 1100 400; sleep 0.8

# row y centres (physical) from the measured sidebar geometry
scrot "$S/00-notes.png"      # all notes (default)
xdotool mousemove --sync 150 199; sleep 0.4; xdotool click 1; sleep 1.2; scrot "$S/01-pinned.png"
xdotool mousemove --sync 150 251; sleep 0.4; xdotool click 1; sleep 1.2; scrot "$S/02-favorites.png"
xdotool mousemove --sync 150 299; sleep 0.4; xdotool click 1; sleep 1.2; scrot "$S/03-archive.png"
xdotool mousemove --sync 150 347; sleep 0.4; xdotool click 1; sleep 1.2; scrot "$S/04-trash.png"
xdotool mousemove --sync 1100 400; sleep 0.5

md5sum "$S"/*.png
echo "VIEWS_R${N}_DONE"