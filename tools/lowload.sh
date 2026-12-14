#!/usr/bin/env bash
# Run a command only when the system load is low, and report the load during the run.
#
#   tools/lowload.sh [--max N] [--hold SECS] [--wait SECS] [--lock FILE|--no-lock] -- <command...>
#
#   --max   load threshold (1-minute load, field 1 of /proc/loadavg). Default: 4
#   --hold  the load must stay below --max for this many seconds before the command starts. Default: 30
#   --wait  give up when the command has not started after this many seconds. Default: 3600
#           The time spent waiting for the lock counts.
#   --lock  lock file, taken with flock before the load wait (one measurement at a time).
#           Default: /home/foxdie/.cache/nfperf.lock (also used by other measurement tasks)
#   --no-lock  do not take a lock.
#
# Wait: sample the load once per second. Start the command when every sample for --hold seconds
# is below --max. One sample >= --max restarts the count.
# Timeout: the command does not run. Prints "timeout waited=<s> load=<x>" to stderr, exit code 124
# (same as timeout(1)).
# Run: the command runs with this script's stdin, stdout and stderr. The lock fd is not passed to it.
# The load is sampled once per second during the run. After the run, one line goes to stderr:
#   lowload: load_start=<x> load_end=<x> load_max=<x> lowload=<1|0> waited=<s>
# lowload=1: every sample during the run was below --max. The exit code of the command is returned.
# INT/TERM: forwarded to the command; the sampler stops; no child process is left.
#
# Known limit: the 1-minute load is an exponential average and lags the real load. A low value at
# the start does not prove the machine was idle. Do not use a measurement with lowload=0.
#
# Example: tools/lowload.sh --max 4 -- tools/measure.sh '^yes' 10
set -euo pipefail

max=4 hold=30 wait_s=3600 lock=/home/foxdie/.cache/nfperf.lock
usage() { sed -n '3,12p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }
num() { [[ $2 =~ ^[0-9]+([.][0-9]+)?$ ]] || { echo "lowload: $1 needs a number: $2" >&2; exit 2; }; }
while [ $# -gt 0 ]; do
  case $1 in
    --max) num "$1" "${2-}"; max=$2; shift 2 ;;
    --hold) [[ ${2-} =~ ^[0-9]+$ ]] || usage; hold=$2; shift 2 ;;
    --wait) [[ ${2-} =~ ^[0-9]+$ ]] || usage; wait_s=$2; shift 2 ;;
    --lock) [ -n "${2-}" ] || usage; lock=$2; shift 2 ;;
    --no-lock) lock=; shift ;;
    --) shift; break ;;
    *) usage ;;
  esac
done
[ $# -gt 0 ] || usage

load() { local l _; read -r l _ < /proc/loadavg; echo "$l"; }
below() { awk -v a="$1" -v b="$max" 'BEGIN{exit !(a < b)}'; }
t0=$SECONDS
elapsed() { echo $((SECONDS - t0)); }
give_up() { echo "timeout waited=$(elapsed) load=$(load)" >&2; exit 124; }
# Before the command starts: run flock/sleep in the background and wait for it, so INT/TERM
# can stop it at once and exit with 128+signal.
wpid=''
bgwait() { "$@" & wpid=$!; wait "$wpid"; }
# shellcheck disable=SC2329  # called from trap
on_wait_sig() { [ -z "$wpid" ] || kill "$wpid" 2>/dev/null || true; exit "$1"; }
trap 'on_wait_sig 130' INT
trap 'on_wait_sig 143' TERM

# 1. Lock (waiting for it counts in --wait).
lfd=
if [ -n "$lock" ]; then
  mkdir -p "$(dirname "$lock")"
  exec {lfd}>>"$lock"
  bgwait flock -w "$wait_s" "$lfd" || give_up
fi

# 2. Wait until the load stays below --max for --hold seconds.
low_since=
while :; do
  if below "$(load)"; then
    [ -n "$low_since" ] || low_since=$SECONDS
    [ $((SECONDS - low_since)) -lt "$hold" ] || break
  else
    low_since=
  fi
  [ "$(elapsed)" -lt "$wait_s" ] || give_up
  bgwait sleep 1
done
waited=$(elapsed)

# 3. Run the command and sample the load in the background.
samples=$(mktemp)
cpid='' spid=''
# shellcheck disable=SC2329  # called from trap
cleanup() {
  [ -z "$spid" ] || { kill "$spid" 2>/dev/null || true; wait "$spid" 2>/dev/null || true; }
  rm -f "$samples"
}
# shellcheck disable=SC2329  # called from trap
on_sig() {
  [ -z "$cpid" ] || kill "-$1" "$cpid" 2>/dev/null || true
  [ -z "$spid" ] || { kill "$spid" 2>/dev/null || true; wait "$spid" 2>/dev/null || true; spid=; }
}
trap cleanup EXIT
trap 'on_sig INT' INT
trap 'on_sig TERM' TERM

load_start=$(load)
echo "$load_start" > "$samples"
(
  sp=
  trap '[ -z "$sp" ] || kill "$sp" 2>/dev/null; exit 0' TERM
  while :; do
    sleep 1 & sp=$!
    wait "$sp"
    load >> "$samples"
  done
) &
spid=$!

# A background job in a non-interactive shell starts with INT/QUIT ignored; env restores the default.
# The lock fd is closed for the command, so a daemon it leaves behind cannot keep the lock.
if [ -n "$lfd" ]; then
  env --default-signal=INT,QUIT "$@" <&0 {lfd}>&- &
else
  env --default-signal=INT,QUIT "$@" <&0 &
fi
cpid=$!
rc=0
# wait returns > 128 when a trapped signal interrupts it; wait again until the command has exited.
while :; do
  wait "$cpid" && rc=0 || rc=$?
  kill -0 "$cpid" 2>/dev/null || break
done
cpid=

[ -z "$spid" ] || { kill "$spid" 2>/dev/null || true; wait "$spid" 2>/dev/null || true; spid=; }
load_end=$(load)
echo "$load_end" >> "$samples"
awk -v m="$max" -v s="$load_start" -v e="$load_end" -v w="$waited" '
  { if (NR == 1 || $1 > mx) mx = $1; if ($1 >= m) low = 0 }
  BEGIN { low = 1 }
  END { printf "lowload: load_start=%s load_end=%s load_max=%s lowload=%d waited=%d\n", s, e, mx, low, w }
' "$samples" >&2
exit "$rc"
