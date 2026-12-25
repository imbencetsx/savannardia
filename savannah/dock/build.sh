#!/usr/bin/env bash
# Puts the pinned Dock icon's plug-in into the finished app: build.sh APP
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
app="$1"
plugin="$app/Contents/PlugIns/DockTile.plugin"
arch="$(lipo -archs "$app/Contents/MacOS/ardia" | awk '{ print $1 }')"

rm -rf "$plugin"
mkdir -p "$plugin/Contents/MacOS"
xcrun swiftc -O -parse-as-library -swift-version 5 -target "$arch-apple-macos14.0" -module-name DockTile \
  -framework AppKit -framework CoreServices -Xlinker -bundle -emit-executable \
  -o "$plugin/Contents/MacOS/DockTile" "$here/DockTile.swift"
strip -Sx "$plugin/Contents/MacOS/DockTile"
cp "$here/Info.plist" "$plugin/Contents/Info.plist"
codesign --force --sign "${SAVANNAH_IDENTITY:--}" "$plugin" 2>/dev/null
plutil -replace NSDockTilePlugIn -string DockTile.plugin "$app/Contents/Info.plist"
