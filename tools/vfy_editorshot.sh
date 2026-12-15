#!/bin/bash
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`.

# vfy_editorshot.sh <round> — the native editor-open frame for parity98:
# sign in, wait for the settled board, click the FIRST card (exactly like
# webcap_editor2.py clicks .card[0] on the web side), capture the editor.
# Recreated 2026-12-15 after a VM reboot wiped the original /tmp copy that
# verG_loop.sh:49 calls; launch/sign-in machinery mirrors login3x.sh.
set -u
N="${1:-1}"
PW="${2:-parity-pass}"
D=$((610 + N))
S=/tmp/keep-shot/vfy-editor-r${N}
DATA=/tmp/vfy-editor-r${N}
LOG=/tmp/vfy-editor-r${N}.log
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
  if [ -z "$WID" ]; then echo "NO WINDOW"; return 1; fi
  sleep 3
  xdotool windowsize --sync "$WID" 1536 864
  sleep 2
  xdotool windowactivate --sync "$WID" 2>/dev/null || xdotool windowfocus --sync "$WID"
  sleep 1
  echo "$WID"
}

type_pw() {
  local pw="$1"
  xdotool mousemove --sync 767 503; sleep 0.4
  xdotool click 1; sleep 0.6
  for b in $(seq 1 20); do xdotool key BackSpace; done
  sleep 0.2
  xdotool type --delay 20 "$pw"; sleep 0.5
  xdotool key Return; sleep 1.6
}

launch >/dev/null
kill "$APP" 2>/dev/null; APP=""; sleep 2
python3 /tmp/parity_seed_native.py "$DATA/notes.db" | tail -1
python3 /tmp/mkverifier.py "$PW" > /tmp/verif.txt
python3 /tmp/login_cfg.py "$DATA" "$(cat /tmp/verif.txt)" | tail -1

WID=$(launch)
APP=$(xdotool getwindowpid "$WID" 2>/dev/null)
type_pw "$PW"
# wait for the settled board (same heading-gone poll as login3x)
for i in $(seq 1 30); do
  sleep 1
  scrot /tmp/probe-editor-${N}.png
  t=$(tesseract /tmp/probe-editor-${N}.png stdout --psm 6 2>/dev/null | grep -c "Welcome to Notes")
  g=$(tesseract /tmp/probe-editor-${N}.png stdout --psm 6 2>/dev/null | grep -c "Sign in to your private")
  if [ "$t" -ge 1 ] && [ "$g" -eq 0 ]; then echo "board visible after ${i}s"; break; fi
done
for i in $(seq 1 12); do
  sleep 1
  scrot /tmp/probe-editor-settle-${N}.png
  if cmp -s /tmp/probe-editor-${N}.png /tmp/probe-editor-settle-${N}.png; then break; fi
  cp /tmp/probe-editor-settle-${N}.png /tmp/probe-editor-${N}.png
done
# click the first card (its title word sits inside the card hitbox)
FC=$(tesseract /tmp/probe-editor-${N}.png stdout --psm 6 tsv 2>/dev/null | awk -F'\t' '$12=="Welcome" {print int($7+$9/2)+30, int($8+$10/2)+20; exit}')
echo "first card click at: [$FC]"
set -- $FC
xdotool mousemove --sync ${1:-475} ${2:-220}; sleep 0.4; xdotool click 1; sleep 2.5
scrot "$S/10-editor.png"
md5sum "$S"/*.png
echo "VFY_EDITORSHOT_R${N}_DONE"
