#!/bin/bash
# Runs Mutagen GUI on a hidden X display for testing, fully isolated from your real setup:
# HOME (and so ~/.mutagen, ~/.mutagen.yml, the app's settings and its own Mutagen copy) points at a temp folder.
#
#   tools/xsession.sh start [debug|release]   start Xvfb :77 and the app (prints the temp HOME)
#   tools/xsession.sh restart [debug|release] restart just the app (same HOME and daemon)
#   tools/xsession.sh shot out.png            screenshot
#   tools/xsession.sh drive "click 10 20" ... send input (see tools/xdrive.py)
#   tools/xsession.sh mutagen sync list       run mutagen against the test HOME
#   tools/xsession.sh stop                    stop the app, its daemon and Xvfb
set -e
here=$(cd "$(dirname "$0")/.." && pwd)
D=:77
STATE=${XSESSION_STATE:-/tmp/mutagen-gui-xsession}
case "$1" in
  start)
    BIN="$here/target/${2:-debug}/mutagen-gui"
    mkdir -p "$STATE"
    T=$(mktemp -d)
    echo "$T" > "$STATE/home"
    mkdir -p "$T/.config" "$T/.local/share" "$T/.cache"
    Xvfb $D -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
    echo $! > "$STATE/xvfb"
    sleep 1
    (cd "$T" && env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS DISPLAY=$D GDK_BACKEND=x11 HOME="$T" XDG_CONFIG_HOME="$T/.config" XDG_DATA_HOME="$T/.local/share" XDG_CACHE_HOME="$T/.cache" \
      dbus-run-session -- "$BIN" > "$STATE/app.log" 2>&1 &
      echo $! > "$STATE/app")
    sleep 4
    echo "HOME=$T"
    ;;
  restart)
    # restart only the app, keeping the test HOME and daemon
    BIN="$here/target/${2:-debug}/mutagen-gui"
    T=$(cat "$STATE/home")
    A=$(cat "$STATE/app"); pkill -P "$A" 2>/dev/null || true; kill "$A" 2>/dev/null || true; sleep 1
    (cd "$T" && env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS DISPLAY=$D GDK_BACKEND=x11 HOME="$T" XDG_CONFIG_HOME="$T/.config" XDG_DATA_HOME="$T/.local/share" XDG_CACHE_HOME="$T/.cache" \
      dbus-run-session -- "$BIN" > "$STATE/app.log" 2>&1 &
      echo $! > "$STATE/app")
    sleep 4
    ;;
  shot)
    ffmpeg -loglevel error -y -f x11grab -video_size 1280x800 -i $D -frames:v 1 "$2"
    ;;
  drive)
    shift
    DISPLAY=$D python3 "$here/tools/xdrive.py" "$@"
    ;;
  mutagen)
    shift
    T=$(cat "$STATE/home")
    HOME="$T" mutagen "$@"
    ;;
  stop)
    T=$(cat "$STATE/home" 2>/dev/null || true)
    [ -n "$T" ] && HOME="$T" mutagen daemon stop >/dev/null 2>&1 || true
    if [ -f "$STATE/app" ]; then
      A=$(cat "$STATE/app")
      pkill -P "$A" 2>/dev/null || true
      kill "$A" 2>/dev/null || true
    fi
    [ -f "$STATE/xvfb" ] && kill "$(cat "$STATE/xvfb")" 2>/dev/null || true
    [ -n "$T" ] && rm -rf "$T"
    rm -rf "$STATE"
    ;;
esac
