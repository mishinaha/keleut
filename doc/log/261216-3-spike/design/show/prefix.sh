#!/bin/bash
# いまの処理系の <値> が、model.py の打ち切った表記(印を除く)で始まるかを確かめる(いま終わる入力だけ)
cd "$(dirname "$0")"; R=~/repo/keleut
D=$R/diktor/_build/install/default/bin/diktor; K=$R/rustkeleut/target/release/keleut
for n in dag3 dag16 dag20 lin1000 lin40000 str_fit str_over esc2 esc2b esc4 int_mid arr1m marr ref clo rec_order args9; do
 for k in D interp; do
  f=t/$n.kel; [ $n = args9 ] && f=t/args9.kir
  if [ $k = D ]; then o=; [ $n = args9 ] && o=--run-ir; (ulimit -v 12000000; timeout 60 $D $o $f </dev/null 2>tmp/pe >/dev/null)
  else (ulimit -v 12000000; timeout 60 $K run --backend interp $f </dev/null 2>tmp/pe >/dev/null); fi
  python3 - $n $k <<'P'
import sys; sys.path.insert(0,'.'); import model as m
n,k=sys.argv[1:]
v=m.cases[n]
if n=='rec_order' and k=='D': v=m.Tup(m.Rec(b=b'b'*32768,a=b'a'*32768),1)
s=m.show(v); cut=s.endswith(m.CUT)
l=[x for x in open('tmp/pe','rb').read().split(b'\n') if x.startswith('実行時エラー: '.encode())][-1]
r=l.split('一致しません: '.encode(),1)[1].removeprefix(b'Two.b2')
full=m.show(v,1<<60) == r
print(n,k,'OK' if full and (r.startswith(s[:-len(m.CUT)]) if cut else r==s) else 'NG')
P
 done; done
