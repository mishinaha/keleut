#!/bin/bash
K=$HOME/keleut-runs/261216-plan/bin-v5/keleut; D=$HOME/keleut-runs/261216-plan/bin-v5/diktor
for f in "$@"; do echo "##### $f"; timeout 20 $K run --backend interp $f 2>&1 | head -c 1500; echo "[K rc=${PIPESTATUS[0]}]"; timeout 20 $D $f > /tmp/claude-1000/s/057666875882/scratchpad/d.out 2>&1; rc=$?; timeout 20 $K run --backend interp $f > /tmp/claude-1000/s/057666875882/scratchpad/k.out 2>&1; cmp -s /tmp/claude-1000/s/057666875882/scratchpad/[dk].out && echo "[D same rc=$rc]" || { echo "[D DIFF rc=$rc]"; head -c 800 /tmp/claude-1000/s/057666875882/scratchpad/d.out; }; done
