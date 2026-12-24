#!/usr/bin/env bash
# Builds the terminal beside the browser for Linux: terminal.sh OUT
#
# The Mac's is drawn by Ghostty; here the browser draws it, and Ghostty's
# library only reads what the agents write. The library is built once from
# Ghostty's own release and kept in build/ghostty. The versions are the Mac's
# (savannah/terminal/build.sh); change both together.
set -euo pipefail

ghostty=1.4.0
ghostty_sha=cb188ac6c3a8278d5fd7bfef15d8c017104c87f638b5560eb38024a71ae0f005
zig=0.17.0
case "$(uname -m)" in
  x86_64) arch=x86_64 zig_sha=1cbe9df9f27e6b78d14ccbca43b6703a404ef79ef1c463de901d7f088d4e2026 ;;
  aarch64) arch=aarch64 zig_sha=9e8d11661d4ae3bd57702a3832781e23ad151dde5798e16a5ccd503f65234ff8 ;;
  *) echo "the terminal isn't built on $(uname -m); this app goes without it"; exit 0 ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
kept="$(cd "$here/../.." && pwd -P)/build/ghostty"
library="$kept/library-vt-$ghostty"
out="$1"

fetch() {
  [[ -f "$2" ]] && printf '%s  %s\n' "$3" "$2" | sha256sum -c --status && return
  curl -fsSL --retry 3 "$1" -o "$2.part"
  printf '%s  %s\n' "$3" "$2.part" | sha256sum -c --status || { echo "terminal: $1 isn't what it was" >&2; exit 1; }
  mv "$2.part" "$2"
}

if [[ ! -f "$library/libghostty-vt.a" ]]; then
  echo "building Ghostty $ghostty's library, once (a few minutes)"
  mkdir -p "$kept"
  fetch "https://release.files.ghostty.org/$ghostty/ghostty-$ghostty.tar.gz" "$kept/ghostty.tar.gz" "$ghostty_sha"
  fetch "https://ziglang.org/download/$zig/zig-$arch-linux-$zig.tar.xz" "$kept/zig.tar.xz" "$zig_sha"
  work="$kept/work"
  rm -rf "$work"
  mkdir -p "$work" "$library"
  tar -xf "$kept/ghostty.tar.gz" -C "$work"
  tar -xf "$kept/zig.tar.xz" -C "$work"
  export ZIG_GLOBAL_CACHE_DIR="$work/cache"
  # The packages this part of it needs. Zig knows by the hashes in Ghostty's own files what must be
  # in them, but waits forever for them on a network that only seems to have IPv6. It takes them as
  # folders, since it packs an archive one folder too deep for itself.
  for package in \
    https://deps.files.ghostty.org/uucode-ea62149739404a73c202b48a33bf6dd2af4bd9b0.tar.gz \
    https://deps.files.ghostty.org/translate_c-02ff0c523fb92a38939b04d0145c4a9602a74d56.tar.gz \
    https://deps.files.ghostty.org/ghostty-themes-release-20261019-151001-86a776d.tgz \
    https://deps.files.ghostty.org/wuffs-7411f488fe2e2c205c3d3b3d28638b7356522930.tar.gz \
    https://deps.files.ghostty.org/pixels-12207ff340169c7d40c570b4b6a97db614fe47e0d83b5801a932dcd44917424c8806.tar.gz \
    https://deps.files.ghostty.org/zlib-1220fed0c74e1019b3ee29edae2051788b080cd96e90d56836eea857b0b966742efb.tar.gz \
    https://codeberg.org/ziglang/arocc/archive/d0c8c4d9c55daa7ef6e40cf0f630a5b5e900989b.tar.gz; do
    rm -rf "$work/package"
    mkdir "$work/package"
    curl -fsSL --retry 3 --connect-timeout 10 "$package" -o "$work/package.tar"
    tar -xf "$work/package.tar" -C "$work/package" --strip-components=1
    (cd "$work" && "$work/zig-$arch-linux-$zig/zig" fetch "$work/package" >/dev/null)
  done
  (cd "$work/ghostty-$ghostty" && nice -n 10 "$work/zig-$arch-linux-$zig/zig" build -j4 \
    -Demit-lib-vt=true -Doptimize=safe -Dsimd=false -Dcpu=baseline) >"$kept/build.log" 2>&1 ||
    { tail -20 "$kept/build.log" >&2; exit 1; }
  cp "$work/ghostty-$ghostty/src/font/res/JetBrainsMonoNerdFont-"*.ttf "$work/ghostty-$ghostty/src/font/res/OFL.txt" "$library/"
  # It has its own calloc and free, which would take the place of the system's in our program: only
  # what is Ghostty's by name stays to be seen.
  ld -r --whole-archive "$work/ghostty-$ghostty/zig-out/lib/libghostty-vt.a" -o "$work/ghostty.o"
  objcopy --wildcard --keep-global-symbol='ghostty_*' "$work/ghostty.o"
  ar rcs "$library/libghostty-vt.a" "$work/ghostty.o"
  rm -rf "$work"
fi

# Its words are drawn in JetBrains Mono, as Ghostty's are.
mkdir -p "$out/fonts"
cp "$library"/*.ttf "$library/OFL.txt" "$out/fonts/"
cp "$here/../terminal/browser.md" "$out/"
GHOSTTY_VT="$library" CARGO_TARGET_DIR="$kept/../terminal" cargo build --release --locked --quiet \
  --manifest-path "$here/../terminal/linux/Cargo.toml"
install -m 0755 "$kept/../terminal/release/terminal" "$out/terminal"
