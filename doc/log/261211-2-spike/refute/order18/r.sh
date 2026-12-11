#!/bin/sh
# usage: r.sh file...   runs diktor and keleut on each
D=REPO/diktor/_build/install/default/bin/diktor
K=REPO/rustkeleut/target/release/keleut
S=HOME/keleut-runs/261211-spike/s42/_build/install/default/bin/diktor
for f in "$@"; do
  o=$(timeout 20 $D "$f" 2>&1); c=$?
  echo "[$f] diktor($c): $o"
  o2=$(timeout 20 $K run --backend interp "$f" 2>&1); c2=$?
  if [ "$o" != "$o2" ] || [ $c != $c2 ]; then echo "[$f] keleut($c2): $o2"; fi
  if [ -n "$S42" ]; then o3=$(timeout 20 $S "$f" 2>&1); c3=$?; echo "[$f] s42($c3): $o3"; fi
done
