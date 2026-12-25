#!/usr/bin/env bash
# Every package carries this folder: licences.sh OUT
set -euo pipefail
out=${1:?the folder to make}
root=$(cd "$(dirname "$0")/../.." && pwd -P)
commit=$(git -C "$root" rev-parse HEAD)
rm -rf "$out"
mkdir -p "$out"
cp "$root/LICENSE" "$root/LICENSE.Apache-2.0" "$root/NOTICE" "$out/"
cp "$root/savannah/release/NOTICE" "$out/NOTICE.savannardia"
(cd "$root" && git ls-files 'third_party/**LICENSE*' 'third_party/**LICENCE*' 'third_party/**COPYING*') | while read -r file; do
  mkdir -p "$out/$(dirname "$file")"
  cp -L "$root/$file" "$out/$file"
done
cat >"$out/SOURCE" <<SOURCE
This copy of savannardia was built from
  https://github.com/imbencetsx/savannardia/tree/$commit
How to build it: .github/README.md, savannah/README.md and savannah/linux/README.md there.

The engine is Ardia's. Its patches and build scripts are in the same commit (engine/, scripts/windows/engine/,
spec/engine/build.md). The other sources it is built from are attached to every savannardia release, and to
Ardia's own at https://github.com/ardia-browser/ardia/releases
SOURCE
