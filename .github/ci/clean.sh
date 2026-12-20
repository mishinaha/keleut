#!/bin/bash
# 検査が作業ツリーを書き換えていないことを確かめる。
set -u
# _opam は、setup-ocaml が作業ツリーの直下に作るスイッチである。
out=$( { git status --short -- . ":(exclude)_opam"; git -C diktor status --short; } 2>&1 )
if [ -n "$out" ]; then
  echo "$out"
  echo "::error::作業ツリーが変わっている"
  exit 1
fi
echo "作業ツリーは変わっていない"
