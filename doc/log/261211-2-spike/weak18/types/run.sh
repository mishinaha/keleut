#!/bin/sh
# usage: run.sh NAME...   runs NAMEa.kel and NAMEb.kel on diktor and keleut
W=doc/log/261211-2-spike/weak18/types
DK=REPO/diktor/_build/install/default/bin/diktor
KL=REPO/rustkeleut/target/release/keleut
SP=HOME/keleut-runs/261211-spike/s42/_build/install/default/bin/diktor
for n in "$@"; do
  for v in a b; do
    f=$W/$n$v.kel
    o=$(timeout 20 $DK $f 2>$W/.err); c=$?
    printf '%s%s dk  exit=%s out=[%s] err=[%s]\n' "$n" "$v" "$c" "$(printf '%s' "$o" | tr '\n' '|')" "$(head -c 300 $W/.err | tr '\n' '|')"
    o=$(timeout 20 $KL run $f 2>$W/.err); c=$?
    printf '%s%s kl  exit=%s out=[%s] err=[%s]\n' "$n" "$v" "$c" "$(printf '%s' "$o" | tr '\n' '|')" "$(head -c 300 $W/.err | tr '\n' '|')"
    if [ -n "$SPIKE" ]; then
    o=$(timeout 20 $SP $f 2>$W/.err); c=$?
    printf '%s%s s42 exit=%s out=[%s] err=[%s]\n' "$n" "$v" "$c" "$(printf '%s' "$o" | tr '\n' '|')" "$(head -c 300 $W/.err | tr '\n' '|')"
    fi
  done
done
