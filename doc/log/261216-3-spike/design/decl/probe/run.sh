#!/bin/bash
# run.sh FILE...  D と K(interp) の出力と終了コードを並べる
D=<repo>/diktor/_build/install/default/bin/diktor
K=<repo>/rustkeleut/target/release/keleut
for f in "$@"; do
  echo "=== $f"; [ -n "$SHOW" ] && cat "$f"
  d=$( (ulimit -v 12000000; timeout 20 $D $f) 2>&1; echo "[exit $?]")
  k=$( (ulimit -v 12000000; timeout 20 $K run --backend interp $f) 2>&1; echo "[exit $?]")
  echo "D: $d"; [ "$d" = "$k" ] && echo "K: 同じ" || echo "K: $k"
done
