#!/bin/bash
# Run a GUI command on a private headless display, never on the user's desktop.
#   tools/headless.sh <command...>      e.g. tools/headless.sh ./target/release/omniplay test-video 60
#   NF_HEADLESS=<socket> tools/headless.sh --stop   stop that display (name required; nftest* defaults are shared)
#   NF_HEADLESS_X11=1 tools/headless.sh <command...>   run as an X11 client (XWayland) instead
#   NF_HEADLESS_IME=fcitx5   (DEF-YT-SEARCH-IME) start this display with fcitx5 as its input method, on its
#   own socket (default nftest-ime), own D-Bus and a temporary fcitx5 config. Never the desktop's fcitx5.
#   NF_HEADLESS_IME_ENGINE=pinyin  (with it) start with this engine active instead of the plain keyboard.
#   Keys can be sent with the KWin fake input protocol (permission checks off on this private display).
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
# omniplay and KWin need no key. KWin stays in the background with its environment, and other agents use it too.
unset ANTHROPIC_API_KEY CLAUDE_CODE_OAUTH_TOKEN
X11=${NF_HEADLESS_X11:-0}
IME=${NF_HEADLESS_IME:-}
case "$IME" in ""|fcitx5) ;; *) echo "HEADLESS FAIL NF_HEADLESS_IME must be fcitx5" >&2; exit 1 ;; esac
[ "$X11" = 1 ] && SOCK=${NF_HEADLESS:-nftest-x11} || SOCK=${NF_HEADLESS:-nftest}
[ -n "$IME" ] && [ "$X11" != 1 ] && SOCK=${NF_HEADLESS:-nftest-ime}
RUN=${XDG_RUNTIME_DIR:?}
LOG=$RUN/$SOCK.kwin.log
if [ "${1:-}" = "--stop" ]; then
  # No default here: a forgotten name must not stop the display that all agents share.
  [ -n "${NF_HEADLESS:-}" ] || { echo "HEADLESS FAIL --stop needs NF_HEADLESS=<socket>; not stopping the shared $SOCK" >&2; exit 1; }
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
  # With an input method: KWin starts fcitx5 itself; its config and state are in a temporary
  # directory, so the desktop's fcitx5 settings are not read or changed.
  IMARGS=(); IMENV=()
  if [ -n "$IME" ]; then
    IMDIR=$RUN/$SOCK.ime
    rm -rf "$IMDIR"; mkdir -p "$IMDIR/config" "$IMDIR/data"
    # NF_HEADLESS_IME_ENGINE=pinyin (or chewing, ...): that engine is the first and active one.
    if [ -n "${NF_HEADLESS_IME_ENGINE:-}" ]; then
      mkdir -p "$IMDIR/config/fcitx5"
      printf '[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=%s\n\n[Groups/0/Items/0]\nName=%s\nLayout=\n\n[Groups/0/Items/1]\nName=keyboard-us\nLayout=\n\n[GroupOrder]\n0=Default\n' "$NF_HEADLESS_IME_ENGINE" "$NF_HEADLESS_IME_ENGINE" >"$IMDIR/config/fcitx5/profile"
    fi
    IMARGS=(--inputmethod "$(command -v fcitx5)")
    IMENV=(XDG_CONFIG_HOME="$IMDIR/config" XDG_DATA_HOME="$IMDIR/data" KWIN_WAYLAND_NO_PERMISSION_CHECKS=1)
  fi
  setsid env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY "${IMENV[@]}" \
    dbus-run-session --config-file="$DB/session.conf" -- kwin_wayland --virtual --socket "$SOCK" --width 1920 --height 1080 "${IMARGS[@]}" "${XARGS[@]}" >"$LOG" 2>&1 < /dev/null &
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
