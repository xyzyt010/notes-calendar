#!/bin/bash
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

# vfyC_nativecap.sh <round> — capture the NATIVE calendar app's frames against
# the deployed web calendar's states.
#
# The deployed calendar holds 0 calendars and 0 events (measured with
# /tmp/vfyC_data.py), while the native seeds 2 calendars + 4 events on a fresh
# DB.  So: launch once to create the schema and let it seed, then empty both
# tables, then relaunch - the config's "seeded": true stops it re-seeding, and
# the app is left holding exactly what the web holds: nothing.
#
# Isolated with XDG_DATA_HOME (the calendar has no YELLOD_*_DATA_DIR override;
# it uses dirs::data_dir(), which honours XDG_DATA_HOME on Linux).
#
# Frames, matching the web harness (tmp_vfyC_webcap.py):
#   00-login-gate      (the web has one; the native does not - recorded as a gap)
#   10-month 11-day 12-week 13-year
#   20-modal           the create-event dialog
#   30-sidebar-toggled
#   40-today
#
# Native topbar geometry (apps/calendar/ui/calendar.slint, logical px, x1.25
# for device): hamburger 10,11 40x40 · todayBtn 108,17 70x30 · prevBtn 188,11
# 40x40 · nextBtn 236,11 40x40 · switcher 690,14 172x36 (Day/Week/Month/Year
# at 714/755/797/838) · newEventBtn 872,14 132x36 · themeBtn 1016,11 40x40.
set -u
N="${1:-1}"
# a display of its own: nothing else may be capturing while this runs
D=$((700 + N))
S=/tmp/keep-shot/vfyC-native-r${N}
DATA=/tmp/vfyC-native-r${N}
LOG=/tmp/vfyC-native-r${N}.log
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
echo "--- after the seeding launch ---"
python3 /tmp/vfyC_clean_db.py "$DATA/yellod/Calendar/calendar.db" --clean

# ---- relaunch: seeded=true, so nothing is re-created ----
WID=$(launch)
# ---- the login gate: the deployed calendar's FIRST screen ----
# calendar.html:318 boots the app only after a successful POST, so #login is
# what the deployed app shows until then.  The native gates on it too now, so
# the frame is captured here and the harness signs in afterwards - otherwise
# every later view-switch click lands on the gate's inert overlay and all seven
# frames come out as the same picture (which is exactly what round 320 did).
scrot "$S/00-login-gate.png"
# The username field is pre-filled "admin" AND autofocused, so typing without
# moving focus puts the password in the USERNAME field and Return then just
# advances to the password field (the gate's own key handler does that) - which
# is what round 321 did, leaving every later frame a picture of the gate.
# Tab is Slint's own focus order, so it moves to the password field.
xdotool key Tab; sleep 0.5
xdotool type "parity-pass"; sleep 0.6
xdotool key Return; sleep 2.5
# wait for the month grid to be on screen
for i in $(seq 1 15); do
  sleep 1
  scrot /tmp/probe-c${N}.png
  t=$(tesseract /tmp/probe-c${N}.png stdout --psm 6 2>/dev/null | grep -c "Create")
  [ "$t" -ge 1 ] && { echo "calendar up after ${i}s"; break; }
done
xdotool mousemove --sync 1100 400; sleep 0.8

# ---- month is the default view (view = 2) ----
scrot "$S/10-month.png"

# ---- day / week / year, via the switcher ----
# The switcher track is x 1005..1314 device (310 wide = 248.4 logical) holding
# four pills of ~73 device px; their label centres were measured in the month,
# day AND week frames and are identical in all three:
#   Day 1042  Week 1113  Month 1197  Year 1276
# These are the clicks that produced correct day and week frames in rounds
# 340-452 (and a correct year frame in 340 and 452, md5 29923faa..., verified by
# OCR as twelve mini-months).
xdotool mousemove --sync 1042 40; sleep 0.5; xdotool click 1; sleep 1.5
scrot "$S/11-day.png"
xdotool mousemove --sync 1113 40; sleep 0.5; xdotool click 1; sleep 1.5
scrot "$S/12-week.png"
xdotool mousemove --sync 1276 40; sleep 0.5; xdotool click 1; sleep 1.5
scrot "$S/13-year.png"
# back to month
xdotool mousemove --sync 1197 40; sleep 0.5; xdotool click 1; sleep 1.5

# ---- report what the four frames really are, rather than assuming ----
# Rounds 460/461/470/481/490 all left 13-year.png byte-identical to 12-week.png,
# and 42 sweep attempts across three of those rounds never moved the app off the
# day view even though a clean launch switched correctly with the same clicks.
# So each frame is OCR'd here and any mismatch is printed loudly: a year frame
# that is really the week view is a KNOWN GAP in this harness, not a measurement.
for f in 11-day 12-week 13-year; do
  t=$(tesseract "$S/$f.png" stdout --psm 6 2>/dev/null | sed -n 1p | cut -c1-56)
  echo "  $f : $t"
done
if md5sum "$S/13-year.png" "$S/12-week.png" | awk "{print \$1}" | uniq | wc -l | grep -q "^1$"; then
  echo "  !! 13-year.png is byte-identical to 12-week.png - the year view was NOT reached"
fi

# ---- sidebar toggled off, then restored ----
# Done BEFORE the dialog: the dialog's full-window overlay swallows any later
# click (an Escape does not reach it), so a click meant for the hamburger would
# only dismiss the dialog and the "sidebar off" frame would come out with the
# sidebar still open - which is exactly what happened in round 271.
xdotool mousemove --sync 35 40; sleep 0.5; xdotool click 1; sleep 1.6
xdotool mousemove --sync 1100 400; sleep 0.8
scrot "$S/30-sidebar-toggled.png"
xdotool mousemove --sync 35 40; sleep 0.5; xdotool click 1; sleep 1.6
xdotool mousemove --sync 1100 400; sleep 0.8

# ---- Today (device x 242..335, centre 288) ----
xdotool mousemove --sync 296 40; sleep 0.5; xdotool click 1; sleep 1.2
scrot "$S/40-today.png"
# back to month
xdotool mousemove --sync 1197 40; sleep 0.5; xdotool click 1; sleep 1.5

# ---- the create-event dialog (the web's modal), captured LAST ----
# Create measures device x 1340..1463 (accent fill), centre 1401, y 16..63.
xdotool mousemove --sync 1401 40; sleep 0.5; xdotool click 1; sleep 1.6
scrot "$S/20-modal.png"

md5sum "$S"/*.png
echo "VFYC_NATIVECAP_R${N}_DONE"
