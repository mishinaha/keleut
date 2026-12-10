#!/bin/bash
R=REPO; K=$R/rustkeleut/target/release/keleut; D=$R/diktor/_build/install/default/bin/diktor
q() { echo "--- $*" | sed "s#$R/[a-z/_]*/##"; timeout 20 "$@" 2>&1 | head -c 500; echo "[exit ${PIPESTATUS[0]}]"; }
echo "===== $1 / $2: $(tr '\n' ';' < $1)"; 
[ -n "$3" ] || { q $K check --prelude $1 $2; q $D --type-check --prelude $1 $2; }
q $K run --backend interp --prelude $1 $2; q $K run --backend wasm --prelude $1 $2; q $D --prelude $1 $2; q $D --via-ir --prelude $1 $2
