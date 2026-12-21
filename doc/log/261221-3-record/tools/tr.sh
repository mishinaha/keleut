#!/bin/sh
# 使い方: tr.sh BRANCH [TAG [CORPUS [PRELUDE]]]  変換の試験を、版 BRANCH に掛ける。
S=$HOME/keleut-runs/261221-spike
B=$1; TAG=${2:-std}; C=${3:-$S/corpus}; P=${4:-$S/wt-$B/lib/prelude.kel}; N=${TRNAME:-$B}
O=$S/out-$N/tr-$TAG; mkdir -p "$O"
bin=$S/bin-$B/diktor
run() { # name env args...
  n=$1; e=$2; shift 2
  w=$O/work-$n; rm -rf "$w"; mkdir -p "$w"
  TR_EXCL=$e python3 $S/tools/transform.py --impl "$bin" --work "$w" --corpus "$C" --prelude "$P" --jobs 8 "$@" > "$O/$n.txt" 2>&1
  echo "$n exit=$?" >> "$O/summary.txt"
}
: > "$O/summary.txt"
for s in 1 2 3; do run all-s$s both --seed $s; done
for e in none heap row; do for s in 1 2 3; do run excl-$e-s$s $e --seed $s --only swap --only rec; done; done
for f in rename label cond1 cond2 cond3 group; do run fault-$f both --seed 1 --fault $f; done
cd "$O"; for f in all-s*.txt excl-*.txt; do echo "== $f"; grep -c '^違い' $f; sed -n '/^種類/,$p' $f; done > table.txt
for f in fault-*.txt; do echo "$f: $(grep -c '^違い' $f)"; done >> table.txt
cat summary.txt | tr '\n' ' '; echo; cat table.txt
