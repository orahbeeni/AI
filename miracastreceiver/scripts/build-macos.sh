#!/usr/bin/env bash
# Build "Miracast Receiver.app" and a .dmg of it, both in target/macos/.
#
#   scripts/build-macos.sh              build the release binary, the app and the disk image
#   scripts/build-macos.sh --no-build   reuse the existing target/release/miracast-receiver
#
# The app carries its own GStreamer, so the Mac it is copied to needs nothing installed.
# It runs on the same processor type as the Mac that built it, on the macOS version
# of the Homebrew libraries or newer (the script prints both).
#
# Needs: Rust (https://rustup.rs), Xcode command line tools (xcode-select --install),
#        brew install gstreamer pkgconf librsvg
set -euo pipefail

cd "$(dirname "$0")/.."

APPNAME="Miracast Receiver"
BIN_NAME=miracast-receiver
BUNDLE_ID=dev.miracast-receiver.app
SVG=assets/miracast-receiver.svg

# The GStreamer plugins the app uses (libgst<name>.dylib).
PLUGINS="
    coreelements app playback typefindfunctions autodetect
    udp rtpmanager rtp mpegtsdemux videoparsersbad
    applemedia libav videoconvertscale
    audioparsers audioconvert audioresample volume faad dvdlpcmdec osxaudio
    videotestsrc audiotestsrc pango x264 faac mpegtsmux
"

die() { echo "$*" >&2; exit 1; }

BUILD=1
for a in "$@"; do
    case "$a" in
        --no-build) BUILD=0 ;;
        -h|--help) sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) die "unknown option: $a" ;;
    esac
done

[ "$(uname -s)" = Darwin ] || die "this script builds the macOS app; on Linux use scripts/setup-linux.sh"
[ -d "$HOME/.cargo/bin" ] && PATH="$HOME/.cargo/bin:$PATH"
command -v brew >/dev/null || PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
command -v brew >/dev/null || die "Homebrew not found; install it from https://brew.sh"
BREW=$(brew --prefix)
PATH="$BREW/bin:$PATH"
for tool in cargo pkg-config rsvg-convert iconutil otool install_name_tool codesign hdiutil; do
    command -v "$tool" >/dev/null || die "$tool not found; see the \"Needs\" lines at the top of this script"
done
pkg-config --exists gstreamer-1.0 || die "GStreamer not found; run: brew install gstreamer pkgconf"

PLUGIN_DIR=$(pkg-config --variable=pluginsdir gstreamer-1.0)
SCANNER=$(pkg-config --variable=pluginscannerdir gstreamer-1.0)/gst-plugin-scanner
VERSION=$(sed -n '/^\[workspace\.package\]/,/^\[workspace\.dependencies\]/{s/^version *= *"\(.*\)"/\1/p;}' Cargo.toml)
[ -n "$VERSION" ] || die "could not read the version from Cargo.toml"
ARCH=$(uname -m)

[ "$BUILD" = 1 ] && cargo build --release -p wfd-app
BIN=target/release/$BIN_NAME
[ -x "$BIN" ] || die "$BIN not found; run without --no-build"

OUT=target/macos
APP="$OUT/$APPNAME.app"
CONTENTS="$APP/Contents"
DMG="$OUT/Miracast-Receiver-$VERSION-$ARCH.dmg"
WORK=$(mktemp -d)
MOUNT=
cleanup() {
    [ -n "$MOUNT" ] && hdiutil detach "$MOUNT" -quiet -force 2>/dev/null
    rm -rf "$WORK"
}
trap cleanup EXIT

rm -rf "$APP"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources" "$CONTENTS/Frameworks" "$CONTENTS/Helpers" "$CONTENTS/PlugIns/gstreamer"

# --- icon ----------------------------------------------------------------------------------------
echo "Rendering the icon from $SVG"
ICONSET="$WORK/$BIN_NAME.iconset"
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
    rsvg-convert -w $s -h $s "$SVG" -o "$ICONSET/icon_${s}x${s}.png"
    rsvg-convert -w $((s * 2)) -h $((s * 2)) "$SVG" -o "$ICONSET/icon_${s}x${s}@2x.png"
done
ICNS="$CONTENTS/Resources/$BIN_NAME.icns"
iconutil -c icns "$ICONSET" -o "$ICNS"

# --- program, plugins and the libraries they need ------------------------------------------------
echo "Collecting GStreamer and its libraries"
# FILES[i] is a Mach-O file in the bundle, ORIGINS[i] where it was copied from.
FILES=()
ORIGINS=()
add() { # source destination
    [ -f "$1" ] || die "$1 not found"
    cp -L "$1" "$2"
    chmod 755 "$2"
    FILES+=("$2")
    ORIGINS+=("$1")
}
add "$BIN" "$CONTENTS/MacOS/$BIN_NAME"
add "$SCANNER" "$CONTENTS/Helpers/gst-plugin-scanner"
for p in $PLUGINS; do
    add "$PLUGIN_DIR/libgst$p.dylib" "$CONTENTS/PlugIns/gstreamer/libgst$p.dylib"
done

