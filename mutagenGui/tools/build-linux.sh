#!/usr/bin/env bash
# Builds the Linux packages (on Linux):
#
#   ./tools/build-linux.sh
#
# Result in dist/: a .deb for Ubuntu/Debian (sudo apt install ./Mutagen*.deb) and an AppImage that runs on most
# other distributions. Needs Node 20+, Rust, and the WebKitGTK/appindicator development packages:
#   sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev build-essential
set -euo pipefail
say() { printf '\033[1m==> %s\033[0m\n' "$*"; }
here=$(cd "$(dirname "$0")/.." && pwd)
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
cd "$here/app"
[ -d node_modules ] || npm ci
say "Building Mutagen GUI for Linux (the first build takes several minutes)"
npx tauri build --bundles deb,appimage
mkdir -p "$here/dist"
for f in "$here"/target/release/bundle/deb/*.deb "$here"/target/release/bundle/appimage/*.AppImage; do
  [ -f "$f" ] && cp "$f" "$here/dist/" && say "Done: dist/$(basename "$f") ($(du -h "$f" | cut -f1))"
done
