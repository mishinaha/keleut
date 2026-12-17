#!/bin/bash
# r.sh FILE... : check with both, run with keleut interp, emit-kir+verify when ok
B=/home/sumito3478/keleut-runs/261216-plan/bin-v5
for f in "$@"; do
 k=$(timeout 20 $B/keleut check "$f" 2>&1); ks=$?
 d=$(timeout 20 $B/diktor --type-check "$f" 2>&1); ds=$?
 echo "## $(basename $f) check=$ks/$ds"
 [ "$k" != "$d" ] || [ $ks != $ds ] && { echo "!!! DIFF-CHECK"; echo "D: $d"; }
 echo "$k" | tail -${N:-8}
 if [ $ks = 0 ]; then
  o=$(timeout 20 $B/keleut run --backend interp "$f" 2>&1); s=$?
  p=$(timeout 20 $B/diktor "$f" 2>&1); ps=$?
  echo "run=$s/$ps: $(echo "$o" | tail -6)"
  [ "$o" != "$p" ] || [ $s != $ps ] && { echo "!!! DIFF-RUN"; echo "D: $p"; }
  timeout 20 $B/keleut emit-kir -o /home/sumito3478/keleut-runs/261217-review/wf/rows/t.kir "$f" >/dev/null 2>&1; timeout 20 $B/keleut kir verify /home/sumito3478/keleut-runs/261217-review/wf/rows/t.kir 2>&1 || echo "!!! KIR"
 fi
done
