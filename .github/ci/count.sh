#!/bin/bash
# 試験の数と失敗を、ログから注記として出す。
#   count.sh cargo LOG      cargo test のログ
#   count.sh kconform LOG   kconform のログ
set -u
kind=${1:-}; log=${2:-}
[ -f "$log" ] || { echo "::warning::ログがない: $log"; exit 0; }
name="${GITHUB_JOB:-} ${MEM_NAME:-}"
case "$kind" in
  cargo)
    grep -h '^test result:' "$log" |
      awk -v n="$name" '{p+=$4; f+=$6; i+=$8} END {printf "::notice::試験の数 %s: passed=%d failed=%d ignored=%d\n", n, p, f, i}'
    grep -hE '^test .* \.\.\. FAILED$' "$log" | sort -u | head -50 | sed 's/^/::error::/'
    ;;
  kconform)
    grep -h '^kconform: ペア' "$log" | sed "s|^|::notice::$name: |"
    grep -hE '^(失敗|差分): ' "$log" | head -50 | sed 's/^/::error::/'
    ;;
  *) echo "usage: count.sh cargo|kconform LOG" >&2; exit 64 ;;
esac
exit 0
