#!/bin/bash
# usage: run.sh "<prelude opts>" user.kel [short]
R=REPO
K=$R/rustkeleut/target/release/keleut
D=$R/diktor/_build/install/default/bin/diktor
P="$1"; U="$2"
T=/tmp/claude-1000/bs-$$.kir
r() { echo "--- ${*/$R\/*\/}"; timeout 20 "$@" 2>&1 | head -c 400; echo "[exit ${PIPESTATUS[0]}]"; }
r $K check $P $U
r $K run --backend interp $P $U
r $K run --backend jit --tier jit-only $P $U
r $K run --backend wasm $P $U
r $D --type-check $P $U
r $D $P $U
timeout 20 $D $P --emit-ir $T $U 2>&1 | head -c 300; echo "[diktor emit-ir exit ${PIPESTATUS[0]}]"
r $D --run-ir $T
r $K run --backend interp $T
timeout 20 $K emit-kir $P -o $T.2 $U 2>&1 | head -c 300; echo "[keleut emit-kir exit ${PIPESTATUS[0]}]"; cmp $T $T.2 && echo KIR-identical
rm -f $T $T.2
