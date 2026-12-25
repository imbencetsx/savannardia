#!/bin/sh
# The `ardia` command of the version Ardia ships, from its sources with our patch, into <out>/bin.
#   savannah/cli/build.sh <Ardia's sources> <cache> <out>
# Built once per version and patch: the browser asks whether to let a program in once for each build of it.
# When it can't be built <out> is left empty, and savannardia uses Ardia's own command.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
pins=$1/apps/browser/official-plugins.json cache=$2 out=$3
patch=$here/still-shots.patch
rm -rf "$out"

without() { echo "  Ardia's own command is used, so the page flickers when an agent takes a picture of it: $1"; exit 0; }

version=$(awk '/"name": "cli"/ { on = 1 } on && /"version":/ { gsub(/[^0-9.]/, ""); print; exit }' "$pins")
[ -n "$version" ] || without "its version isn't in official-plugins.json"
key=$version-$(shasum -a 256 <"$patch" | cut -c1-12)

if [ ! -x "$cache/$key/bin/ardia-core" ]; then
  PATH="$PATH:$HOME/.bun/bin"
  command -v bun >/dev/null || without "building it needs bun (https://bun.sh)"
  work=$(mktemp -d "${TMPDIR:-/tmp}/savannah-cli.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  mkdir "$work/src" "$work/built"
  curl -fsSL --max-time 120 "https://codeload.github.com/ardia-browser/plugins/tar.gz/refs/tags/cli-v$version" -o "$work/src.tgz" \
    || without "the sources of $version couldn't be fetched"
  tar xzf "$work/src.tgz" -C "$work/src" --strip-components 1
  (cd "$work/src" && patch -p1 -s -f <"$patch" >"$work/log" 2>&1) \
    || without "savannah/cli/still-shots.patch doesn't fit $version. If Ardia fixed it, delete savannah/cli/build.sh and the patch"
  sh "$work/src/plugins/cli/ts/scripts/build.sh" --version "$version" --out "$work/built/bin/ardia" >"$work/log" 2>&1 \
    || { tail -5 "$work/log" >&2; without "$version didn't build (above)"; }
  [ "$("$work/built/bin/ardia" --version)" = "ardia $version" ] || without "what was built doesn't run"
  cp "$work/src/LICENSE" "$work/built/LICENSE"
  mkdir -p "$cache"
  rm -rf "${cache:?}/$key"
  mv "$work/built" "$cache/$key"
fi
mkdir -p "$(dirname "$out")"
# What a copy that stopped halfway left goes first, or the next would end up inside it.
cp -cR "$cache/$key" "$out" 2>/dev/null || { rm -rf "${out:?}"; cp -R "$cache/$key" "$out"; }
