#!/bin/bash
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

# states2.sh <round> — the three state comparisons that need a matching capture
# protocol: the compact breakpoint at the web's 900x508 CSS window (1125x635
# device px), the card hover, and the sidebar toggle with a longer settle.
set -u
N="${1:-1}"
D=$((590 + N))
S=/tmp/keep-shot/states2-r${N}
DATA=/tmp/states2-r${N}
LOG=/tmp/states2-r${N}.log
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
  scrot /tmp/probe-s2-${N}.png
  t=$(tesseract /tmp/probe-s2-${N}.png stdout --psm 6 2>/dev/null | grep -c "Search your notes")
  [ "$t" -ge 1 ] && { echo "board up after ${i}s"; break; }
done
xdotool mousemove --sync 1100 400; sleep 0.8

# card hover for verB-web-hovercard.png (pointer over the first card)
xdotool mousemove --sync 430 168; sleep 1.0; scrot "$S/20-card-hover.png"
xdotool mousemove --sync 1100 400; sleep 0.6

# sidebar toggle, settled
xdotool mousemove --sync 26 36; sleep 0.5; xdotool click 1; sleep 1.6
# Park the pointer away from the controls before capturing: the click above
# leaves it on the hamburger, so this frame carried a .iconbtn:hover circle
# the web reference has no trace of (~1110 px>12, ~0.02 mean).
xdotool mousemove --sync 1130 700; sleep 0.8
scrot "$S/40-toggled.png"
xdotool mousemove --sync 26 36; sleep 0.5; xdotool click 1; sleep 1.6

# compact at the web's 900x508 CSS window (1125x635 device px)
# Park the pointer far from every interactive control first: the previous
# protocol left it on the hamburger after the toggle step, so the native's
# frame carried the .iconbtn:hover circle while the web's capture had none.
xdotool mousemove --sync 1130 700; sleep 0.8
xdotool windowsize --sync "$WID" 1125 635; sleep 2.0
xdotool mousemove --sync 1130 700; sleep 0.8
# scrot grabs the whole Xvfb screen, so a resized window would otherwise be
# captured inside 1536x864 of empty screen - which is what happened every round
# up to and including r500, making this the one verG frame that was never
# actually compared (its web reference is 1125x635). Crop to the window itself.
eval "$(xdotool getwindowgeometry --shell "$WID")"
scrot "$S/50-compact-screen.png"
python3 - "$S" "$X" "$Y" "$WIDTH" "$HEIGHT" <<'PYEOF'
import sys
from PIL import Image
s, x, y, w, h = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5])
im = Image.open(f"{s}/50-compact-screen.png")
im.crop((x, y, x + w, y + h)).save(f"{s}/50-compact.png")
print(f"compact cropped to the window: {w}x{h}")
PYEOF
rm -f "$S/50-compact-screen.png"
xdotool windowsize --sync "$WID" 1536 864; sleep 1.5

md5sum "$S"/*.png
echo "STATES2_R${N}_DONE"
