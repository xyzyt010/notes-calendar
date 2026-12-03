#!/bin/bash
# verG_loop.sh <round> — one FULL independent 3x verification round for the
# native Notes app against the deployed web app.
#
# Every surface that has a web counterpart, full frame, with the canonical
# comparer (gcmp.py) that actually searches shifts (the earlier comparers
# skipped non-zero offsets, so their dx=dy=0 was an artefact of the code).
#
#   login/unlock : login gate, wrong password, unlock -> board, lock re-gate
#   views        : all notes / pinned / favorites / archive / trash
#   states       : card hover, sidebar toggled, compact 900px breakpoint
#   editor       : a note opened in the editor pane
#
# The web references are captured from the deployed app and are stable (its
# CSS/JS do not change), so one fixed set is used for every round; the native
# side is re-launched fresh each round on a fresh Xvfb + fresh data dir.
set -u
R="${1:-1}"
OUT=/home/hs01/verG
REP=$OUT/round-g$R.txt
mkdir -p "$OUT"
: > "$REP"

{
echo "===== verG round $R - $(date -u +%FT%TZ) ====="
echo ""
echo "--- capture phase (sequential: the build tree OOMs under load) ---"
bash /tmp/login3x.sh "$R" parity-pass > "$OUT/login-g$R.log" 2>&1
echo "login3x r$R done"
bash /tmp/views.sh "$R" > "$OUT/views-g$R.log" 2>&1
echo "views    r$R done"
bash /tmp/states2.sh "$R" > "$OUT/states-g$R.log" 2>&1
echo "states2  r$R done"
bash /tmp/vfy_editorshot.sh "$R" > "$OUT/editor-g$R.log" 2>&1
echo "editor   r$R done"

echo ""
echo "--- comparison phase (canonical comparer, real shift search) ---"

cmp() {
    python3 /tmp/gcmp.py "$2" "$3" "$1" 2>/dev/null
}

L=/tmp/keep-shot/login3x-r$R
W=/tmp/keep-shot/weblogin3x/deployed-r1
cmp "login-gate      " "$L/10-login.png"       "$W/10-login.png"
cmp "login-error     " "$L/11-login-error.png" "$W/11-login-error.png"
cmp "unlock-board    " "$L/20-app.png"         "$W/20-app.png"
cmp "lock-re-gate    " "$L/30-login-again.png" "$W/10-login.png"

V=/tmp/keep-shot/views-r$R
C=/tmp/keep-shot/webcap-r1
cmp "view all-notes  " "$V/00-notes.png"     "$C/web-view-all.png"
cmp "view pinned     " "$V/01-pinned.png"    "$C/web-view-pinned.png"
cmp "view favorites  " "$V/02-favorites.png" "$C/web-view-favorites.png"
cmp "view archive    " "$V/03-archive.png"   "$C/web-view-archive.png"
cmp "view trash      " "$V/04-trash.png"     "$C/web-view-trash.png"

S=/tmp/keep-shot/states2-r$R
H=/home/hs01/verC/shots
cmp "card-hover      " "$S/20-card-hover.png" "$H/web-hover-pinned.png"
cmp "sidebar-toggled " "$S/40-toggled.png"    "$H/web-toggled.png"
cmp "compact-900px   " "$S/50-compact.png"    "$H/web-compact.png"

E=/tmp/keep-shot/vfy-editor-r$R
cmp "editor-open-note" "$E/10-editor.png" /tmp/keep-shot/vfy-webeditor-r1/10-editor.png

echo ""
echo "--- hashes (determinism check) ---"
md5sum "$L"/*.png "$V"/*.png "$S"/*.png "$E"/*.png 2>/dev/null
echo ""
echo "VERG_ROUND_${R}_DONE"
} >> "$REP" 2>&1
tail -30 "$REP"
echo "SCRIPT_OK"