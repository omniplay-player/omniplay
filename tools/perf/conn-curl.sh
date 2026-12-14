#!/bin/bash
# New connection against reused connection for one Range of public Sintel 1080p (TD-SEEK-LATENCY,
# docs/perf/seek.md, fix B). Reference only: curl, not nfview.
# Usage: tools/lowload.sh --max 4 -- tools/perf/conn-curl.sh <offset> <bytes> [<warm offset>] [runs]
#   <offset> <bytes>  the Range to time (sintel-frag.py: frag_offset and need2)
#   <warm offset>     the reused connection first reads 64 KB from here (default: 232377145, 400 s)
# Per run, 2 lines: "fresh<i>" (1 new connection) and "warm<i>" (same Range on a connection
# that already read 64 KB). Fields are curl -w times in seconds. The URL is not printed.
set -euo pipefail
here=$(dirname "$(realpath "$0")")
U=$(sed -n 's/^pub const VIDEO_1080P: &str = "\(.*\)";$/\1/p' "$here/../../src/testcontent.rs")
[ -n "$U" ] || { echo "VIDEO_1080P not found in src/testcontent.rs" >&2; exit 2; }
A=$1; B=$((A + $2 - 1)); W0=${3:-232377145}; W1=$((W0 + 65535)); runs=${4:-5}
F='connects=%{num_connects} connect=%{time_connect} tls=%{time_appconnect} ttfb=%{time_starttransfer} total=%{time_total} bytes=%{size_download}\n'
for i in $(seq 1 "$runs"); do
  printf 'fresh%d ' "$i"; curl -s -o /dev/null -r "$A-$B" -w "$F" "$U"
  printf 'warm%d  ' "$i"; curl -s -o /dev/null -r "$W0-$W1" -w '' "$U" --next -s -o /dev/null -r "$A-$B" -w "$F" "$U"
done
