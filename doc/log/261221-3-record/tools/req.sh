#!/bin/sh
# 使い方: req.sh WT build|runtest|viair [KSPIKE]
# ビルドの窓口に頼み、終わるまで待つ。出力の全文は q/ID.out に残る。
S=$HOME/keleut-runs/261221-spike
n="$1-$2-$$-$(date +%s)"
echo "$1 $2 $3" > "$S/q/$n.tmp" && mv "$S/q/$n.tmp" "$S/q/$n.req"
i=0
while [ ! -e "$S/q/$n.done" ]; do sleep 1; i=$((i+1)); if [ $i -gt 3000 ]; then echo "req.sh: timeout"; exit 99; fi; done
c=$(cat "$S/q/$n.done")
echo "exit=$c full output: $S/q/$n.out ($(wc -l < "$S/q/$n.out") lines)"
grep -v 'Warning 60\|parser.mly", line 90' "$S/q/$n.out" | head -${REQ_HEAD:-120}
exit "$c"
