#!/bin/bash
# 使い方: run.sh [NAME...]  環境変数 D、K で処理系を、KINDS で経路を選ぶ。
# 診断の <値> のバイト数、先頭と末尾、標準出力、終了コードを 1 行ずつ出す。wasm は直列で走る。
D=${D:-<repo>/diktor/_build/install/default/bin/diktor}
K=${K:-<repo>/rustkeleut/target/release/keleut}
KINDS=${KINDS:-"D ir interp jit wasm"}; T=${T:-60}; U=${U:-12000000}
here=$(cd "$(dirname "$0")" && pwd); tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
[ $# = 0 ] && set -- $(cd "$here" && ls *.kel | sed 's/\.kel$//')
for n in "$@"; do f=$here/$n.kel
for k in $KINDS; do
  case $k in
  D) (ulimit -v $U; timeout $T "$D" "$f") ;;
  ir) (ulimit -v $U; "$D" --emit-ir "$tmp/x.kir" "$f" 2>/dev/null; timeout $T "$D" --run-ir "$tmp/x.kir") ;;
  interp|jit) (ulimit -v $U; timeout $T "$K" run --backend $k "$f") ;;
  wasm) timeout $T "$K" run --backend wasm "$f" ;;
  esac >"$tmp/out" 2>"$tmp/err"; rc=$?
  python3 - "$n" "$k" "$rc" "$tmp" <<'P'
import sys,re
n,k,rc,t=sys.argv[1:]
o=open(t+'/out','rb').read(); e=open(t+'/err','rb').read()
r=[]
for l in e.split(b'\n'):
    m=re.match('(?:実行時エラー: |cancel 節で例外が抑制されました: )(?:パターンに値が一致しません: |match のどの節にも一致しません: |handle のどの節にも一致しません: )?'.encode(),l)
    if m:
        v=l[m.end():]; r.append('%d %s .. %s'%(len(v),v[:30].decode('utf8','replace'),v[-40:].decode('utf8','replace')))
print(n,k,'rc='+rc,'out=%r'%o[:60].decode('utf8','replace'),' | '.join(r) or 'なし')
P
done; done
