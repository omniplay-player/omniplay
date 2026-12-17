#!/usr/bin/env bash
# Seek latency trace (TD-SEEK-LATENCY, docs/perf/seek.md).
# Usage: tools/perf/seek-trace.sh <omniplay> <runs> <out dir> [script]
# Each run goes through tools/lowload.sh (lock $HOME/.cache/nfperf.lock, load < 4 for
# 30 s) and runs test-seek with NFVIEW_SEEK_TRACE=1 under tools/headless.sh of the main tree.
# A run with lowload=0 is kept as <out dir>/rejected<N>.log and run again; <runs> runs with
# lowload=1 go to <out dir>/run<N>.log (stdout + stderr, the lowload line last).
# Summary: python3 -I tools/perf/seek-trace-sum.py <out dir>/run*.log
set -euo pipefail
bin=$(realpath "$1"); runs=$2; out=$3
script=${4:-'3:seek=96;10:seek=400;17:seek=716;24:quit'}
main=$(dirname "$(git -C "$(dirname "$0")" rev-parse --path-format=absolute --git-common-dir)")
mkdir -p "$out"
i=1 rej=0
while [ "$i" -le "$runs" ]; do
  log=$out/run$i.log
  rc=0
  NFVIEW_SEEK_TRACE=1 "$main/tools/lowload.sh" --max 4 -- "$main/tools/headless.sh" "$bin" test-seek "$script" > "$log" 2>&1 || rc=$?
  [ "$rc" -ne 124 ] || { echo "run $i: lowload timeout, trying again"; continue; }
  line=$(grep '^lowload:' "$log" || true)
  if [[ $line == *lowload=1* ]]; then
    echo "run $i: rc=$rc $(grep -c '^\[seek-trace\]' "$log") traces, $line"
    i=$((i + 1))
  else
    rej=$((rej + 1))
    mv "$log" "$out/rejected$rej.log"
    echo "run $i rejected: rc=$rc ${line:-no lowload line}"
  fi
done
