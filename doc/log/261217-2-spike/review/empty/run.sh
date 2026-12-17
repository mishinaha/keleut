#!/bin/bash
# 使い方: run.sh FILE...
B=$HOME/keleut-runs/261216-plan/bin-v5
for f in "$@"; do
echo "=== $f"; cat "$f"; 
echo "--- keleut check --strict"; timeout 20 $B/keleut check --strict-exhaustive $f 2>&1; echo "exit $?"
echo "--- diktor --type-check --strict"; timeout 20 $B/diktor --strict-exhaustive --type-check $f 2>&1; echo "exit $?"
done
