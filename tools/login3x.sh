#!/bin/bash
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

# login3x.sh <round> <password> — deterministic native login/unlock verification loop.
# Fresh Xvfb + fresh data dir per round; each submit is verified against the app's
# own [applock] log line, so a "pass" means the gate really fired.
set -u
N="${1:-1}"
PW="${2:-parity-pass}"
D=$((520 + N))
S=/tmp/keep-shot/login3x-r${N}
DATA=/tmp/login3x-r${N}
LOG=/tmp/login3x-r${N}.log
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
  # wait until the previous instance's window is really gone (no stale WID)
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

signins() { grep -ac "sign-in user" $LOG 2>/dev/null; }

launch >/dev/null
kill "$APP" 2>/dev/null; APP=""; sleep 2
python3 /tmp/parity_seed_native.py "$DATA/notes.db" | tail -1
python3 /tmp/mkverifier.py "$PW" > /tmp/verif.txt
python3 /tmp/login_cfg.py "$DATA" "$(cat /tmp/verif.txt)" | tail -1

# ---------- fresh launch 1: the gate, then a wrong password ----------
WID=$(launch)
# launch() runs in a command substitution, so its APP=$! never reaches this
# shell - recover the PID from the window itself, or the kill below silently
# no-ops and a second gated instance stays on top of the unlocked one.
APP=$(xdotool getwindowpid "$WID" 2>/dev/null)
echo "=== 1) login gate at startup (web #login)"
scrot "$S/10-login.png"
bash /tmp/vm_ocr_one.sh "$S/10-login.png" | head -6

echo "=== 2) wrong password -> Invalid credentials (web .login-err)"
before=$(signins)
for a in 1 2 3; do
  type_pw "wrong-one"
  after=$(signins)
  if [ "$after" -gt "$before" ]; then echo "  submit fired (attempt $a)"; break; fi
  echo "  retry $a"; before=$after
done
scrot "$S/11-login-error.png"
python3 /tmp/danger_full.py "$S/11-login-error.png"
kill "$APP" 2>/dev/null; APP=""; sleep 3

# ---------- fresh launch 2: the right password unlocks, lock returns to login ----------
WID=$(launch)
# launch() runs in a command substitution, so its APP=$! never reaches this
# shell - recover the PID from the window itself, or the kill below silently
# no-ops and a second gated instance stays on top of the unlocked one.
APP=$(xdotool getwindowpid "$WID" 2>/dev/null)
echo "=== 3) correct password -> app opens"
before=$(signins)
for a in 1 2 3; do
  type_pw "$PW"
  after=$(signins)
  if [ "$after" -gt "$before" ]; then echo "  submit fired (attempt $a)"; break; fi
  echo "  retry $a"; before=$after
done
# Wait for the BOARD, not a fixed sleep.  The log line saying the submit fired is
# not proof the UI has caught up: the app's own log prints ok=true and THEN
# recomputes the masonry board, and on a debug build that lands after the
# screenshot - which is exactly how round 502's 20-app.png came out showing the
# login card at mean 9.201 against a published 1.390, with byte-identical frames
# in every other round.  Poll tesseract for the one string that only the board
# has, exactly as views.sh / states2.sh / vfyC_nativecap.sh already do.
#
# The poll is RETRIED, not just extended: round 520 reproduced the old failure
# (board never confirmed, frame md5 identical to the login card) once in five
# runs, so waiting longer would only have delayed the wrong capture.  Each retry
# re-focuses the password field and re-submits, which is what a human does.
BOARD_OK=""
for pass in 1 2 3; do
  # Pass 1 gets a long window: unlock_and_seed + first refresh takes ~9s on
  # the debug build under load, and re-submitting into a gate that is
  # mid-unlock only muddies the capture.  Later passes re-submit as before.
  NPOLL=12; [ "$pass" = "1" ] && NPOLL=30
  for i in $(seq 1 $NPOLL); do
    sleep 1
    scrot /tmp/probe-unlock-${N}.png
    # The pill placeholder is OCR-visible THROUGH the gate overlay (the board
    # renders behind it), so the pill alone passes while the gate is still up.
    # Require the gate's own heading to be GONE as well.
    t=$(tesseract /tmp/probe-unlock-${N}.png stdout --psm 6 2>/dev/null | grep -c "Welcome to Notes")
    g=$(tesseract /tmp/probe-unlock-${N}.png stdout --psm 6 2>/dev/null | grep -c "Sign in to your private")
    if [ "$t" -ge 1 ] && [ "$g" -eq 0 ]; then BOARD_OK="yes"; echo "  board visible (pass $pass) after ${i}s"; break; fi
  done
  [ -n "$BOARD_OK" ] && break
  echo "  board not confirmed on pass $pass - re-submitting"
  xdotool mousemove --sync 767 503 click 1; sleep 0.6
  xdotool key Tab; sleep 0.3
  type_pw "$PW"
done
[ -z "$BOARD_OK" ] && echo "  WARNING: board never confirmed"
# The pill text can appear BEFORE the masonry recompute lands (the board
# topbar paints first, the cards follow).  Wait until two consecutive probe
# frames are byte-identical so the capture is the settled board, not the
# mid-layout intermediate - which scored the old 9.201 race value again when
# unlock timings shifted under the poll.
for i in $(seq 1 12); do
  sleep 1
  scrot /tmp/probe-unlock-settle-${N}.png
  if cmp -s /tmp/probe-unlock-${N}.png /tmp/probe-unlock-settle-${N}.png; then
    echo "  board settled after ${i}s"; break
  fi
  cp /tmp/probe-unlock-settle-${N}.png /tmp/probe-unlock-${N}.png
done
scrot "$S/20-app.png"
bash /tmp/vm_ocr_one.sh "$S/20-app.png" | head -8

echo "=== 4) lock button -> back to the login gate (web #logoutBtn)"
xdotool mousemove --sync 1496 36; sleep 0.4; xdotool click 1
# same wait, in reverse: the lock step ends on the gate, so poll for the card's
# own heading rather than a fixed 1.8s
for i in $(seq 1 20); do
  sleep 1
  scrot /tmp/probe-relock-${N}.png
  t=$(tesseract /tmp/probe-relock-${N}.png stdout --psm 6 2>/dev/null | grep -c "Sign in")
  if [ "$t" -ge 1 ]; then echo "  gate visible after ${i}s"; break; fi
done
for i in $(seq 1 12); do
  sleep 1
  scrot /tmp/probe-relock-settle-${N}.png
  if cmp -s /tmp/probe-relock-${N}.png /tmp/probe-relock-settle-${N}.png; then
    echo "  gate settled after ${i}s"; break
  fi
  cp /tmp/probe-relock-settle-${N}.png /tmp/probe-relock-${N}.png
done
scrot "$S/30-login-again.png"
bash /tmp/vm_ocr_one.sh "$S/30-login-again.png" | head -6

md5sum "$S"/*.png
grep -a applock $LOG | tail -6
echo "LOGIN3X_R${N}_DONE"
