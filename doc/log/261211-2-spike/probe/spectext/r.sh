#!/bin/sh
# usage: r.sh FILE [extra diktor args]  -- runs diktor and keleut run, prints output and exit codes
R=REPO
f=$1; shift
echo "=== $f"
timeout 20 $R/diktor/_build/install/default/bin/diktor "$@" "$f" > "$f.dout" 2>&1; d=$?
if [ "$1" = "--type-check" ]; then timeout 20 $R/rustkeleut/target/release/keleut check "$f" > "$f.kout" 2>&1; k=$?
else timeout 20 $R/rustkeleut/target/release/keleut run "$@" "$f" > "$f.kout" 2>&1; k=$?; fi
head -c 1500 "$f.dout"
if cmp -s "$f.dout" "$f.kout"; then echo "[diktor=$d keleut=$k same-output]"; else echo "[diktor=$d keleut=$k OUTPUT DIFFERS]"; head -c 800 "$f.kout"; fi
