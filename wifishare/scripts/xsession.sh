#!/bin/bash
# Runs wifishare's window on a hidden X display for testing, isolated from your real setup:
# HOME (and so wifishare's settings, keys and peers, ~/.mutagen and the Sync settings) points at a
# temp folder, and the test copy uses port 24970, so it never reaches a real wifishare running here.
# Input, clipboard and sound are fake (files under the temp HOME), so being controlled in a test
# never moves your real pointer or touches your audio.
#
#   scripts/xsession.sh start [debug|release]   start Xvfb :78 and the app (prints the temp HOME)
#   scripts/xsession.sh restart [debug|release] restart just the app (same HOME)
#   scripts/xsession.sh shot out.png            screenshot
#   scripts/xsession.sh drive "click 10 20" ... send input (see scripts/xdrive.py)
#   scripts/xsession.sh mutagen sync list       run mutagen against the test HOME
#   scripts/xsession.sh stop                    stop the app, its Mutagen daemon and Xvfb
set -e
here=$(cd "$(dirname "$0")/.." && pwd)
D=:78
STATE=${XSESSION_STATE:-/tmp/wifishare-xsession}
launch() {
  BIN="$here/target/${1:-debug}/wifishare"
  T=$(cat "$STATE/home")
  mkdir -p "$T/fake-clipboard" "$T/fake-audio"
  (cd "$T" && env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS DISPLAY=$D GDK_BACKEND=x11 HOME="$T" \
    XDG_CONFIG_HOME="$T/.config" XDG_DATA_HOME="$T/.local/share" XDG_CACHE_HOME="$T/.cache" \
    WIFISHARE_FAKE_INPUT=1 WIFISHARE_FAKE_CLIPBOARD="$T/fake-clipboard" WIFISHARE_FAKE_AUDIO="$T/fake-audio" \
    dbus-run-session -- "$BIN" > "$STATE/app.log" 2>&1 &
    echo $! > "$STATE/app")
  sleep 5
}
# Stops every wifishare running with the test HOME and waits until they are gone.
stop_app() {
  T=$(cat "$STATE/home" 2>/dev/null || true)
  [ -n "$T" ] || return 0
  for i in $(seq 50); do
    pids=""
    for p in $(pgrep -x wifishare); do
      tr '\0' '\n' < /proc/$p/environ 2>/dev/null | grep -qx "HOME=$T" && pids="$pids $p"
    done
    [ -z "$pids" ] && return 0
    kill $pids 2>/dev/null || true
    [ "$i" -gt 30 ] && kill -9 $pids 2>/dev/null || true
    sleep 0.2
  done
}
case "$1" in
  start)
    mkdir -p "$STATE"
    T=$(mktemp -d)
    echo "$T" > "$STATE/home"
    mkdir -p "$T/.config/wifishare" "$T/.local/share" "$T/.cache"
    printf 'port = 24970\n' > "$T/.config/wifishare/config.toml"
    Xvfb $D -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
    echo $! > "$STATE/xvfb"
    sleep 1
    launch "$2"
    echo "HOME=$T"
    ;;
  restart)
    stop_app
    launch "$2"
    ;;
  shot)
    ffmpeg -loglevel error -y -f x11grab -video_size 1280x800 -i $D -frames:v 1 "$2"
    ;;
  drive)
    shift
    DISPLAY=$D python3 "$here/scripts/xdrive.py" "$@"
    ;;
  mutagen)
    shift
    T=$(cat "$STATE/home")
    HOME="$T" mutagen "$@"
    ;;
  stop)
    T=$(cat "$STATE/home" 2>/dev/null || true)
    [ -n "$T" ] && HOME="$T" mutagen daemon stop >/dev/null 2>&1 || true
    stop_app
    [ -f "$STATE/xvfb" ] && kill "$(cat "$STATE/xvfb")" 2>/dev/null || true
    [ -n "$T" ] && rm -rf "$T"
    rm -rf "$STATE"
    ;;
esac
