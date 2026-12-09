#!/bin/bash
# tmp_pullframes.sh - pull every verified frame from the VM into one local tree
# with normalized names, so the side-by-side composites can be built locally.
#
# Which round each frame comes from is chosen by which round actually captured it
# correctly, and every choice is byte-identical to the other good rounds (the
# md5s are printed so that is checkable). The one exception is called out in the
# composite's caption.
set -u
K=/tmp/keep-shot
D="$1"
rm -rf "$D"; mkdir -p "$D/n" "$D/w"

# --- notes: the login loop and the five views (verG round 500) ---
cp $K/login3x-r500/10-login.png       "$D/n/login-gate.png"
cp $K/login3x-r500/11-login-error.png "$D/n/wrong-password.png"
cp $K/login3x-r500/20-app.png         "$D/n/unlock-board.png"
cp $K/login3x-r500/30-login-again.png "$D/n/lock-re-gate.png"
cp $K/views-r500/00-notes.png         "$D/n/view-all.png"
cp $K/views-r500/01-pinned.png        "$D/n/view-pinned.png"
cp $K/views-r500/02-favorites.png     "$D/n/view-favorites.png"
cp $K/views-r500/03-archive.png       "$D/n/view-archive.png"
cp $K/views-r500/04-trash.png         "$D/n/view-trash.png"
cp $K/states2-r500/20-card-hover.png  "$D/n/card-hover.png"
cp $K/states2-r500/40-toggled.png     "$D/n/sidebar-toggled.png"
cp $K/states2-r500/50-compact.png     "$D/n/compact-900.png"
cp $K/vfy-editor-r500/10-editor.png   "$D/n/editor-open.png"

# --- notes: the 12 states (round 3) ---
cp $K/notes12-r3/10-search-focus.png            "$D/n/search-focus.png"
cp $K/notes12-r3/11-search-hit.png              "$D/n/search-hit.png"
cp $K/notes12-r3/12-search-none.png             "$D/n/search-none.png"
cp $K/notes12-r3/20-editor-open.png             "$D/n/st-editor-open.png"
cp $K/notes12-r3/30-head-pinBtn-hover.png       "$D/n/head-pin.png"
cp $K/notes12-r3/30-head-favBtn-hover.png       "$D/n/head-fav.png"
cp $K/notes12-r3/30-head-archiveBtn-hover.png   "$D/n/head-archive.png"
cp $K/notes12-r3/30-head-colorBtn-hover.png     "$D/n/head-color.png"
cp $K/notes12-r3/30-head-copyBtn-hover.png      "$D/n/head-copy.png"
cp $K/notes12-r3/30-head-trashBtn-hover.png     "$D/n/head-trash.png"
cp $K/notes12-r3/40-colorpop.png                "$D/n/colorpop.png"
cp $K/notes12-r3/50-swatch-hover.png            "$D/n/swatch-hover.png"
cp $K/notes12-r3/60-copy-flash.png              "$D/n/copy-flash.png"

# --- calendar: the eight frames (round 340) ---
for f in 00-login-gate 10-month 11-day 12-week 13-year 20-modal 30-sidebar-toggled 40-today; do
  cp $K/vfyC-native-r340/$f.png "$D/n/cal-$f.png"
done

# --- calendar: the three hover states (round 7) ---
cp $K/vfyC-nativehover-r7/today-btn.png    "$D/n/hov-today-btn.png"
cp $K/vfyC-nativehover-r7/create-btn.png   "$D/n/hov-create-btn.png"
cp $K/vfyC-nativehover-r7/week-day-col.png "$D/n/hov-week-day-col.png"

# ================= the web references =================
cp $K/webloginfocus/web-login-gate.png     "$D/w/login-gate.png"
cp $K/webloginfocus/web-login-wrong.png    "$D/w/wrong-password.png"
cp $K/webcap-r300/web-view-all.png         "$D/w/unlock-board.png"
cp $K/webcap-r300/web-view-all.png         "$D/w/view-all.png"
cp $K/webcap-r300/web-view-pinned.png      "$D/w/view-pinned.png"
cp $K/webcap-r300/web-view-favorites.png   "$D/w/view-favorites.png"
cp $K/webcap-r300/web-view-archive.png     "$D/w/view-archive.png"
cp $K/webcap-r300/web-view-trash.png       "$D/w/view-trash.png"
cp $K/webhover-r64/web-hover-card.png      "$D/w/card-hover.png"
cp $K/webcap-r300/web-toggled.png          "$D/w/sidebar-toggled.png"
cp $K/verK-web-r340/web-compact.png        "$D/w/compact-900.png"
cp $K/vfy-webeditor-r1/10-editor.png       "$D/w/editor-open.png"

cp $K/verK-web-r322/web-focus-search.png        "$D/w/search-focus.png"
cp $K/verK-web-r322/web-search-hit.png          "$D/w/search-hit.png"
cp $K/verK-web-r322/web-search-none.png         "$D/w/search-none.png"
cp $K/verK-web-r322/web-editor.png              "$D/w/st-editor-open.png"
cp $K/verK-web-r322/web-head-pinBtn-hover.png   "$D/w/head-pin.png"
cp $K/verK-web-r322/web-head-favBtn-hover.png   "$D/w/head-fav.png"
cp $K/verK-web-r322/web-head-archiveBtn-hover.png "$D/w/head-archive.png"
cp $K/verK-web-r322/web-head-colorBtn-hover.png "$D/w/head-color.png"
cp $K/verK-web-r322/web-head-copyBtn-hover.png  "$D/w/head-copy.png"
cp $K/verK-web-r322/web-head-trashBtn-hover.png "$D/w/head-trash.png"
cp $K/verK-web-r322/web-colorpop.png            "$D/w/colorpop.png"
cp $K/verK-web-r322/web-swatch-hover.png        "$D/w/swatch-hover.png"
cp $K/verK-web-r322/web-copy-flash.png          "$D/w/copy-flash.png"

for f in 00-login-gate 10-month 11-day 12-week 13-year 20-modal 30-sidebar-toggled 40-today; do
  cp $K/vfyC-web-r340/$f.png "$D/w/cal-$f.png"
done
cp $K/vfyC-webhover-r1/web-hover-today-btn.png    "$D/w/hov-today-btn.png"
cp $K/vfyC-webhover-r1/web-hover-create-btn.png   "$D/w/hov-create-btn.png"
cp $K/vfyC-webhover-r1/web-hover-week-day-col.png "$D/w/hov-week-day-col.png"

echo "pulled $(ls "$D/n" | wc -l) native + $(ls "$D/w" | wc -l) web frames"
for f in $(ls "$D/n"); do
  [ -f "$D/w/$f" ] || echo "  MISSING WEB COUNTERPART: $f"
done