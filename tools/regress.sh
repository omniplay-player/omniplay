#!/bin/bash
# Sintel regression run: 3 omniplay test commands, fixed result fields, optional comparison to a base file.
#
#   tools/regress.sh [--bin <omniplay path>] [--out <result file>] [--base <base file>] [--only index]
#
#   --bin   player to test. Default: main tree ./target/release/omniplay. For an rc: ~/.local/bin/omniplay-rc
#   --out   result file. Default: regress-<UTC time>.txt in the current directory.
#           Raw command output goes to <out>.log.
#   --base  earlier result file. Each compared field prints PASS or DIFF, then one summary line.
#   --only index  run and compare only test-index (index.* fields). Needs no CDM, window, audio device or
#           headless.sh, so it runs on a CI runner. The result file has no play.* and audio.* lines.
#
# Commands (sequential, never parallel; all through the MAIN tree headless.sh, so no desktop window
# and audio goes to the silent nfnull sink):
#   play   = <bin> test-play 30
#   audio  = <bin> test-audio 20
#   index  = <bin> test-index video
#
# Result file: plain text, one "<name>=<value>" per line, fixed names in fixed order.
# A value the output does not contain is written as "missing" (always DIFF when compared).
#
#   name                  source line (regex on command output)
#   bin                   --bin path                                      record only
#   commit                git describe of the repo that holds bin, else "unknown"   record only
#   load_start/load_end   1-minute load from /proc/loadavg                record only
#   play.exit             exit code of test-play                          exact
#   play.frames           "frames: shown=<N>"                             |now-base| <= 2% of base
#   play.dropped_pct      "frames: ... dropped=<n> (<P>%)"                now <= base + 0.5 and now < 1 (REQ-PLAY-102)
#                         test-play 30 is a regression comparison, not the REQ-PLAY-102 acceptance (60 s).
#   play.p95_err_ms       "sync (pts - clock...): ... p95|err|=<X>ms"     now <= base + 10 and now < 50
#   play.nonmono          "cdm: nonmono=<N>"                              exact
#   audio.exit            exit code of test-audio                         exact
#   audio.samples         "samples=<N> pcm=..."                           exact
#   audio.diff_ms         "... diff=<+X>ms ..." (samples line)            |now-base| <= 5
#   audio.peak            "level: peak=<X>"                               exact
#   audio.rms             "level: ... rms=<X>"                            exact
#   audio.clock_max_ms    "clock: max |Pcm::clock() - wall| = <X>ms"      record only (timing noise)
#   index.exit            exit code of test-index                         exact
#   index.fragments       "video: ... fragments=<N>"                      exact
#   index.duration        last word of "duration: index=..." (ok or not)  exact
#   index.tfdt            "tfdt: <a>/<b> match": ok if a == b, else b - a  exact
#   index.range_requests  "range requests: <N> (...)"                     exact
#   index.range_206       "range requests: N (<all 206>)": all, else the text in parentheses   exact
#
# Exit code: 2 if any of the 3 commands fails (non-zero exit); else 1 if --base gives any DIFF; else 0.
# A 1-minute load >= 4 at start prints a warning only. High load can push play.p95_err_ms over the rule.
set -uo pipefail

MAIN=$(dirname "$(git -C "$(dirname "$0")" rev-parse --path-format=absolute --git-common-dir)")
HEADLESS=$MAIN/tools/headless.sh
BIN=$MAIN/target/release/omniplay
OUT=regress-$(date -u +%Y%m%dT%H%M%SZ).txt
BASE=
ONLY=

usage() { sed -n 2,12p "$0" >&2; exit 2; }
while [ $# -gt 0 ]; do
  case "$1" in
    --bin) BIN=${2:?}; shift 2 ;;
    --out) OUT=${2:?}; shift 2 ;;
    --base) BASE=${2:?}; shift 2 ;;
    --only) ONLY=${2:?}; [ "$ONLY" = index ] || usage; shift 2 ;;
    *) usage ;;
  esac
done
[ -x "$BIN" ] || { echo "regress: not executable: $BIN" >&2; exit 2; }
[ -z "$BASE" ] || [ -r "$BASE" ] || { echo "regress: cannot read base: $BASE" >&2; exit 2; }
[ "$ONLY" = index ] || [ -x "$HEADLESS" ] || { echo "regress: missing $HEADLESS" >&2; exit 2; }

LOG=$OUT.log
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

load1() { cut -d' ' -f1 /proc/loadavg; }

# First capture group of an extended regex on a file, or "missing".
grab() {
  local v
  v=$(sed -nE "s/$2/\\1/p" "$1" | head -n1)
  echo "${v:-missing}"
}

commit_of() {
  local dir
  dir=$(dirname "$(readlink -f "$1")")
  git -C "$dir" describe --tags --always 2>/dev/null || echo unknown
}

run() {  # run <name> <args...>: output to $TMP/<name>.txt and the log, exit code to $TMP/<name>.exit
  local name=$1; shift
  echo "regress: $name: $BIN $*" >&2
  if [ "$ONLY" = index ]; then "$BIN" "$@" >"$TMP/$name.txt" 2>&1
  else "$HEADLESS" "$BIN" "$@" >"$TMP/$name.txt" 2>&1; fi
  echo $? >"$TMP/$name.exit"
  { echo "===== $name: $BIN $*  (exit $(cat "$TMP/$name.exit"))"; cat "$TMP/$name.txt"; } >>"$LOG"
}

