#!/bin/bash
# Run a GUI command on a private headless display, never on the user's desktop.
#   tools/headless.sh <command...>      e.g. tools/headless.sh ./target/release/omniplay test-video 60
#   tools/headless.sh --stop            stop the headless compositor
#   NF_HEADLESS_X11=1 tools/headless.sh <command...>   run as an X11 client (XWayland) instead
#   NF_HEADLESS_TIMEOUT=<s>   time limit (default 1800, 0 = none). On timeout: TERM, KILL 15 s later,
#   exit 124, stderr "HEADLESS TIMEOUT <s> s: <command>".
#   Netflix runs (nflease.py run -- tools/headless.sh ...): TERM may not release the license
#   (TD-PSS-SIGTERM). qa sets NF_HEADLESS_TIMEOUT itself when a Netflix playback runs over 1800 s.
# A nested KWin (virtual backend, 1920x1080, own D-Bus session) serves Wayland socket $NF_HEADLESS
# (default nftest). Rendering stays on the GPU. One shared instance; started on first use.
# Audio goes to a silent PipeWire null sink "nfnull" (created on first use), never to the speakers.
# Streams are named "nf-headless" so WirePlumber does not store test volume/mute under the real app name
# (e.g. "PipeWire ALSA [omniplay]", which the user's omniplay-rc also uses).
set -euo pipefail
X11=${NF_HEADLESS_X11:-0}
[ "$X11" = 1 ] && SOCK=${NF_HEADLESS:-nftest-x11} || SOCK=${NF_HEADLESS:-nftest}
RUN=${XDG_RUNTIME_DIR:?}
LOG=$RUN/$SOCK.kwin.log
if [ "${1:-}" = "--stop" ]; then
  pkill -f "kwin_wayland --virtual --socket $SOCK " || true
  exit 0
fi
[ $# -gt 0 ] || { sed -n 2,10p "$0"; exit 1; }
XENV=$RUN/$SOCK.x11env
if ! pgrep -f "kwin_wayland --virtual --socket $SOCK " >/dev/null; then
  rm -f "$RUN/$SOCK" "$RUN/$SOCK.lock" "$XENV"
  XARGS=()
  # With --xwayland, KWin starts a private Xwayland; the helper app records its DISPLAY.
  [ "$X11" = 1 ] && XARGS=(--xwayland "sh -c 'echo \$DISPLAY > $XENV; exec sleep infinity'")
  # Private session bus without portal / secret-service / kwallet activation: those services crash
  # repeatedly in a session without a full desktop (xdg-desktop-portal-kde, ksecretd core dumps).
  DB=$RUN/$SOCK.dbus
  rm -rf "$DB"; mkdir -p "$DB/services"
  for d in "${XDG_DATA_HOME:-$HOME/.local/share}" /usr/local/share /usr/share; do
    for f in "$d"/dbus-1/services/*.service; do
      [ -e "$f" ] || continue
      case "${f##*/}" in *portal*|*secret*|*kwallet*) continue ;; esac
      [ -e "$DB/services/${f##*/}" ] || ln -s "$f" "$DB/services/"
    done
  done
  cat >"$DB/session.conf" <<EOC
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <keep_umask/>
  <listen>unix:tmpdir=/tmp</listen>
  <auth>EXTERNAL</auth>
  <servicedir>$DB/services</servicedir>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOC
  setsid env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY \
    dbus-run-session --config-file="$DB/session.conf" -- kwin_wayland --virtual --socket "$SOCK" --width 1920 --height 1080 "${XARGS[@]}" >"$LOG" 2>&1 < /dev/null &
  for _ in $(seq 1 40); do [ -S "$RUN/$SOCK" ] && break; sleep 0.25; done
  [ -S "$RUN/$SOCK" ] || { echo "HEADLESS FAIL kwin did not start, see $LOG" >&2; exit 1; }
fi
if [ "$X11" = 1 ]; then
  for _ in $(seq 1 40); do [ -s "$XENV" ] && break; sleep 0.25; done
  XDISP=$(cat "$XENV" 2>/dev/null || true)
  case "$XDISP" in :[0-9]*) ;; *) echo "HEADLESS FAIL no Xwayland display for $SOCK (started without X11 mode? stop it with NF_HEADLESS=$SOCK $0 --stop), see $LOG" >&2; exit 1;; esac
fi
pactl list short sinks 2>/dev/null | grep -q "\bnfnull\b" || \
  pactl load-module module-null-sink sink_name=nfnull sink_properties=device.description=nf-test-null >/dev/null
AUDIO=(PIPEWIRE_NODE=nfnull PULSE_SINK=nfnull PIPEWIRE_PROPS="{ application.name=\"nf-headless\" }")
T=${NF_HEADLESS_TIMEOUT:-1800}
if [ "$X11" = 1 ]; then
  ENV=(-u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u GDK_BACKEND -u XAUTHORITY DISPLAY="$XDISP" XDG_SESSION_TYPE=x11)
else
  ENV=(-u DISPLAY -u WAYLAND_SOCKET -u GDK_BACKEND WAYLAND_DISPLAY="$SOCK" XDG_SESSION_TYPE=wayland)
fi
# Not exec: the timeout message must come from here. Run in the background and forward
# TERM/INT/HUP, so killing this script still stops the test (as with the former exec).
timeout -k 15 "$T" env --default-signal=INT,QUIT "${ENV[@]}" "${AUDIO[@]}" "$@" <&0 &
PID=$!
trap 'kill -TERM $PID 2>/dev/null' TERM INT HUP
rc=0
while :; do
  wait $PID && rc=0 || rc=$?
  kill -0 $PID 2>/dev/null || break   # wait returned early because of a trapped signal
done
[ $rc -eq 124 ] && echo "HEADLESS TIMEOUT $T s: $*" >&2
exit $rc
