#!/bin/sh
# usage: run.sh BIN file...
B=$1; shift
for f in "$@"; do echo "== $f"; timeout 20 $B $f 2>&1 | head -8; done
