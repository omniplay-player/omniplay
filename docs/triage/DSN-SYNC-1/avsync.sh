#!/usr/bin/env bash
# DSN-SYNC-1: timing numbers of one omniplay playback (picture against sound).
#
#   avsync.sh sample <out dir>    Sample PipeWire once per second until the omniplay stream to
#                                 nfnull has been gone for 5 s (or 30 s passed without it).
#   avsync.sh summary <out dir>   Summarize <out dir>/run.out and <out dir>/run.err.
#
# The playback runs separately, with the main tree's tools/headless.sh:
#   tools/headless.sh <omniplay> <args...> > <out dir>/run.out 2> <out dir>/run.err
# (headless.sh sends the sound to the silent nfnull sink.)
#
# sample reads only the PipeWire node of the omniplay stream whose target is nfnull (pw-dump).
# Another omniplay stream (for example one to the real device) is not read. No picture or sound
# data is read or recorded.
#
# Files in <out dir>:
#   pw.tsv       t_s  node_id  node.latency  driver_id  reported_latency_ms (one line per second)
#   sync.tsv     t_s  pts-clock_ms (from the "sync t=" lines of run.out)
#   summary.txt  the summary (also printed)
set -u
mode=${1:-}; out=${2:-}
[ -n "$mode" ] && [ -n "$out" ] || { echo "usage: avsync.sh sample|summary <out dir>" >&2; exit 2; }
mkdir -p "$out"

sample() {
  : > "$out/pw.tsv"
  local t0 seen=0 gone=0 waited=0 t line
  t0=$(date +%s.%N)
  while sleep 1; do
    t=$(awk -v a="$t0" -v b="$(date +%s.%N)" 'BEGIN{printf "%.1f", b-a}')
    line=$(pw-dump 2>/dev/null | jq -r --arg t "$t" '
      .[] | select(.type == "PipeWire:Interface:Node")
          | select(.info.props["node.name"] == "alsa_playback.omniplay")
          | select(.info.props["target.object"] == "nfnull")
          | [$t, (.id|tostring), (.info.props["node.latency"] // "-"), (.info.props["node.driver-id"] // "-" | tostring),
             ((.info.params.Latency // [])[0].minNs // 0 | ./1e6 | tostring)]
      | @tsv')
    if [ -n "$line" ]; then
      echo "$line" >> "$out/pw.tsv"; seen=1; gone=0
    elif [ "$seen" = 1 ]; then
      gone=$((gone + 1)); [ "$gone" -ge 5 ] && break
    else
      waited=$((waited + 1)); [ "$waited" -ge 30 ] && { echo "avsync: no omniplay stream to nfnull within 30 s" >&2; break; }
    fi
  done
}

summary() {
  local o="$out/run.out" e="$out/run.err"
  {
    echo "--- engine report (end of play)"
    rg -N '^(frames:|sync \(|clock:|audio:|queues max:|cdm:)' "$o" || echo "(none: the play did not end normally)"
    echo "--- events"
    rg -N 'output latency|audio switch|after EXT-X-DISCONTINUITY|first of region|video late|rebuffer|underrun|\[video\] path=|license released|decode error|playback stopped' "$e" \
      | rg -v 'eyJ|Bearer|hmac=|psid=|aid=|did=' || true
    echo "--- pts-clock per checkpoint: t_s err_ms (sync.tsv)"
    rg -N -o '^sync t=([0-9.]+)s pts-clock=([-+0-9.]+)ms' -r '$1 $2' "$o" > "$out/sync.tsv" || true
    awk '{n++; s+=$2; a=($2<0?-$2:$2); if(a>m){m=a; mt=$1}; v[n]=$2}
         END{ if(n==0){print "no sync lines"; exit}
              k=(n<5?n:5); for(i=1;i<=k;i++)f+=v[i]; for(i=n-k+1;i<=n;i++)l+=v[i]
              printf "n=%d mean=%.1fms max|err|=%.1fms at t=%ss first%d_mean=%.1fms last%d_mean=%.1fms\n", n, s/n, m, mt, k, f/k, k, l/k }' "$out/sync.tsv"
    echo "--- |pts-clock| over 5 ms"
    awk '($2>5||$2<-5){print}' "$out/sync.tsv"
    echo "--- PipeWire (pw.tsv): samples, node.latency values, max reported latency"
    if [ -s "$out/pw.tsv" ]; then
      wc -l < "$out/pw.tsv"
      cut -f3 "$out/pw.tsv" | sort | uniq -c
      cut -f5 "$out/pw.tsv" | sort -g | tail -n 1
    else
      echo "no samples"
    fi
  } > "$out/summary.txt"
  cat "$out/summary.txt"
}

case $mode in
  sample) sample ;;
  summary) summary ;;
  *) echo "usage: avsync.sh sample|summary <out dir>" >&2; exit 2 ;;
esac
