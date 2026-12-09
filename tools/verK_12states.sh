#!/bin/bash
# the 12 states against the SEEDED native capture (r275)
G=/tmp/keep-shot/verK-web-r272
N=/tmp/keep-shot/verK-native-r275
echo "=== the 12 states, native (seeded, r275) vs fresh web"
python3 /tmp/verK_gcmp0.py $N/10-search-hit.png $G/web-search-hit.png "search-hit        "
python3 /tmp/verK_gcmp0.py $N/11-search-none.png $G/web-search-none.png "search-none       "
python3 /tmp/verK_gcmp0.py $N/20-editor-open.png $G/web-editor.png "editor-open       "
python3 /tmp/verK_gcmp0.py $N/30-head-pinBtn-hover.png $G/web-head-pinBtn-hover.png "head-pin-hover    "
python3 /tmp/verK_gcmp0.py $N/30-head-favBtn-hover.png $G/web-head-favBtn-hover.png "head-fav-hover    "
python3 /tmp/verK_gcmp0.py $N/30-head-archiveBtn-hover.png $G/web-head-archiveBtn-hover.png "head-archive-hover"
python3 /tmp/verK_gcmp0.py $N/30-head-colorBtn-hover.png $G/web-head-colorBtn-hover.png "head-color-hover  "
python3 /tmp/verK_gcmp0.py $N/30-head-copyBtn-hover.png $G/web-head-copyBtn-hover.png "head-copy-hover   "
python3 /tmp/verK_gcmp0.py $N/30-head-trashBtn-hover.png $G/web-head-trashBtn-hover.png "head-trash-hover  "
python3 /tmp/verK_gcmp0.py $N/40-colorpop.png $G/web-colorpop.png "colorpop          "
python3 /tmp/verK_gcmp0.py $N/50-copy-flash.png $G/web-copy-flash.png "copy-flash        "
echo
echo "=== the swatch-hover state needs the native's popover frame with the"
echo "    first swatch hovered; the script captures the popover resting only."
echo "VERK_12STATES_DONE"