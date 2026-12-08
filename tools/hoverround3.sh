#!/bin/bash
# hoverround3.sh <round> — the full web hover/focus capture set that matches
# what the native's hovertest2.sh captures, with corrected CSS coordinates.
set -u
R="${1:-2}"
P="python3 /tmp/webhover.py $R"
$P web-hover-menu  menuBtn       > /tmp/hr3-$R-menu.log 2>&1
$P web-hover-new   newBtn        > /tmp/hr3-$R-new.log 2>&1
$P web-hover-lock  logoutBtn     > /tmp/hr3-$R-lock.log 2>&1
$P web-hover-side3 sideRow3      > /tmp/hr3-$R-side3.log 2>&1
$P web-hover-card  card          > /tmp/hr3-$R-card.log 2>&1
$P web-focus-search searchFocus  > /tmp/hr3-$R-focus.log 2>&1
grep -h "hovering\|focused" /tmp/hr3-$R-*.log
md5sum /tmp/keep-shot/webhover-r$R/web-hover-menu.png \
       /tmp/keep-shot/webhover-r$R/web-hover-new.png \
       /tmp/keep-shot/webhover-r$R/web-hover-lock.png \
       /tmp/keep-shot/webhover-r$R/web-hover-side3.png \
       /tmp/keep-shot/webhover-r$R/web-hover-card.png \
       /tmp/keep-shot/webhover-r$R/web-focus-search.png
echo "HOVERROUND3_R${R}_DONE"