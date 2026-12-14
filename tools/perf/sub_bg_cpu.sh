#!/usr/bin/env bash
# DEF-SUB-BG: CPU of test-play with English subtitles shown, for two omniplay binaries (A then B).
# Run it through tools/lowload.sh (it takes the measurement lock):
#   tools/lowload.sh -- tools/perf/sub_bg_cpu.sh <binary A> <binary B> [out_dir]
# Each binary: test-play on the headless display, seek to 100 s (the English cues start at 107 s),
# then tools/measure.sh for 60 s from t=5 s, then Q. Box opacity: default (0, with shadow).
# Binary paths are run as given; use ./target/release/omniplay for the worktree build.
set -euo pipefail
HEADLESS=${HEADLESS:-/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh}
MEASURE=${MEASURE:-/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/measure.sh}
out=${3:-.}
for bin in "$1" "$2"; do
  name=$(basename "$bin")
  NFVIEW_SUB_LANG=en NFVIEW_UI_SCRIPT="1:seek=100;70:key=q" \
    "$HEADLESS" "$bin" test-play 200 2>"$out/cpu-$name.log" >/dev/null &
  pid=$!
  sleep 5
  # Pattern: the binary path at the start of the command line (headless.sh execs it).
  echo "== $bin"
  "$MEASURE" "^$(printf '%s' "$bin" | sed 's/[.[\*^$]/\\&/g') test-play" 60
  wait "$pid" || echo "exit $?"
  grep -c '\[ui\].*subtitles=en shown' "$out/cpu-$name.log" | sed 's/^/subtitles shown lines: /'
done
