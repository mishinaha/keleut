#!/bin/bash
# ツールを入れる。引数は入れるものの名前である。
#   llvm-dev  LLVM 22 の開発用パッケージ(llvm-sys がリンクする)
#   llvm-run  LLVM 22 の共有ライブラリだけ(keleut を動かすジョブ)
#   clang     rtcore をコンパイルする clang、llvm-ar、wasm-ld(23 系)
#   rust      Rust の決まった版と clippy、rustfmt
# 版は手元の機械とそろえてある。
set -euo pipefail

pkgs=()
need_apt=false
for a in "$@"; do
  case "$a" in
    llvm-dev) pkgs+=(llvm-22-dev); need_apt=true ;;
    llvm-run) pkgs+=(libllvm22); need_apt=true ;;
    clang) pkgs+=(clang-23 lld-23 llvm-23); need_apt=true ;;
    rust) ;;
    *) echo "setup.sh: 知らない名前: $a" >&2; exit 64 ;;
  esac
done

if $need_apt; then
  # 取得の失敗に備えて、3 回まで試す。
  for i in 1 2 3; do
    if curl -fsSL --retry 3 https://apt.llvm.org/llvm-snapshot.gpg.key |
      sudo tee /etc/apt/trusted.gpg.d/apt.llvm.org.asc > /dev/null; then
      break
    fi
    [ "$i" = 3 ] && exit 1
    sleep 10
  done
  {
    echo "deb https://apt.llvm.org/noble/ llvm-toolchain-noble-22 main"
    echo "deb https://apt.llvm.org/noble/ llvm-toolchain-noble-23 main"
  } | sudo tee /etc/apt/sources.list.d/apt-llvm-org.list > /dev/null
  for i in 1 2 3; do
    if sudo apt-get update -q &&
      sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends "${pkgs[@]}"; then
      break
    fi
    [ "$i" = 3 ] && exit 1
    sleep 20
  done
fi

for a in "$@"; do
  if [ "$a" = rust ]; then
    rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --component clippy,rustfmt
  fi
done
