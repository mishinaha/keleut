#!/bin/bash
# 使い方: check.sh D 処理系   (Diktor)  /  check.sh K 処理系 [バックエンド]  (keleut。既定は interp)
# t/*.exp と、標準出力と標準エラー出力を合わせたもの + 終了コードを比べる。
kind=$1; bin=$(realpath "$2"); be=${3:-interp}
cd "$(dirname "$0")/t" || exit 2
ulimit -S -v unlimited 2>/dev/null; [ "$be" = wasm ] || ulimit -v 12000000
run() {
  local o=(); case $1 in c11_*) o=(--prelude prel.prelude);; esac
  if [ "$kind" = D ]; then timeout 20 "$bin" "${o[@]}" "$1"; else timeout 60 "$bin" run --backend "$be" "${o[@]}" "$1"; fi 2>&1; echo "exit: $?"
}
ng=0; n=0
for f in [rdqc][0-9]*.kel; do
  n=$((n+1)); run "$f" > ${TMPDIR:-/tmp}/opname.$$
  cmp -s ${TMPDIR:-/tmp}/opname.$$ "${f%.kel}.exp" || { ng=$((ng+1)); echo "NG $f"; diff "${f%.kel}.exp" ${TMPDIR:-/tmp}/opname.$$; }
done
if [ "$kind" = D ]; then timeout 20 "$bin" --repl < repl.txt; else timeout 20 "$bin" repl < repl.txt; fi > ${TMPDIR:-/tmp}/opname.$$ 2>&1
n=$((n+1)); cmp -s ${TMPDIR:-/tmp}/opname.$$ repl.exp || { ng=$((ng+1)); echo "NG repl"; diff repl.exp ${TMPDIR:-/tmp}/opname.$$; }
rm -f ${TMPDIR:-/tmp}/opname.$$; echo "$n 本中 NG $ng"; [ $ng = 0 ]
