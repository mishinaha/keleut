#!/bin/sh
# 使い方: D=diktor のパス K=keleut のパス sh run.sh
# 各 .kel を両方の実装で型検査(keep_distinct と run_cx は実行)し、.exp と比べる
cd "$(dirname "$0")" || exit 1
ulimit -v 12000000
D=${D:-$HOME/repo/keleut/diktor/_build/install/default/bin/diktor}
K=${K:-$HOME/repo/keleut/rustkeleut/target/release/keleut}
for e in *.exp; do
  n=${e%.exp}
  case $n in
    keep_distinct|run_cx) a=$(timeout 60 "$D" $n.kel 2>&1); b=$(timeout 60 "$K" run $n.kel 2>&1) ;;
    *) a=$(timeout 60 "$D" --type-check $n.kel 2>&1); b=$(timeout 60 "$K" check $n.kel 2>&1) ;;
  esac
  w=$(cat $e)
  [ "$a" = "$w" ] && ra=ok || ra=NG
  [ "$b" = "$w" ] && rb=ok || rb=NG
  echo "$n diktor=$ra keleut=$rb"
  [ -n "$V" ] && [ $ra = NG ] && { printf '%s\n' "$a" | diff $e - ; }
done
# --strict-exhaustive の終了コード。直した後はどちらも 1
printf 'let f(x: Int32): Int32 = x match { case 0b0 => 1 case 0 => 2 case _ => 3 }\n' > strict1.tmp.kel
printf 'let f(x: Float64): Int32 = x match { case 1.0 => 1 case 1f64 => 2 case _ => 3 }\n' > strict2.tmp.kel
for s in strict1 strict2; do
  "$D" --type-check --strict-exhaustive $s.tmp.kel > /dev/null 2>&1; a=$?
  "$K" check --strict-exhaustive $s.tmp.kel > /dev/null 2>&1; echo "$s diktor=$a keleut=$? (期待 1)"
done
rm -f strict1.tmp.kel strict2.tmp.kel