LOAD_START=$(load1)
if awk -v l="$LOAD_START" 'BEGIN { exit !(l >= 4) }'; then
  echo "regress: WARNING load_start=$LOAD_START (>= 4); timing fields may exceed their rules" >&2
fi
: >"$LOG"
if [ "$ONLY" != index ]; then
  run play test-play 30
  run audio test-audio 20
fi
run index test-index video
LOAD_END=$(load1)

P=$TMP/play.txt A=$TMP/audio.txt I=$TMP/index.txt
TESTS="play audio index"; [ "$ONLY" = index ] && TESTS=index
TFDT=$(sed -nE 's/^tfdt: ([0-9]+)\/([0-9]+) match.*/\1 \2/p' "$I" | head -n1)
if [ -z "$TFDT" ]; then TFDT=missing
else read -r a b <<<"$TFDT"; if [ "$a" = "$b" ]; then TFDT=ok; else TFDT=$((b - a)); fi
fi
R206=$(grab "$I" '.*range requests: [0-9]+ \(([^)]*)\).*')
[ "$R206" = "all 206" ] && R206=all

{
  echo "bin=$BIN"
  echo "commit=$(commit_of "$BIN")"
  echo "load_start=$LOAD_START"
  echo "load_end=$LOAD_END"
  if [ "$ONLY" != index ]; then
    echo "play.exit=$(cat "$TMP/play.exit")"
    echo "play.frames=$(grab "$P" '^frames: shown=([0-9]+).*')"
    echo "play.dropped_pct=$(grab "$P" '^frames: .*dropped=[0-9]+ \(([0-9.]+)%\).*')"
    echo "play.p95_err_ms=$(grab "$P" '^sync \(pts - clock.*p95\|err\|=([0-9.]+)ms.*')"
    echo "play.nonmono=$(grab "$P" '^cdm: nonmono=([0-9]+).*')"
    echo "audio.exit=$(cat "$TMP/audio.exit")"
    echo "audio.samples=$(grab "$A" '^samples=([0-9]+) .*')"
    echo "audio.diff_ms=$(grab "$A" '^samples=.* diff=([-+]?[0-9.]+)ms.*')"
    echo "audio.peak=$(grab "$A" '^level: peak=([0-9.]+).*')"
    echo "audio.rms=$(grab "$A" '^level: .*rms=([0-9.]+).*')"
    echo "audio.clock_max_ms=$(grab "$A" '^clock: max \|Pcm::clock\(\) - wall\| = ([0-9.]+)ms.*')"
  fi
  echo "index.exit=$(cat "$TMP/index.exit")"
  echo "index.fragments=$(grab "$I" '^video: .*fragments=([0-9]+).*')"
  echo "index.duration=$(grab "$I" '^duration: index=.* ([a-zA-Z]+)$')"
  echo "index.tfdt=$TFDT"
  echo "index.range_requests=$(grab "$I" '.*range requests: ([0-9]+).*')"
  echo "index.range_206=$R206"
} >"$OUT"
cat "$OUT"

FAILED=0
for n in $TESTS; do
  [ "$(cat "$TMP/$n.exit")" = 0 ] || { echo "regress: $n failed (exit $(cat "$TMP/$n.exit")), see $LOG" >&2; FAILED=1; }
done

DIFFS=0
if [ -n "$BASE" ]; then
  val() { local v; v=$(sed -n "s/^$2=//p" "$1" | head -n1); echo "${v:-missing}"; }
  # check <name> <rule text> <awk condition on b (base) and n (now)>; "exact" compares strings.
  pass=0
  check() {
    local name=$1 rule=$2 cond=$3 b n ok=1
    b=$(val "$BASE" "$name"); n=$(val "$OUT" "$name")
    if [ "$b" = missing ] || [ "$n" = missing ]; then ok=0
    elif [ "$cond" = exact ]; then [ "$b" = "$n" ] || ok=0
    else awk -v b="$b" -v n="$n" "BEGIN { exit !($cond) }" || ok=0
    fi
    if [ $ok = 1 ]; then echo "PASS $name"; pass=$((pass + 1))
    else echo "DIFF $name base=$b now=$n rule=$rule"; DIFFS=$((DIFFS + 1))
    fi
  }
  if [ "$ONLY" != index ]; then
  check play.exit exact exact
  check play.frames '|now-base|<=2%' 'n - b <= 0.02 * b && b - n <= 0.02 * b'
  check play.dropped_pct '<=base+0.5,<1' 'n <= b + 0.5 && n < 1'
  check play.p95_err_ms '<=base+10,<50' 'n <= b + 10 && n < 50'
  check play.nonmono exact exact
  check audio.exit exact exact
  check audio.samples exact exact
  check audio.diff_ms '|now-base|<=5' 'n - b <= 5 && b - n <= 5'
  check audio.peak exact exact
  check audio.rms exact exact
  fi
  check index.exit exact exact
  check index.fragments exact exact
  check index.duration exact exact
  check index.tfdt exact exact
  check index.range_requests exact exact
  check index.range_206 exact exact
  echo "summary pass=$pass diff=$DIFFS"
fi

[ $FAILED = 1 ] && exit 2
[ $DIFFS -gt 0 ] && exit 1
exit 0
