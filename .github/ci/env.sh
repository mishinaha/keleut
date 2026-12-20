#!/bin/bash
# 環境をログに出し、ジョブに要るツールがそろっていることを確かめる。
# 引数は確かめるものの名前である。足りなければ終了コード 1 で終わる。
#   bin    受け取ったバイナリ($KBIN の keleut、kconform、diktor)
#   node   Node 26.9.0 以上
#   clang  $KELEUT_CLANG、$KELEUT_AR、$KELEUT_WASM_LD が 23 系
#   rust   rustc、cargo
#   llvm   llvm-config-22
#   ocaml  ocaml、dune、menhir
# ツールがないと何も調べずに通る試験があるので、試験の前に確かめる。
set -u

bad=0
fail() {
  echo "::error::$*"
  bad=1
}

echo "== 機械 =="
grep -E '^(MemTotal|MemAvailable|SwapTotal|SwapFree):' /proc/meminfo
echo "overcommit_memory=$(cat /proc/sys/vm/overcommit_memory) overcommit_ratio=$(cat /proc/sys/vm/overcommit_ratio)"
echo "nproc=$(nproc)"
grep -m1 'model name' /proc/cpuinfo
uname -a
df -h / /tmp "${RUNNER_TEMP:-/tmp}" 2>/dev/null
findmnt -n -o FSTYPE /tmp || true
echo "== ulimit -a =="
ulimit -a
echo "== ulimit -Ha =="
ulimit -Ha
echo "== シェルと awk =="
echo "sh=$(command -v sh) -> $(readlink -f "$(command -v sh)")"
echo "/bin/sh -> $(readlink -f /bin/sh)"
dpkg-query -W dash bash mawk gawk libc6 coreutils 2>/dev/null
echo "awk=$(command -v awk) -> $(readlink -f "$(command -v awk)")"
awk -W version 2>/dev/null | head -1 || true

echo "== ツール =="
for t in bash md5sum pgrep nm timeout python3 git cmp diff sed grep; do
  if p=$(command -v "$t"); then echo "$t=$p"; else fail "$t がない"; fi
done
python3 --version

for a in "$@"; do
  case "$a" in
    bin)
      for b in keleut kconform diktor; do
        [ -x "$KBIN/$b" ] || fail "$KBIN/$b がない"
      done
      "$KBIN/keleut" --version || fail "keleut が動かない"
      if ! "$KBIN/keleut" --version | grep -q '^backends:.* jit'; then
        fail "keleut に LLVM のバックエンドがない"
      fi
      printf 'echoln("ok")\n' > "${RUNNER_TEMP:-/tmp}/env-check.kel"
      out=$("$KBIN/diktor" "${RUNNER_TEMP:-/tmp}/env-check.kel" 2>&1) || true
      [ "$out" = ok ] || fail "diktor が動かない: $out"
      out=$("$KBIN/keleut" run "${RUNNER_TEMP:-/tmp}/env-check.kel" 2>&1) || true
      [ "$out" = ok ] || fail "keleut run が動かない: $out"
      ;;
    node)
      v=$(node --version 2>/dev/null) || v=
      echo "node=$v"
      ok=$(node -e 'const [a,b]=process.versions.node.split(".").map(Number);console.log(a>26||(a===26&&b>=9)?"yes":"no")' 2>/dev/null) || ok=no
      [ "$ok" = yes ] || fail "Node が 26.9.0 以上でない: $v"
      ;;
    clang)
      for n in KELEUT_CLANG KELEUT_AR KELEUT_WASM_LD; do
        t=${!n:-}
        v=$("$t" --version 2>&1 | grep -m1 -E "version|LLD") || v=
        echo "$n=$t: $v"
        echo "$v" | grep -Eq '(version |LLD )23\.' || fail "$n が 23 系でない: $v"
      done
      ;;
    rust)
      rustc --version || fail "rustc がない"
      cargo --version || fail "cargo がない"
      ;;
    llvm)
      v=$(llvm-config-22 --version 2>/dev/null) || v=
      echo "llvm-config-22=$v"
      [ -n "$v" ] || fail "llvm-config-22 がない"
      ;;
    ocaml)
      ocaml -version || fail "ocaml がない"
      echo "dune=$(dune --version 2>&1)"
      echo "menhir=$(menhir --version 2>&1)"
      opam list --installed --columns=name,version dune menhir sedlex 2>/dev/null || true
      command -v dune > /dev/null || fail "dune がない"
      ;;
    *) fail "env.sh: 知らない名前: $a" ;;
  esac
done

[ -f diktor/lib/prelude.kel ] || fail "diktor/lib/prelude.kel がない(サブモジュールを取得していない)"
exit $bad
