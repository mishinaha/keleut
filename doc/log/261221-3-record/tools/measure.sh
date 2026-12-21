#!/bin/sh
# 使い方: measure.sh WT TOKENS   例: measure.sh p1 1c  /  measure.sh base ""
# 版 (WT のバイナリ, KSPIKE=TOKENS) を測り、out-NAME/ に書く。NAME は TOKENS の , を - に替えたもの(空なら WT)。
S=$HOME/keleut-runs/261221-spike; T=$S/tools
WT=$1; KS=$2; NAME=$(echo "${KS:-$WT}" | tr ',' '-'); O=$S/out-$NAME; mkdir -p "$O"
if [ -n "$KS" ]; then export KSPIKE="$KS"; else unset KSPIKE; fi
echo "$WT $(cat $S/bin-$WT/rev | tr '\n' ' ') KSPIKE=$KS" > "$O/version.txt"
$T/req.sh $WT runtest "$KS" > /dev/null; cp "$(ls -t $S/q/$WT-runtest-*.out | head -1)" "$O/runtest.diff"
python3 $T/corpus.py $S/bin-$WT/diktor "$O/corpus.json" > "$O/corpus.txt"
python3 $T/cmp.py $S/out-base/corpus.json "$O/corpus.json" -v > "$O/corpus-cmp.txt"
python3 $T/corpus.py $S/bin-$WT/diktor "$O/bundle.json" --corpus $S/bundle > /dev/null
python3 $T/pairs.py "$O/bundle.json" > "$O/pairs.txt"
python3 $T/cmp.py $S/out-base/bundle.json "$O/bundle.json" -v > "$O/bundle-cmp.txt"
# tr.sh は out-WT ではなく out-NAME に書かせる
TRNAME=$NAME $T/tr.sh $WT > "$O/tr.txt" 2>&1
grep -c "^File" "$O/runtest.diff" > "$O/runtest-files.txt"; cat "$O/corpus.txt"; grep -v "^   " "$O/corpus-cmp.txt"; cat "$O/pairs.txt"; grep -A99 "^==" "$O/tr.txt" | grep -v "^種類"
