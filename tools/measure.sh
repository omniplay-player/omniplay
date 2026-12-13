#!/usr/bin/env bash
# Measure CPU and memory of all processes whose command line matches a pattern.
# Usage: tools/measure.sh <pgrep -f pattern> [seconds]
# Output: avg/max CPU (% of one core), avg/max PSS (MiB), process count.
set -euo pipefail
pat=$1
secs=${2:-60}
hz=$(getconf CLK_TCK)

jiffies() { # total utime+stime of matching processes
  local t=0 p
  for p in $(pgrep -f -- "$pat"); do
    [ -r /proc/$p/stat ] || continue
    t=$((t + $(awk '{print $14+$15}' /proc/$p/stat 2>/dev/null || echo 0)))
  done
  echo $t
}
pss_kb() {
  local t=0 p v
  for p in $(pgrep -f -- "$pat"); do
    v=$(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null || echo 0)
    t=$((t + ${v:-0}))
  done
  echo $t
}

n=$(pgrep -fc -- "$pat" || true)
[ "$n" -gt 0 ] || { echo "no process matches: $pat" >&2; exit 1; }
prev=$(jiffies); t0=$(date +%s.%N)
cpu_sum=0; cpu_max=0; mem_sum=0; mem_max=0
for i in $(seq 1 "$secs"); do
  sleep 1
  cur=$(jiffies); t1=$(date +%s.%N)
  cpu=$(awk -v a=$prev -v b=$cur -v x=$t0 -v y=$t1 -v hz=$hz 'BEGIN{printf "%.1f", (b-a)/hz/(y-x)*100}')
  prev=$cur; t0=$t1
  mem=$(pss_kb)
  cpu_sum=$(awk -v s=$cpu_sum -v c=$cpu 'BEGIN{print s+c}')
  cpu_max=$(awk -v m=$cpu_max -v c=$cpu 'BEGIN{print (c>m)?c:m}')
  mem_sum=$((mem_sum + mem)); [ $mem -gt $mem_max ] && mem_max=$mem
done
awk -v cs=$cpu_sum -v cm=$cpu_max -v ms=$mem_sum -v mm=$mem_max -v n=$secs -v p=$(pgrep -fc -- "$pat") \
  'BEGIN{printf "cpu_avg=%.1f%% cpu_max=%.1f%% pss_avg=%.0fMiB pss_max=%.0fMiB procs=%d secs=%d\n", cs/n, cm, ms/n/1024, mm/1024, p, n}'
