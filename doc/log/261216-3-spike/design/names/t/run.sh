#!/bin/sh
# usage: run.sh FILE.kel...  D と K(interp)の出力を 1 行にして比べる
D=<repo>/diktor/_build/install/default/bin/diktor
K=<repo>/rustkeleut/target/release/keleut
for f in "$@"; do
a=$( (ulimit -v 12000000; timeout 20 $D $f 2>&1; echo "rc=$?")|tr '\n' '|')
b=$( (ulimit -v 12000000; timeout 20 $K run --backend interp $f 2>&1; echo "rc=$?")|tr '\n' '|')
if [ "$a" = "$b" ]; then echo "$f [DK] $a"; else echo "$f [D] $a"; echo "$f [K] $b"; fi; done
