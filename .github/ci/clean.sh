#!/bin/bash
# 検査が作業ツリーを書き換えていないことを確かめる。
set -u
out=$( { git status --short; git -C diktor status --short; } 2>&1 )
if [ -n "$out" ]; then
  echo "$out"
  echo "::error::作業ツリーが変わっている"
  exit 1
fi
echo "作業ツリーは変わっていない"
