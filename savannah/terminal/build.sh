#!/usr/bin/env bash
# Builds the terminal beside the browser: build.sh OUT.app
#
# It is drawn by Ghostty's library, which is built from Ghostty's own release
# once and kept in build/ghostty. To move to a newer Ghostty, change the four
# lines below: `zig` is what its build.zig.zon asks for (minimum_zig_version).
# savannah/terminal/program/build.sh has the same versions; change both together.
set -euo pipefail

ghostty=1.4.0
ghostty_sha=cb188ac6c3a8278d5fd7bfef15d8c017104c87f638b5560eb38024a71ae0f005
zig=0.17.0
zig_sha=b607e9b9234790a008116ae5bdb71c6243b84b9fb42a53a9e70fde41c06c536a

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
kept="$(cd "$here/../.." && pwd -P)/build/ghostty"
library="$kept/library-$ghostty"
out="$1"

[[ "$(uname -m)" == arm64 ]] || { echo "the terminal is built on Apple silicon only; this app goes without it"; exit 0; }

fetch() {
  [[ -f "$2" ]] && printf '%s  %s\n' "$3" "$2" | shasum -a 256 -c --status && return
  curl -fsSL --retry 3 "$1" -o "$2.part"
  printf '%s  %s\n' "$3" "$2.part" | shasum -a 256 -c --status || { echo "terminal: $1 isn't what it was" >&2; exit 1; }
  mv "$2.part" "$2"
}

if [[ ! -f "$library/libghostty.a" ]]; then
  echo "building Ghostty $ghostty's library, once (a few minutes)"
  mkdir -p "$kept"
  fetch "https://release.files.ghostty.org/$ghostty/ghostty-$ghostty.tar.gz" "$kept/ghostty.tar.gz" "$ghostty_sha"
  fetch "https://ziglang.org/download/$zig/zig-aarch64-macos-$zig.tar.xz" "$kept/zig.tar.xz" "$zig_sha"
  work="$kept/work"
  rm -rf "$work"
  mkdir -p "$work" "$library"
  tar -xf "$kept/ghostty.tar.gz" -C "$work"
  tar -xf "$kept/zig.tar.xz" -C "$work"
  (cd "$work/ghostty-$ghostty" && nice -n 10 "$work/zig-aarch64-macos-$zig/zig" build -j4 -Doptimize=fast \
    -Demit-xcframework=true -Dxcframework-target=native -Demit-macos-app=false -Demit-exe=false \
    -Demit-themes=false -Demit-docs=false -Dsentry=false -Di18n=false) >"$kept/build.log" 2>&1 ||
    { tail -20 "$kept/build.log" >&2; exit 1; }
  made="$work/ghostty-$ghostty/macos/GhosttyKit.xcframework/macos-arm64"
  cp -R "$made/Headers" "$library/"
  cp "$made/libghostty-internal.a" "$library/libghostty.a"
  rm -rf "$work"
fi

rm -rf "$out"
mkdir -p "$out/Contents/MacOS" "$out/Contents/Resources"
cp "$here/browser.md" "$out/Contents/Resources/"
cp "$here/Info.plist" "$out/Contents/Info.plist"
xcrun swiftc -O -wmo -swift-version 5 -target arm64-apple-macos14.0 -module-name Terminal \
  -I "$library/Headers" "$here"/*.swift "$library/libghostty.a" \
  -framework AppKit -framework Carbon -framework CoreText -framework Metal -framework QuartzCore -framework IOSurface \
  -framework GameController -lsqlite3 -lc++ -Xlinker -dead_strip -o "$out/Contents/MacOS/Terminal"
strip -Sx "$out/Contents/MacOS/Terminal"
# Hardened, so nothing can be loaded into it from outside.
codesign --force --options runtime --sign "${SAVANNAH_IDENTITY:--}" "$out" 2>/dev/null
