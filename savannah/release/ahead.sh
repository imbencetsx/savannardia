#!/usr/bin/env bash
# On GitHub's machines, before anything else: starts fetching what takes long, and leaves it running beside the rest.
#   ahead.sh PLATFORM   Rust as rust-toolchain.toml names it, and unless this is a release what cargo made of main
# The workflow gets this file by itself, before the checkout. Each part leaves NAME.log and, at its end, its exit code in
# NAME.done, in $RUNNER_TEMP/ahead. warm.sh waits for the second and puts it in its place.
set -euo pipefail
at="${RUNNER_TEMP:?}/ahead" name="warm-2-$1.tar.zst" repo="repos/${GITHUB_REPOSITORY:?}"
[[ $RUNNER_OS != Windows ]] || at=$(cygpath -u "$at")
tar=tar
[[ $RUNNER_OS != macOS ]] || tar=gtar
rm -rf "$at"
mkdir -p "$at/rust-toolchain"

raw() { gh api -H 'Accept: application/vnd.github.raw' "$repo/contents/$1?ref=$GITHUB_SHA"; }
version_of() { gh api "$repo/contents/$1?ref=$2" --jq .sha; }

rust() {
  cd "$at/rust-toolchain"
  raw rust-toolchain.toml >rust-toolchain.toml
  rustc --version
}

warm() {
  local id sha file _
  # The newest that main made, or a seed of this branch. A fork's pull request can leave things here under any name.
  read -r id sha < <(gh api "$repo/actions/artifacts?name=$name&per_page=100" --jq '
    [.artifacts[] | select(.expired | not) | .workflow_run as $run
      | select($run.head_repository_id == $run.repository_id)
      | select($run.head_branch == "main" or $run.head_branch == env.GITHUB_REF_NAME)]
    | sort_by(.created_at) | last // empty | "\(.id) \(.workflow_run.head_sha)"' | tr -d '\r') || { echo "main has made nothing yet"; return 1; }
  # What is kept for others starts from nothing when Ardia moves, so what is no longer used doesn't pile up.
  if [[ -n "${KEEP_WARM:-}" ]]; then
    for file in Cargo.lock rust-toolchain.toml version.env; do
      [[ "$(version_of $file "$sha")" == "$(version_of $file "$GITHUB_SHA")" ]] || { echo "$file is another one now"; return 1; }
    done
  fi
  for _ in 1 2; do
    rm -rf "$at/files"
    mkdir "$at/files"
    if curl -fsSL --retry 2 -H "Authorization: Bearer $GH_TOKEN" "$GITHUB_API_URL/$repo/actions/artifacts/$id/zip" | zstd -dc | $tar -xf - -C "$at/files"; then
      echo "from the run of $sha"
      return
    fi
  done
  rm -rf "$at/files"
  return 1
}

beside() {
  # Not in an `if` or before `||`, where bash forgets `set -e`.
  (
    trap '' HUP
    set +e
    (set -euo pipefail; "$1")
    echo $? >"$at/$1.part"
    mv "$at/$1.part" "$at/$1.done"
  ) >"$at/$1.log" 2>&1 </dev/null &
}
beside rust
if [[ -z "${SIGN:-}" ]]; then beside warm; fi
