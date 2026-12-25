#!/usr/bin/env bash
# Run a command only when the system load is low, and report the load during the run.
#
#   tools/lowload.sh [--max N] [--hold SECS] [--wait SECS] [--lock FILE|--no-lock] -- <command...>
#
#   --max   load threshold (1-minute load, field 1 of /proc/loadavg). Default: 4
#   --hold  the load must stay below --max for this many seconds before the command starts. Default: 30
#   --wait  give up when the command has not started after this many seconds. Default: 3600
#           The time spent waiting for the lock counts.
#   --lock  lock file, tried with flock -n when the load is low (one measurement at a time).
#           Default: $HOME/.cache/nfperf.lock (also used by other measurement tasks)
#   --no-lock  do not take a lock.
#
# Wait: sample the load once per second. Start the command when every sample for --hold seconds
# is below --max. One sample >= --max restarts the count.
# Lock: not held during the wait, so a job with a higher --max (tools/regress.sh, --max 99) can go
# first. When the load is low, try the lock with flock -n. Busy: keep waiting and try again after the
# next sample. Taken: sample the load once more. If it is >= --max, release the lock and wait again.
# There is no queue: a waiting measurement can lose the lock to others until --wait is over.
# Protocol and proof: docs/formal/workflow.md, Protocol = "load-first" (REQ-FML-020, REQ-FML-021).
# Timeout: the command does not run. Prints "timeout waited=<s> load=<x>" to stderr, exit code 124
# (same as timeout(1)).
# Run: the command runs with this script's stdin, stdout and stderr. The lock fd is not passed to it.
# The load is sampled once per second during the run. After the run, one line goes to stderr:
#   lowload: load_start=<x> load_end=<x> load_max=<x> lowload=<1|0> waited=<s>
# lowload=1: every sample during the run was below --max. The exit code of the command is returned.
# INT/TERM: forwarded to the command once (see below). Sampling goes on until the command exits,
# so lowload= covers the whole run. No child process is left.
#   - The script is in the foreground process group of a terminal: the command stays in the same
#     group. Ctrl-C reaches the command from the terminal, so INT is not forwarded (no 2nd INT).
#     TERM is forwarded to the command.
#   - Otherwise (no terminal, or a background job): the command runs in its own session (setsid),
#     so a group INT/TERM sent to the script's group does not reach it directly. INT and TERM are
#     forwarded once to the command's process group.
# Lock error: the lock file cannot be opened, or flock fails for a reason other than a busy lock
# (flock exit code != 1): prints "lowload: lock error rc=<n|open> lock=<file>", exit code 2.
#
# Known limit: the 1-minute load is an exponential average and lags the real load. A low value at
# the start does not prove the machine was idle. Do not use a measurement with lowload=0.
# Known limit: in the foreground of a terminal, "kill -INT <lowload PID>" is not forwarded to the
# command. To stop it, send INT to the whole group (kill -INT -- -<pgid>) or send TERM.
#
# Tests: tools/test_lowload.py. LOWLOAD_LOADAVG replaces /proc/loadavg there; do not set it elsewhere.
#
# Example: tools/lowload.sh --max 4 -- tools/measure.sh '^yes' 10
set -euo pipefail

max=4 hold=30 wait_s=3600 lock=$HOME/.cache/nfperf.lock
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

load() { local l _; read -r l _ < "${LOWLOAD_LOADAVG:-/proc/loadavg}"; echo "$l"; }
below() { awk -v a="$1" -v b="$max" 'BEGIN{exit !(a < b)}'; }
t0=$SECONDS
elapsed() { echo $((SECONDS - t0)); }
give_up() { echo "timeout waited=$(elapsed) load=$(load)" >&2; exit 124; }
# Before the command starts: run sleep in the background and wait for it, so INT/TERM
# can stop it at once and exit with 128+signal.
wpid=''
bgwait() { "$@" & wpid=$!; wait "$wpid"; }
# shellcheck disable=SC2329  # called from trap
on_wait_sig() { [ -z "$wpid" ] || kill "$wpid" 2>/dev/null || true; exit "$1"; }
trap 'on_wait_sig 130' INT
trap 'on_wait_sig 143' TERM

# 1. Open the lock file. This does not take the lock.
lfd=
if [ -n "$lock" ]; then
  mkdir -p "$(dirname "$lock")"
  lock_error() { echo "lowload: lock error rc=$1 lock=$lock" >&2; exit 2; }
  exec {lfd}>>"$lock" || lock_error open
fi
# Exit code 0: this script has the lock (or --no-lock). 1: another process has it.
try_lock() {
  local frc
  [ -n "$lfd" ] || return 0
  flock -n "$lfd" && frc=0 || frc=$?
  [ "$frc" -le 1 ] || lock_error "$frc"
  return "$frc"
}

# 2. Wait without the lock until the load stays below --max for --hold seconds. Then try the lock and
# check the load again.
low_since=
while :; do
  if below "$(load)"; then
    [ -n "$low_since" ] || low_since=$SECONDS
    if [ $((SECONDS - low_since)) -ge "$hold" ] && try_lock; then
      ! below "$(load)" || break
      [ -z "$lfd" ] || flock -u "$lfd"
      low_since=
    fi
  else
    low_since=
  fi
  [ "$(elapsed)" -lt "$wait_s" ] || give_up
  bgwait sleep 1
done
waited=$(elapsed)

# 3. Run the command and sample the load in the background.
samples=$(mktemp)
cpid='' spid='' own_group=0 sig_hit=0
# Foreground of a terminal: pgrp (field 5) == tpgid (field 8) in /proc/<pid>/stat.
tty_fg() {
  local line f
  read -r line < "/proc/$$/stat"
  read -ra f <<< "${line##*) }" # f[0]=state f[1]=ppid f[2]=pgrp f[3]=session f[4]=tty_nr f[5]=tpgid
  [ "${f[5]}" = "${f[2]}" ]
}
# shellcheck disable=SC2329  # called from trap
cleanup() {
  [ -z "$spid" ] || { kill "$spid" 2>/dev/null || true; wait "$spid" 2>/dev/null || true; }
  rm -f "$samples"
}
# shellcheck disable=SC2329  # called from trap
on_sig() {
  sig_hit=1
  [ -n "$cpid" ] || return 0
  if [ "$own_group" = 1 ]; then
    kill "-$1" -- "-$cpid" 2>/dev/null || true
  elif [ "$1" != INT ] || ! tty_fg; then
    kill "-$1" "$cpid" 2>/dev/null || true
  fi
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
# setsid does not fork here (the job is not a group leader), so $! is the command and its pgid.
pre=(env '--default-signal=INT,QUIT')
tty_fg || { own_group=1; pre+=(setsid); }
if [ -n "$lfd" ]; then
  "${pre[@]}" "$@" <&0 {lfd}>&- &
else
  "${pre[@]}" "$@" <&0 &
fi
cpid=$!
# A trap interrupts wait (status 128+signal). Wait again: bash keeps the exit status of a reaped
# job, so the last wait returns the real exit code of the command.
while :; do
  sig_hit=0
  wait "$cpid" && rc=0 || rc=$?
  [ "$sig_hit" = 1 ] || break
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
