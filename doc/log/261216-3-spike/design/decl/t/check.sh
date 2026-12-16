#!/bin/bash
# 使い方: check.sh CMD [ARG...]   (例: check.sh $D、check.sh $K run --backend interp)
cd "$(dirname "$0")" || exit 1
ng=0
for f in *.kel; do
  out=$( (ulimit -v 12000000; timeout 20 "$@" "$f") 2>&1; echo "[exit $?]")
  [ "$out" = "$(cat "${f%.kel}.exp")" ] || { ng=$((ng+1)); echo "NG $f"; diff <(echo "$out") "${f%.kel}.exp"; }
done
echo "NG: $ng"
[ $ng = 0 ]
