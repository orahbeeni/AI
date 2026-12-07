#!/bin/bash
# Builds Mutagen GUI if anything changed since the last build, then starts it.
set -e
cd "$(dirname "$0")"
BIN=target/release/mutagen-gui
if [ ! -x "$BIN" ] || [ -n "$(find app/src app/src-tauri/src app/src-tauri/tauri.conf.json core/src -newer "$BIN" -print -quit)" ]; then
  [ -d app/node_modules ] || (cd app && npm install)
  (cd app && npx tauri build --no-bundle)
fi
exec "$BIN" "$@"
