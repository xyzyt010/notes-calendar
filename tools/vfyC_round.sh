#!/bin/bash
# vfyC_round.sh <round> - capture+compare one full calendar round, RETRYING the
# capture until every frame verifies.
#
# The Year pill is intermittently unreachable in the harness (see the note in
# vfyC_nativecap.sh): roughly one round in three leaves 13-year.png
# byte-identical to 12-week.png.  vfyC_nativecap.sh reports that loudly, so this
# wrapper simply re-runs the capture until the report is clean, instead of
# scoring a duplicate frame against the deployed app's year view.
#
#   vfyC_round.sh <round> [max-tries]
set -u
N="${1:-1}"
MAX="${2:-5}"
ok=""
for try in $(seq 1 "$MAX"); do
  echo "--- capture try $try ---"
  bash /tmp/vfyC_nativecap.sh "$N" > /tmp/vfyC-round-${N}.log 2>&1
  python3 /tmp/vfyC_webcap.py "$N" > /tmp/vfyC-webround-${N}.log 2>&1
  if grep -aq "byte-identical" /tmp/vfyC-round-${N}.log; then
    echo "  try $try: a frame failed verification - retrying"
    continue
  fi
  ok="yes"
  echo "  try $try: all frames verified"
  break
done
[ -z "$ok" ] && echo "  WARNING: never verified after $MAX tries"
echo "--- comparison, native r$N vs web r$N ---"
python3 /tmp/vfyC_cmp.py --native "$N" --web "$N" 2>&1 | grep -a "sizes"
echo VFYC_ROUND_${N}_DONE
