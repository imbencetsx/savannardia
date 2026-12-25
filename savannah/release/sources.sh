#!/usr/bin/env bash
# The sources Ardia's engine is built from, as Ardia publishes them, to go beside our installers: sources.sh OUT
set -euo pipefail
out=${1:?the folder to put them in}
cd "$(dirname "$0")/../.."
mkdir -p "$out"
version=$(sed -n 's/^ARDIA_VERSION=//p' version.env)
key=$(engine/engine-key.sh --platform macos "v$version" | tail -1)
[[ "$key" =~ ^[0-9a-f]{40}$ ]]
key=${key:0:12}
gh release download "engine-$key" --repo ardia-browser/ardia --pattern "ArdiaCore-$key-source.tar.xz" --dir "$out"
gh release download "v$version" --repo ardia-browser/ardia --pattern "Ardia-$version-windows-source.tar.xz" --dir "$out"
for file in "$out/ArdiaCore-$key-source.tar.xz" "$out/Ardia-$version-windows-source.tar.xz"; do
  tar -tf "$file" >/dev/null
done
