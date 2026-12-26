#!/usr/bin/env bash
# On GitHub's machines: what cargo made of main, kept so that a push only compiles what it changed.
#   warm.sh use         put what ahead.sh fetched in its place, and have cargo see which files differ from the ones it was made of
#   warm.sh note        only after a build that worked: write down which files those are
#   warm.sh pack FILE   all of it in one file, for the runs after this one
# Cargo goes by a file's date, and a checkout dates every file now. So all of them are dated long ago, but for the
# ones whose contents differ.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
list=build/tree/target/savannah-sources
at_home=(.cargo/registry/index .cargo/registry/cache .cargo/git Library/Caches/ardia-engines)
here=(build/tree/target build/tree/apps/browser/build-ardiacore/prebuilt-linux-x86_64)

if [[ "$1" == pack ]]; then
  tar=tar
  [[ $RUNNER_OS != macOS ]] || tar=gtar
  there() { local each; for each in "${@:2}"; do [[ ! -e "$1/$each" ]] || echo "$each"; done; }
  # Dates to the last digit: cargo goes by them.
  # shellcheck disable=SC2046
  $tar --posix -cf - -C "$HOME" $(there "$HOME" "${at_home[@]}") -C "$PWD" $(there . build/ghostty/library-* "${here[@]}") | zstd -q -T0 -3 -f -o "$2"
  ls -lh "$2"
  exit
fi

# What ahead.sh fetches. Without it, or with half of it, all is compiled.
ahead="${RUNNER_TEMP:-/nowhere}/ahead"
if [[ "$1" == use && -f "$ahead/warm.log" ]]; then
  for _ in {1..1200}; do [[ ! -f "$ahead/warm.done" ]] || break; sleep 0.5; done
  cat "$ahead/warm.log"
  if [[ "$(cat "$ahead/warm.done" 2>/dev/null)" == 0 ]]; then
    place() {
      [[ -e "$ahead/files/$1" ]] || return 0
      rm -rf "${2:?}/$1"
      mkdir -p "$(dirname "$2/$1")"
      mv "$ahead/files/$1" "$2/$1"
    }
    for each in "${at_home[@]}"; do place "$each" "$HOME"; done
    for each in $(cd "$ahead/files" && ls -d build/ghostty/library-* "${here[@]}" 2>/dev/null || true); do place "$each" .; done
  fi
fi

now=$(mktemp)
trap 'rm -f "$now" "$now".*' EXIT
# Each file as HASH<tab>PATH from here. savannah/ in the tree is a link to ours.
{
  git -c core.quotePath=off -C build/tree ls-tree -r HEAD | grep -v $'\tsavannah$' | sed -E $'s|^[0-9]+ [a-z]+ ([0-9a-f]+)\t|\\1\tbuild/tree/|'
  git -c core.quotePath=off ls-tree -r HEAD savannah/src savannah/icons | sed -E $'s|^[0-9]+ [a-z]+ ([0-9a-f]+)\t|\\1\t|'
} | LC_ALL=C sort >"$now"

case "$1" in
  note) mkdir -p "$(dirname "$list")"; cp "$now" "$list" ;;
  use)
    [[ -f "$list" ]] || { echo "nothing to start from: all of it is compiled"; exit 0; }
    dated() { tr '\n' '\0' | xargs -0 touch -c -h "$@"; }
    LC_ALL=C comm -13 "$list" "$now" | cut -f2- >"$now.new"
    # A build script that looks at its whole package only sees that a file is gone by the package's own.
    LC_ALL=C comm -23 <(cut -f2- "$list" | LC_ALL=C sort) <(cut -f2- "$now" | LC_ALL=C sort) | while IFS= read -r gone; do
      at=$(dirname "$gone")
      while [[ "$at" != . && "$at" != build/tree && ! -f "$at/Cargo.toml" ]]; do at=$(dirname "$at"); done
      [[ ! -f "$at/Cargo.toml" ]] || echo "$at/Cargo.toml"
    done | sort -u >"$now.gone"
    { git -c core.quotePath=off -C build/tree ls-tree -r -d --name-only HEAD | sed 's|^|build/tree/|'; git ls-tree -r -d --name-only HEAD savannah/src savannah/icons; cut -f2- "$now"; } |
      dated -t 200001010000
    if [[ -s "$now.new" || -s "$now.gone" ]]; then cat "$now.new" "$now.gone" | dated; fi
    echo "$(wc -l <"$now.new" | tr -d ' ') files differ from what is compiled already"
    head -40 "$now.new" ;;
  *) exit 2 ;;
esac
