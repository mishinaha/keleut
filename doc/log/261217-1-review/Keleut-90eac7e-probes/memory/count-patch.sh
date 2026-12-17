#!/bin/bash
set -euo pipefail
src=$(realpath "${1:?usage: bash count-patch.sh path-to-keleut-repository inputs.kel...}")
shift
dep="$src/rustkeleut/target/release/deps"
kir=$(find "$dep" -name 'libkir-*.rlib' -print -quit)
if [ -z "$kir" ]; then echo 'build RustKeleut in release mode first' >&2; exit 1; fi
dir=$(cd "$(dirname "$0")" && pwd)
workdir=$(mktemp -d)
trap 'rm -rf "$workdir"' EXIT
cp -R "$src/rustkeleut/crates/keleut-front/src" "$workdir/src"
patch -s -d "$workdir" -p4 < "$dir/reclose-counter.patch"
rustc --crate-name probe --edition=2024 --crate-type bin -C opt-level=1 --extern kir="$kir" -L dependency="$dep" "$workdir/src/lib.rs" -o "$workdir/counts"
"$workdir/counts" "$@"
