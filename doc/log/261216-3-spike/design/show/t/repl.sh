#!/bin/bash
# REPL の期待: 行ごとのバイト数と先頭 50 バイトを書く。WHO=D か K
D=${D:-<repo>/diktor/_build/install/default/bin/diktor}
K=${K:-<repo>/rustkeleut/target/release/keleut}
here=$(cd "$(dirname "$0")" && pwd); ulimit -v ${U:-4000000}
case ${WHO:-K} in D) timeout 60 "$D" --repl ;; K) timeout 60 "$K" repl ;; esac < "$here/repl.in" 2>&1 | LC_ALL=C awk '{print length($0), substr($0,1,50)}'
echo "rc=${PIPESTATUS[0]}"
