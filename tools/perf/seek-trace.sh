#!/usr/bin/env bash
# Seek latency trace (TD-SEEK-LATENCY, docs/perf/seek.md).
# Usage: tools/perf/seek-trace.sh <nfview> <runs> <out dir> [script]
# Each run: wait until the 1-minute load is < 4, take the shared perf lock, check the load
# again, run test-seek with NFVIEW_SEEK_TRACE=1 under tools/headless.sh of the main tree.
# Writes <out dir>/run<N>.log (stdout + stderr) with "load before/after" lines.
# Summary: python3 -I tools/perf/seek-trace-sum.py <out dir>/run*.log
set -euo pipefail
bin=$(realpath "$1"); runs=$2; out=$3
script=${4:-'3:seek=96;10:seek=400;17:seek=716;24:quit'}
headless=/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh
lock=/home/foxdie/.cache/nfperf.lock
mkdir -p "$out"
load1() { cut -d' ' -f1 /proc/loadavg; }
low() { awk -v l="$(load1)" 'BEGIN{exit !(l < 4)}'; }
i=1
while [ "$i" -le "$runs" ]; do
  until low; do sleep 30; done
  log=$out/run$i.log
  # Exit 3 inside the lock: the load went up meanwhile; wait and try again.
  if flock "$lock" bash -c '
      awk -v l="$(cut -d" " -f1 /proc/loadavg)" "BEGIN{exit !(l < 4)}" || exit 3
      { echo "load before: $(cat /proc/loadavg)"
        NFVIEW_SEEK_TRACE=1 "$1" "$2" test-seek "$3" 2>&1 || echo "rc=$?"
        echo "load after: $(cat /proc/loadavg)"; } > "$4"
    ' _ "$headless" "$bin" "$script" "$log"; then
    echo "run $i: $(grep -c '^\[seek-trace\]' "$log") traces, $(head -1 "$log")"
    i=$((i + 1))
  else
    rc=$?; [ "$rc" -eq 3 ] || exit "$rc"
  fi
done
