#!/bin/bash
# メモリの使用量を測る。
#   memwatch.sh start       5 秒おきに /proc/meminfo を $RUNNER_TEMP/mem.log に書く
#   memwatch.sh report      最大の使用量を注記として出す
set -u
log=${RUNNER_TEMP:-/tmp}/mem.log
case "${1:-}" in
  start)
    nohup bash -c '
      while :; do
        awk -v t="$(date +%s)" '"'"'
          /^MemTotal:/ {mt=$2} /^MemAvailable:/ {ma=$2}
          /^SwapTotal:/ {st=$2} /^SwapFree:/ {sf=$2}
          END {print t, mt-ma, st-sf}'"'"' /proc/meminfo
        sleep 5
      done' > "$log" 2>/dev/null &
    ;;
  report)
    [ -s "$log" ] || { echo "::warning::メモリの記録がない"; exit 0; }
    awk -v job="${GITHUB_JOB:-}" -v name="${MEM_NAME:-}" '
      {if ($2 > m) m = $2; if ($3 > s) s = $3; n++}
      END {printf "::notice::メモリ %s %s: 使用の最大 %d MiB、スワップの最大 %d MiB(%d 回の採取)\n", job, name, m/1024, s/1024, n}' "$log"
    ;;
  *) echo "usage: memwatch.sh start|report" >&2; exit 64 ;;
esac
