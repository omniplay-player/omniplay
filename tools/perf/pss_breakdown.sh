#!/usr/bin/env bash
# PSS breakdown by mapping source (TD-PSS-BUDGET, docs/perf/memory.md).
# Usage: tools/perf/pss_breakdown.sh <pgrep -f pattern> [seconds] [-- <command...>]
#   Without a command: measure the processes that already match the pattern.
#   With a command: start it in the background (output to $PSS_LOG, default /dev/null), wait until
#   the pattern matches, wait $PSS_WARMUP seconds (default 5), measure, then send SIGINT to the
#   command if it still runs and wait for it. headless.sh execs the program, so the command pid
#   is the program pid.
# Other agents run nfview from their own worktrees with the same relative command line. Use a
# pattern with the absolute path of this worktree's binary, e.g. "^$PWD/target/release/nfview ".
# other_nfview= counts the nfview processes that do not match: they share library pages, so they
# lower the PSS of the shared .so files.
# Runs tools/measure.sh for <seconds> (default 60) and, in parallel, reads /proc/<pid>/smaps
# 3 times (at 1/3, 2/3 and the end of the run; 20, 40, 59 s for 60 s). It sums the Pss: of each
# mapping into a category, averages the 3 samples, and compares the sum with pss_avg.
# Load gate and lock: run this script under tools/lowload.sh (it takes nfperf.lock and waits for a
# low load). Do not use a run with lowload=0 or partial=1. /proc/loadavg is printed at start and end.
# PSS_DETAIL=1 also prints the 20 largest mapping names (average KiB).
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
pat=${1:?usage: $0 <pattern> [seconds] [-- command...]}
shift
secs=60
if [ $# -gt 0 ] && [ "$1" != "--" ]; then secs=$1; shift; fi
cmd=()
if [ $# -gt 0 ] && [ "$1" = "--" ]; then shift; cmd=("$@"); fi
warmup=${PSS_WARMUP:-5}

others() { echo $(( $(pgrep -fc 'target/release/nfview' || true) - $(pgrep -fc -- "$pat" || true) )); }
echo "loadavg_start=$(cat /proc/loadavg)"

started=
if [ ${#cmd[@]} -gt 0 ]; then
  "${cmd[@]}" >"${PSS_LOG:-/dev/null}" 2>&1 &
  started=$!
  for _ in $(seq 1 120); do pgrep -f -- "$pat" >/dev/null && break; sleep 0.25; done
  pgrep -f -- "$pat" >/dev/null || { echo "no process matches after start: $pat" >&2; exit 1; }
  sleep "$warmup"
fi
echo "other_nfview=$(others)"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# One sample: "<category> <kib>" lines for all matching processes.
sample() {
  local p exe
  for p in $(pgrep -f -- "$pat"); do
    exe=$(readlink "/proc/$p/exe" 2>/dev/null || true)
    awk '
      /^[0-9a-f]+-[0-9a-f]+ / { n = (NF >= 6) ? $6 : "[anon]"; for (i = 7; i <= NF; i++) n = n " " $i; next }
      /^Pss:/ { s[n] += $2 }
      END { for (k in s) print s[k] "\t" k }' "/proc/$p/smaps" 2>/dev/null || true
  done
}

classify() { # stdin: "<kib>\t<name>", stdout: "<category>\t<kib>\t<name>"
  local exe=$1
  awk -F'\t' -v exe="$exe" '
    function cat(n) {
      if (n == exe) return "nfview_exe"
      if (n ~ /libwidevinecdm/) return "cdm_so"
      if (n == "[anon:partition_alloc]") return "cdm_heap"
      if (n ~ /\/dev\/nvidia|libnvidia-|lib(GLX|EGL)_nvidia/) return "gpu_nvidia"
      if (n ~ /libgallium|libLLVM|libvulkan_(radeon|intel|lvp)|_dri\.so|lib(GLX|EGL)_mesa|libgbm|libglapi|libVkLayer_MESA/) return "gpu_mesa"
      if (n ~ /\/dev\/dri\/|libvulkan\.so|libEGL\.so|libGLX\.so|libGLdispatch|libOpenGL|libdrm/) return "gpu_common"
      if (n ~ /\/lib(avcodec|avformat|avutil|avfilter|avdevice|swresample|swscale|postproc)/) return "ffmpeg"
      if (n ~ /\.(ttf|otf|ttc)$/) return "font"
      if (n ~ /\.so([.0-9]*)?( \(deleted\))?$/) return "so_other"
      if (n == "[heap]") return "heap"
      if (n == "[stack]") return "stack"
      if (n ~ /^\/memfd:/) return "memfd"
      if (n == "[anon]" || n ~ /^\[anon:/) return "anon"
      return "other"
    }
    { print cat($2) "\t" $1 "\t" $2 }'
}

sampler() {
  local k t prev=0 exe
  for k in 1 2 3; do
    t=$((secs * k / 3)); [ "$k" = 3 ] && t=$((secs - 1))
    sleep $((t - prev)); prev=$t
    exe=$(readlink "/proc/$(pgrep -f -- "$pat" | head -1)/exe" 2>/dev/null || true)
    sample | classify "$exe" >"$tmp/s$k"
    echo "sample $k t=${t}s pss=$(awk -F'\t' '{s+=$2} END{printf "%.1f", s/1024}' "$tmp/s$k")MiB loadavg=$(cat /proc/loadavg)"
  done
}

sampler &
spid=$!
m=$("$here/measure.sh" "$pat" "$secs")
wait "$spid"
echo "$m"
case $m in *partial=1*) echo "WARNING partial=1: the process ended during the run, do not use this run" ;; esac
echo "loadavg_end=$(cat /proc/loadavg) other_nfview=$(others)"

pss_avg=$(sed -n 's/.*pss_avg=\([0-9]*\)MiB.*/\1/p' <<<"$m")
cat "$tmp"/s1 "$tmp"/s2 "$tmp"/s3 | awk -F'\t' -v avg="$pss_avg" '
  { c[$1] += $2; tot += $2 }
  END {
    split("gpu_nvidia gpu_mesa gpu_common cdm_so cdm_heap ffmpeg nfview_exe so_other font heap anon stack memfd other", order, " ")
    printf "%-12s %9s\n", "category", "avg_MiB"
    for (i = 1; i in order; i++) printf "%-12s %9.1f\n", order[i], c[order[i]] / 3 / 1024
    sum = tot / 3 / 1024
    printf "%-12s %9.1f\n", "sum", sum
    printf "pss_avg=%dMiB diff=%.1f%%\n", avg, (avg > 0) ? (sum - avg) / avg * 100 : 0
  }'
if [ "${PSS_DETAIL:-0}" = 1 ]; then
  echo "top mappings (avg KiB):"
  cat "$tmp"/s1 "$tmp"/s2 "$tmp"/s3 | awk -F'\t' '{ s[$1 " " $3] += $2 } END { for (k in s) printf "%8d %s\n", s[k] / 3, k }' | sort -rn | head -20 || true
fi

if [ -n "$started" ]; then
  kill -INT "$started" 2>/dev/null || true
  wait "$started" || true
fi
