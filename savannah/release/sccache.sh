#!/usr/bin/env bash
# On GitHub's machines: a cache of compiled crates, kept between runs by the workflow in SCCACHE_DIR.
#   sccache.sh                  get sccache, and have cargo use it
#   sccache.sh --worth-saving   show how much was reused; save=yes when enough was new. GitHub keeps 10 GB in all,
#                               so a copy that is nearly the same would only push another branch's out.
set -euo pipefail
if [[ "${1:-}" == --worth-saving ]]; then
  command -v sccache >/dev/null || exit 0
  sccache --show-stats
  new=$(sccache --show-stats --stats-format json | node -p 'Object.values(JSON.parse(fs.readFileSync(0)).stats.cache_misses.counts).reduce((a, b) => a + b, 0)')
  # It isn't running when the job failed before anything was compiled.
  sccache --stop-server >/dev/null 2>&1 || true
  [[ "$new" -lt 40 ]] || echo save=yes >>"$GITHUB_OUTPUT"
  echo "$new compiled anew"
  exit
fi
version=0.23.0
case "$(uname -s)" in
  Linux) target=x86_64-unknown-linux-musl sha=14a7dbbc66390341a5107c442d01e2c79b384d9730eaa5e480c7fbb75133fecb ;;
  Darwin) target=aarch64-apple-darwin sha=7fb58b9f629842d2922912ba81ef27b06c41f32e2b5b44db389b4a98da55753b ;;
  *) target=x86_64-pc-windows-msvc sha=46af930d69ee37e5a2153813d726b77597517c77a01d0744c56e2d19a4e7bc9d ;;
esac
name=sccache-v$version-$target
to=$(mktemp -d)
cd "$to"
curl -fsSL --retry 3 "https://github.com/mozilla/sccache/releases/download/v$version/$name.tar.gz" -o sccache.tar.gz
if command -v sha256sum >/dev/null; then sum=$(sha256sum <sccache.tar.gz); else sum=$(shasum -a 256 <sccache.tar.gz); fi
[[ "${sum%% *}" == "$sha" ]] || { echo "sccache isn't what it was" >&2; exit 1; }
tar -xzf sccache.tar.gz
bin="$to/$name"
if command -v cygpath >/dev/null; then bin=$(cygpath -w "$bin"); fi
echo "$bin" >>"$GITHUB_PATH"
echo "RUSTC_WRAPPER=sccache" >>"$GITHUB_ENV"
