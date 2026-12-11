#!/bin/sh
# usage: run.sh NAME...  (NAMEa.kel / NAMEb.kel)
D=REPO/diktor/_build/install/default/bin/diktor
K=REPO/rustkeleut/target/release/keleut
cd "$(dirname "$0")"
for n in "$@"; do
  for s in a b; do
    f=$n$s.kel
    [ -f $f ] || continue
    o=$(timeout 20 $D $f 2>&1); r=$?
    o2=$(timeout 20 $K run $f 2>&1); r2=$?
    echo "== $f diktor rc=$r: $(echo "$o" | head -3 | tr '\n' '|')"
    echo "   $f keleut rc=$r2: $(echo "$o2" | head -3 | tr '\n' '|')"
  done
done