# Where on this Mac a library reference made by $2 points.
resolve() { # reference origin
    local ref=$1 dir rpath candidate
    dir=$(dirname "$2")
    case "$ref" in
        @loader_path/*) echo "$dir/${ref#@loader_path/}" ;;
        @rpath/*)
            for rpath in $(otool -l "$2" | awk '$1 == "cmd" { r = ($2 == "LC_RPATH") } r && $1 == "path" { print $2 }') "$dir" "$BREW/lib"; do
                candidate="${rpath/#@loader_path/$dir}/${ref#@rpath/}"
                if [ -f "$candidate" ]; then echo "$candidate"; return; fi
            done
            echo "$ref" ;;
        *) echo "$ref" ;;
    esac
}

# The list grows while we walk it: every newly copied library is examined in turn.
i=0
while [ $i -lt ${#FILES[@]} ]; do
    file=${FILES[$i]}
    # resolve relative references from the real location, not a Homebrew symlink
    origin=$(realpath "${ORIGINS[$i]}")
    own_id=$(otool -D "$file" | sed -n '2p')
    case "$file" in
        */MacOS/*) prefix=@executable_path/../Frameworks ;;
        */PlugIns/gstreamer/*) prefix=@loader_path/../../Frameworks ;;
        */Helpers/*) prefix=@loader_path/../Frameworks ;;
        *) prefix=@loader_path ;;
    esac
    changes=()
    [ -n "$own_id" ] && changes+=(-id "@rpath/$(basename "$file")")
    while read -r ref; do
        case "$ref" in
            ""|"$own_id"|/usr/lib/*|/System/*) continue ;;
        esac
        source=$(resolve "$ref" "$origin")
        [ -f "$source" ] || die "cannot find $ref, needed by $origin"
        name=$(basename "$ref")
        [ -f "$CONTENTS/Frameworks/$name" ] || add "$source" "$CONTENTS/Frameworks/$name"
        changes+=(-change "$ref" "$prefix/$name")
    done < <(otool -L "$file" | sed '1d' | awk '{ print $1 }')
    if [ ${#changes[@]} -gt 0 ]; then
        # it warns that the signature is now invalid; everything is signed again below
        install_name_tool "${changes[@]}" "$file" 2> >(grep -v 'invalidate the code signature' >&2)
    fi
    i=$((i + 1))
done
echo "  ${#FILES[@]} programs, plugins and libraries"

# Nothing may still point outside the bundle or the system.
for file in "${FILES[@]}"; do
    stray=$(otool -L "$file" | sed '1d' | awk '{ print $1 }' | grep -vE '^(@rpath|@loader_path|@executable_path|/usr/lib/|/System/)' || true)
    [ -z "$stray" ] || die "$file still refers to: $stray"
done

# The newest macOS any of the parts was built for.
MIN_MACOS=$(for file in "${FILES[@]}"; do
    otool -l "$file" | awk '$1 == "cmd" { b = $2 } b == "LC_BUILD_VERSION" && $1 == "minos" { print $2 }
                            b == "LC_VERSION_MIN_MACOSX" && $1 == "version" { print $2 }'
done | sort -t. -k1,1n -k2,2n | tail -n 1)

# --- Info.plist and signature --------------------------------------------------------------------
cat > "$CONTENTS/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$APPNAME</string>
    <key>CFBundleDisplayName</key><string>$APPNAME</string>
    <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
    <key>CFBundleExecutable</key><string>$BIN_NAME</string>
    <key>CFBundleIconFile</key><string>$BIN_NAME</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>$MIN_MACOS</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.video</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSLocalNetworkUsageDescription</key><string>Miracast Receiver is found by, and receives the screen of, devices on your local network.</string>
    <key>NSBonjourServices</key><array><string>_display._tcp</string></array>
</dict>
</plist>
PLIST
plutil -lint -s "$CONTENTS/Info.plist"

echo "Signing (ad hoc)"
# inside out: libraries, plugins and the helper first, then the app around them
for file in "${FILES[@]}"; do
    case "$file" in
        */MacOS/*) ;;
        *) codesign --force -s - "$file" 2> >(grep -v 'replacing existing signature' >&2) ;;
    esac
done
codesign --force -s - "$APP"
codesign --verify --deep --strict "$APP"

# --- disk image ----------------------------------------------------------------------------------
echo "Creating the disk image"
STAGE="$WORK/stage"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
cp "$ICNS" "$STAGE/.VolumeIcon.icns"
# Writable first: giving the volume its icon is a flag on the mounted volume.
hdiutil create -quiet -volname "$APPNAME" -srcfolder "$STAGE" -fs HFS+ -format UDRW "$WORK/rw.dmg"
MOUNT="$WORK/mount"
hdiutil attach -quiet -nobrowse -noautoopen -mountpoint "$MOUNT" "$WORK/rw.dmg"
if SETFILE=$(xcrun --find SetFile 2>/dev/null); then
    "$SETFILE" -a C "$MOUNT"
else
    echo "  SetFile not found: the disk image gets the plain volume icon"
fi
hdiutil detach -quiet "$MOUNT"
MOUNT=
rm -f "$DMG"
hdiutil convert -quiet "$WORK/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$DMG"

echo
echo "App:        $APP ($(du -sh "$APP" | cut -f1 | tr -d ' '))"
echo "Disk image: $DMG ($(du -h "$DMG" | cut -f1 | tr -d ' '))"
echo "Runs on:    macOS $MIN_MACOS or newer, $ARCH"
echo "Not notarised: on another Mac, allow it the first time in System Settings > Privacy & Security."
