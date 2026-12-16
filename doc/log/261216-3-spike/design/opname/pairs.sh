#!/bin/bash
# §18.2 の条件 4 を削れるかを確かめる台本。
#
# 使い方: pairs.sh 試作の-diktor [出力の一覧]
#   例: pairs.sh ~/keleut-runs/261216-plan/copies/opname/_build/install/default/bin/diktor pairs-new.out
#
# doc/log/261211-2-spike の下の Xa.kel と Xb.kel の組をすべて Diktor で実行し、次のどれかに分ける。
#   both-rejected-amb : 両方とも「操作 … は複数のエフェクト(…)に属します」で拒否
#   one-rejected      : 片方だけ型検査で拒否
#   both-rejected     : 両方とも拒否(上を除く)
#   same              : 両方受理で、標準出力と終了コードが同じ
#   differ            : 両方受理で、標準出力か終了コードが違う  ← 見るのはここ
# 続けて、レビューと digest の例(eff1/eff2、i1/i2、closedA/closedB)を見る。
#
# 判定: differ に残る組が、下の KNOWN の 13 組以外に 1 つもなければ、条件 4 を削れる。
# KNOWN の組は、条件 1 か再帰群の除外に当たる(または並べ替えの組でない)ことを、入力を読んで確かめてある(report.md の 1.5)。
# 起点の比較: いまの処理系(diktor c27679c)で走らせると differ は 59 になる(pairs.out の行数と同じ)。
set -u
bin=$(realpath "$1"); out=${2:-/dev/stdout}
S=${S:-$HOME/repo/keleut/doc/log/261211-2-spike}; O=${O:-$HOME/keleut-runs/261216-review}
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
KNOWN="recheck/g18b/L01 recheck/g18b/L03 recheck/g18b/S1 recheck/g18b/b01 recheck/g18b/c01 recheck/g18b/k01 recheck/g18b/k02 recheck/g18b/v04 refute/verify-spec/s4 weak18/rec/d10 weak18/rec/d11 weak18/rec/d17 weak18/types/t33"
AMB='は複数のエフェクト(.*)に属します|この位置の行に現れる複数のエフェクト'
one() { # $1=ファイル $2=結果の接頭辞
  ( cd "$(dirname "$1")" && ulimit -v 12000000
    timeout 20 "$bin" --type-check "$(basename "$1")" > "$2.tc" 2>&1; echo $? > "$2.tcx"
    timeout 20 "$bin" "$(basename "$1")" > "$2.o" 2> "$2.e"; echo $? > "$2.x" )
}
class() { # $1 $2=2 つのファイル
  one "$1" "$W/a"; one "$2" "$W/b"
  local ta tb; ta=$(cat "$W/a.tcx"); tb=$(cat "$W/b.tcx")
  if [ "$ta" != 0 ] && [ "$tb" != 0 ]; then
    if grep -qE "$AMB" "$W/a.tc" && grep -qE "$AMB" "$W/b.tc"; then echo both-rejected-amb; else echo both-rejected; fi
  elif [ "$ta" != 0 ] || [ "$tb" != 0 ]; then echo one-rejected
  elif cmp -s "$W/a.o" "$W/b.o" && cmp -s "$W/a.x" "$W/b.x"; then echo same
  else echo "differ $(tail -c 20 "$W/a.o" | tr '\n' ' ')/ $(tail -c 20 "$W/b.o" | tr '\n' ' ')exit $(cat "$W/a.x")/$(cat "$W/b.x")"; fi
}
: > "$W/list"
while read -r a; do
  p=${a%a.kel}; [ -f "${p}b.kel" ] || continue
  r=${p#"$S"/}; c=$(class "$a" "${p}b.kel"); k=
  case "$c" in differ*) case " $KNOWN " in *" $r "*) k=" [known]";; *) k=" [NEW]";; esac;; esac
  echo "$r $c$k" >> "$W/list"
done < <(find "$S" -name '*a.kel' | LC_ALL=C sort)
{
  cat "$W/list"
  echo "--- 集計"; awk '{print $2}' "$W/list" | sort | uniq -c
  echo "--- differ"; grep ' differ' "$W/list"
  echo "--- レビューの例(試作ではどれも both-rejected-amb か、i1/i2 は one-rejected)"
  echo "eff1/eff2 $(class "$O/main/eff1.kel" "$O/main/eff2.kel")"
  echo "i1/i2 $(class "$O/opname/t/imp/i1.kel" "$O/opname/t/imp/i2.kel")"
  echo "closedA/closedB $(class "$O/opname/t/closedA.kel" "$O/opname/t/closedB.kel")"
} > "$out"
n=$(grep -c '\[NEW\]' "$W/list")
echo "KNOWN 以外で両方受理され結果が違う組: $n" >&2
[ "$n" = 0 ]
