#!/bin/bash
# sweep_stale の回帰。存在しない PID(i32::MAX)の名前のディレクトリを、新しいもの、古いもの、未来の時刻のもので置き、wasm を 1 本走らせる。
# 直した後の期待: old だけが消え、new と future と other-old が残る。
K=${K:-<repo>/rustkeleut/target/release/keleut}
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
P=2147483647
mkdir "$T/keleut-wasm-$P-0-1" "$T/keleut-wasm-$P-0-2" "$T/keleut-wasm-$P-0-3" "$T/other-old"
touch -d '1 hour ago' "$T/keleut-wasm-$P-0-2" "$T/other-old"
touch -d '1 hour' "$T/keleut-wasm-$P-0-3"
echo 'echoln("hi")' > "$T/hi.kel"
TMPDIR=$T timeout 60 "$K" run --backend wasm --max-depth 1000 "$T/hi.kel"; echo "rc=$?"
for d in "new 1" "old 2" "future 3"; do set -- $d; [ -d "$T/keleut-wasm-$P-0-$2" ] && echo "$1: 残る" || echo "$1: 消えた"; done
[ -d "$T/other-old" ] && echo "other-old: 残る"
ls "$T" | wc -l
