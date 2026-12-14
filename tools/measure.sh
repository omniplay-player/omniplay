#!/usr/bin/env bash
# Measure CPU and memory of all processes whose command line matches a pattern.
# Usage: tools/measure.sh <pgrep -f pattern> [seconds]
# Output: avg/max CPU (% of one core), avg/max PSS (MiB), process count,
#         requested seconds, then elapsed (real seconds), samples (valid
#         samples) and partial (1 if some sample found no matching process).
# CPU is computed per PID: only PIDs present in both consecutive samples count,
# so a process that exits mid-run cannot make the delta negative.
# Sample i is scheduled at t_start + i seconds (deadline-based, no drift).
set -euo pipefail
pat=$1
secs=${2:-60}
hz=$(getconf CLK_TCK)

now_us() { local t=$EPOCHREALTIME; echo $((10#${t//[!0-9]/})); } # decimal mark follows locale

declare -A prev=() cur=()
# Fill cur ("pid:starttime" -> utime+stime jiffies), mem (sum of PSS kB), np (count).
# The key holds starttime, so a reused PID (another process) never matches the old entry.
sample() {
  local p line rest f v
  cur=(); mem=0; np=0
  for p in $(pgrep -f -- "$pat" || true); do
    { read -r line < "/proc/$p/stat"; } 2>/dev/null || continue
    rest=${line##*) }          # skip "pid (comm) ", comm may hold spaces
    read -ra f <<< "$rest"     # f[0]=state ... f[11]=utime f[12]=stime f[19]=starttime
    cur["$p:${f[19]}"]=$((f[11] + f[12]))
    v=$(awk '/^Pss:/{print $2}' "/proc/$p/smaps_rollup" 2>/dev/null || true)
    mem=$((mem + ${v:-0}))
    np=$((np + 1))
  done
}

n=$(pgrep -fc -- "$pat" || true)
[ "$n" -gt 0 ] || { echo "no process matches: $pat" >&2; exit 1; }

sample
prev=(); for k in "${!cur[@]}"; do prev[$k]=${cur[$k]}; done
t_start=$(now_us); t_prev=$t_start
cpu_sum=0; cpu_max=0; mem_sum=0; mem_max=0; samples=0; partial=0
for ((i = 1; i <= secs; i++)); do
  wait_us=$((t_start + i * 1000000 - $(now_us)))
  if [ "$wait_us" -gt 0 ]; then
    sleep "$(awk -v u="$wait_us" 'BEGIN{printf "%.6f", u/1e6}')"
  fi
  sample; t_now=$(now_us)
  d=0
  for k in "${!cur[@]}"; do
    if [ -n "${prev[$k]+x}" ]; then d=$((d + cur[$k] - prev[$k])); fi
  done
  prev=(); for k in "${!cur[@]}"; do prev[$k]=${cur[$k]}; done
  dt=$((t_now - t_prev)); t_prev=$t_now
  if [ "$np" -eq 0 ]; then partial=1; continue; fi
  cpu=$(awk -v d="$d" -v hz="$hz" -v dt="$dt" 'BEGIN{printf "%.1f", d/hz/(dt/1e6)*100}')
  cpu_sum=$(awk -v s="$cpu_sum" -v c="$cpu" 'BEGIN{print s+c}')
  cpu_max=$(awk -v m="$cpu_max" -v c="$cpu" 'BEGIN{print (c>m)?c:m}')
  mem_sum=$((mem_sum + mem)); if [ "$mem" -gt "$mem_max" ]; then mem_max=$mem; fi
  samples=$((samples + 1))
done
procs=$(pgrep -fc -- "$pat" || true)
awk -v cs="$cpu_sum" -v cm="$cpu_max" -v ms="$mem_sum" -v mm="$mem_max" \
  -v n="$samples" -v p="${procs:-0}" -v s="$secs" -v el="$((t_prev - t_start))" -v pa="$partial" \
  'BEGIN{d=(n>0)?n:1
    printf "cpu_avg=%.1f%% cpu_max=%.1f%% pss_avg=%.0fMiB pss_max=%.0fMiB procs=%d secs=%d elapsed=%.1f samples=%d partial=%d\n",
      cs/d, cm, ms/d/1024, mm/1024, p, s, el/1e6, n, pa}'
