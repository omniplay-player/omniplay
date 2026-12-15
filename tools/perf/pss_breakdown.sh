#!/usr/bin/env bash
# PSS breakdown by mapping source (TD-PSS-BUDGET, docs/perf/memory.md).
# Usage: tools/perf/pss_breakdown.sh <pgrep -f pattern> [seconds] [-- <command...>]
#   Without a command: measure the processes that already match the pattern.
#   With a command: start it in the background (output to $PSS_LOG, default /dev/null), wait until
#   the pattern matches, wait $PSS_WARMUP seconds (default 5), measure, then stop the command if
#   it still runs (see "On exit" below). headless.sh forwards TERM to the program.
# Other agents run omniplay from their own worktrees with the same relative command line. Use a
# pattern with the absolute path of this worktree's binary, e.g. "^$PWD/target/release/omniplay ".
# Runs tools/measure.sh for <seconds> (default 60) and, in parallel, reads /proc/<pid>/smaps
# 3 times (at 1/3, 2/3 and the end of the run; 20, 40, 59 s for 60 s). It sums the Pss: and the
# Rss: of each mapping into a category, averages the 3 samples, and compares the Pss sum with
# pss_avg. Rss does not depend on other processes that map the same pages: the Rss sum is the
# upper limit of the PSS when no other process shares them.
# other_nfview= counts other processes whose executable is named omniplay or nfview (the names
# nfview_exe and other_nfview are kept so results compare with docs/perf/memory.md), other_kwin= the
# kwin_wayland processes (they also map Mesa). Both share library pages with the measured process.
# On exit (also on an error) the sampler and the started command are stopped: SIGTERM, up to
# 5 s for the command to end, then SIGKILL, then wait. Only these 2 pids get a signal (no pattern).
# SIGINT does not work here: a command started with & in a non-interactive bash ignores SIGINT.
# Load gate and lock: run this script under tools/lowload.sh (it takes nfperf.lock and waits for a
# low load). Do not use a run with lowload=0 or partial=1. /proc/loadavg is printed at start and end.
# PSS_DETAIL=1 also prints the 20 largest mapping names (average Pss KiB).
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
pat=${1:?usage: $0 <pattern> [seconds] [-- command...]}
shift
secs=60
if [ $# -gt 0 ] && [ "$1" != "--" ]; then secs=$1; shift; fi
cmd=()
if [ $# -gt 0 ] && [ "$1" = "--" ]; then shift; cmd=("$@"); fi
warmup=${PSS_WARMUP:-5}

tmp=$(mktemp -d)
started='' spid=''
# shellcheck disable=SC2329  # called from trap
cleanup() {
  [ -z "$spid" ] || { kill "$spid" 2>/dev/null || true; wait "$spid" 2>/dev/null || true; }
  if [ -n "$started" ] && kill -TERM "$started" 2>/dev/null; then
    for _ in $(seq 1 50); do
      # An exited child is reaped by bash (no zombie), so kill -0 fails once it ends.
      kill -0 "$started" 2>/dev/null || break
      sleep 0.1
    done
    if kill -0 "$started" 2>/dev/null; then kill -KILL "$started" 2>/dev/null || true; fi
    wait "$started" 2>/dev/null || true
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT

# Other processes whose executable is omniplay or nfview (not the command line: wrapper scripts contain it).
others() {
  local mine n=0 p e
  mine=" $( (pgrep -f -- "$pat" || true) | tr '\n' ' ') "
  for p in $(pgrep 'omniplay|nfview' || true); do
    e=$(readlink "/proc/$p/exe" 2>/dev/null || true)
    case "${e##*/}" in omniplay|nfview) ;; *) continue ;; esac
    [[ $mine == *" $p "* ]] || n=$((n + 1))
  done
  echo "other_nfview=$n other_kwin=$(pgrep -xc kwin_wayland || true)"
}
echo "loadavg_start=$(cat /proc/loadavg)"

if [ ${#cmd[@]} -gt 0 ]; then
  "${cmd[@]}" >"${PSS_LOG:-/dev/null}" 2>&1 &
  started=$!
  for _ in $(seq 1 120); do pgrep -f -- "$pat" >/dev/null && break; sleep 0.25; done
  pgrep -f -- "$pat" >/dev/null || { echo "no process matches after start: $pat" >&2; exit 1; }
  sleep "$warmup"
fi
others

# One sample: "<pss kib>\t<rss kib>\t<name>" lines for all matching processes.
sample() {
  local p
  for p in $(pgrep -f -- "$pat"); do
    awk '
      /^[0-9a-f]+-[0-9a-f]+ / { n = (NF >= 6) ? $6 : "[anon]"; for (i = 7; i <= NF; i++) n = n " " $i; next }
      /^Pss:/ { s[n] += $2 }
      /^Rss:/ { r[n] += $2 }
      END { for (k in s) print s[k] "\t" r[k] "\t" k }' "/proc/$p/smaps" 2>/dev/null || true
  done
}

classify() { # stdin: "<pss>\t<rss>\t<name>", stdout: "<category>\t<pss>\t<rss>\t<name>"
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
    { print cat($3) "\t" $1 "\t" $2 "\t" $3 }'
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
spid=''
echo "$m"
case $m in *partial=1*) echo "WARNING partial=1: the process ended during the run, do not use this run" ;; esac
echo "loadavg_end=$(cat /proc/loadavg) $(others)"

pss_avg=$(sed -n 's/.*pss_avg=\([0-9]*\)MiB.*/\1/p' <<<"$m")
cat "$tmp"/s1 "$tmp"/s2 "$tmp"/s3 | awk -F'\t' -v avg="$pss_avg" '
  { c[$1] += $2; r[$1] += $3; tot += $2; rtot += $3 }
  END {
    split("gpu_nvidia gpu_mesa gpu_common cdm_so cdm_heap ffmpeg nfview_exe so_other font heap anon stack memfd other", order, " ")
    printf "%-12s %9s %9s\n", "category", "pss_MiB", "rss_MiB"
    for (i = 1; i in order; i++) printf "%-12s %9.1f %9.1f\n", order[i], c[order[i]] / 3 / 1024, r[order[i]] / 3 / 1024
    sum = tot / 3 / 1024
    printf "%-12s %9.1f %9.1f\n", "sum", sum, rtot / 3 / 1024
    printf "pss_avg=%dMiB diff=%.1f%%\n", avg, (avg > 0) ? (sum - avg) / avg * 100 : 0
  }'
if [ "${PSS_DETAIL:-0}" = 1 ]; then
  echo "top mappings (avg Pss KiB, avg Rss KiB):"
  cat "$tmp"/s1 "$tmp"/s2 "$tmp"/s3 | awk -F'\t' '{ s[$1 " " $4] += $2; r[$1 " " $4] += $3 } END { for (k in s) printf "%8d %8d %s\n", s[k] / 3, r[k] / 3, k }' | sort -rn | head -20 || true
fi
