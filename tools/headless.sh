#!/bin/bash
# Run a GUI command on a private headless display, never on the user's desktop.
#   tools/headless.sh <command...>      e.g. tools/headless.sh ./target/release/nfview test-video 60
#   tools/headless.sh --stop            stop the headless compositor
# A nested KWin (virtual backend, 1920x1080, own D-Bus session) serves Wayland socket $NF_HEADLESS
# (default nftest). Rendering stays on the GPU. One shared instance; started on first use.
# Audio goes to a silent PipeWire null sink "nfnull" (created on first use), never to the speakers.
set -euo pipefail
SOCK=${NF_HEADLESS:-nftest}
RUN=${XDG_RUNTIME_DIR:?}
LOG=$RUN/$SOCK.kwin.log
if [ "${1:-}" = "--stop" ]; then
  pkill -f "kwin_wayland --virtual --socket $SOCK " || true
  exit 0
fi
[ $# -gt 0 ] || { sed -n 2,6p "$0"; exit 1; }
if ! pgrep -f "kwin_wayland --virtual --socket $SOCK " >/dev/null; then
  rm -f "$RUN/$SOCK" "$RUN/$SOCK.lock"
  setsid env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY \
    dbus-run-session -- kwin_wayland --virtual --socket "$SOCK" --width 1920 --height 1080 >"$LOG" 2>&1 < /dev/null &
  for _ in $(seq 1 40); do [ -S "$RUN/$SOCK" ] && break; sleep 0.25; done
  [ -S "$RUN/$SOCK" ] || { echo "HEADLESS FAIL kwin did not start, see $LOG" >&2; exit 1; }
fi
pactl list short sinks 2>/dev/null | grep -q "\bnfnull\b" || \
  pactl load-module module-null-sink sink_name=nfnull sink_properties=device.description=nf-test-null >/dev/null
exec env -u DISPLAY -u WAYLAND_SOCKET -u GDK_BACKEND WAYLAND_DISPLAY="$SOCK" XDG_SESSION_TYPE=wayland PIPEWIRE_NODE=nfnull PULSE_SINK=nfnull "$@"
