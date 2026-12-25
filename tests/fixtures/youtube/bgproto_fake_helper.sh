#!/bin/sh
# Fake omniplay-ytbg for src/youtube_bg.rs tests (Y-BGPROTO). Not a real helper.
# Usage: sh bgproto_fake_helper.sh <mode> <record dir> <fixture dir>
# Records argv, environment, stdin and pid in <record dir>, then acts by <mode>.
mode=$1
rec=$2
fix=$3
printf '%s\n' "$0" "$@" > "$rec/argv"
env > "$rec/env"
echo $$ > "$rec/pid"
if [ "$4" = "--user-agent" ]; then
  # --user-agent mode: no stdin, plain text line.
  case $mode in
    ok) echo 'FakeEngine/1.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/60.5 Safari/605.1.15' ;;
    silent) ;;
    *) exit 3 ;;
  esac
  exit 0
fi
IFS= read -r line
printf '%s\n' "$line" > "$rec/stdin"
echo "fake helper: mode=$mode" >&2
case $mode in
  ok) cat "$fix/bgproto_ok.json" ;;
  error) echo '{"error":"web_po_client_unavailable"}' ;;
  badjson) echo '{"po_token": "x", ttl_s' ;;
  silent) ;;
  hang) exec sleep 60 ;;
  hang_ignore_term) trap '' TERM; exec sleep 60 ;;
  *) echo "unknown mode" >&2; exit 2 ;;
esac
