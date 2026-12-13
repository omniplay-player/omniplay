#!/usr/bin/env bash
# Play a Netflix title; if the account's stream slots are full (E123), retry every 60 s.
# Usage: tools/play.sh <watch-url-or-id> [mpv-opt=value ...]
cd "$(dirname "$0")/.." || exit 1
for i in $(seq 1 15); do
  log=$(mktemp)
  ./target/release/nfplay play "$@" 2> >(tee "$log" >&2)
  rc=$?
  if grep -q STREAM_QUOTA_EXCEEDED "$log"; then
    rm -f "$log"
    echo "[play.sh] stream slots full, retry in 60 s ($i/15)" >&2
    sleep 60
    continue
  fi
  rm -f "$log"
  exit $rc
done
exit 1
