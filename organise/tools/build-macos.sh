#!/usr/bin/env bash
# Builds the macOS disk image, on a Mac:
#
#   ./tools/build-macos.sh
#
# Result: dist/Organise_<version>_<arch>.dmg, holding Organise.app and a shortcut to Applications to drag it
# onto. It is built for this Mac's processor (aarch64 = Apple silicon, x64 = Intel).
#
# Needs Node 20+, Rust (https://rustup.rs) and the Xcode command line tools (xcode-select --install).
#
# The app is signed ad hoc, not by an Apple developer account, so a Mac that downloaded the .dmg blocks it the
# first time (System Settings > Privacy & Security > Open Anyway). With a developer certificate, set
# APPLE_SIGNING_IDENTITY (and APPLE_ID, APPLE_PASSWORD, APPLE_TEAM_ID to notarise) before running this.
#
# While the image is made, Finder opens it briefly to lay out its window; macOS may ask to let the terminal
# control Finder. CI=true ./tools/build-macos.sh skips that step (plain window layout).
set -euo pipefail

say() { printf '\033[1m==> %s\033[0m\n' "$*"; }
die() { printf '\033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = Darwin ] || die "this builds on macOS only (Windows installer: ./tools/build-windows.sh)"

here=$(cd "$(dirname "$0")/.." && pwd)
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
for tool in cargo npm npx; do
    command -v $tool > /dev/null || die "$tool not found; install Rust (https://rustup.rs) and Node 20+ (https://nodejs.org)"
done
xcode-select -p > /dev/null 2>&1 || die "Xcode command line tools not found; run: xcode-select --install"

version=$(sed -n 's/^ *"version": *"\([^"]*\)".*/\1/p' "$here/app/src-tauri/tauri.conf.json" | head -1)

cd "$here/app"
say "Installing the UI's packages"
npm ci

# --- icon ------------------------------------------------------------------------------------------------------
# macOS icons leave more room round the tile than Linux and Windows ones (824 of 1024 px, per Apple's grid), or
# the app looks bigger than its neighbours in the Dock. design/images/icon.png has a 944 px tile, so it is
# shrunk to 894 px (944 -> 824) and padded back out to 1024 px.
say "Making the macOS icon"
icons="$here/target/macos-icons"
rm -rf "$icons"
mkdir -p "$icons"
sips --resampleHeightWidth 894 894 "$here/design/images/icon.png" --out "$icons/small.png" > /dev/null
sips --padToHeightWidth 1024 1024 "$icons/small.png" --out "$icons/source.png" > /dev/null
npx tauri icon "$icons/source.png" --output "$icons" > /dev/null
[ -f "$icons/icon.icns" ] || die "couldn't make $icons/icon.icns"

# --- build -----------------------------------------------------------------------------------------------------
say "Building Organise $version for macOS (the first build takes several minutes)"
bundles="$here/target/release/bundle"
rm -rf "$bundles/dmg" "$bundles/macos"
# the icon paths are relative to app/src-tauri; this replaces the list in tauri.conf.json for this build only
config='{"bundle":{"icon":["icons/32x32.png","icons/128x128.png","icons/128x128@2x.png","icons/icon.png","../../target/macos-icons/icon.icns"]}}'
APPLE_SIGNING_IDENTITY="${APPLE_SIGNING_IDENTITY:--}" npx tauri build --bundles dmg --config "$config"

out=$(ls "$bundles"/dmg/*.dmg 2> /dev/null | head -1)
[ -n "$out" ] || die "no .dmg was produced; see the build output above"
mkdir -p "$here/dist"
cp "$out" "$here/dist/"
say "Done: $here/dist/$(basename "$out") ($(du -h "$out" | cut -f1 | tr -d ' '))"
echo "Open it and drag Organise onto Applications."
