#!/usr/bin/env bash
# ./savannah.sh release         is this commit ready, and what would happen?
# ./savannah.sh release --yes   tag it on GitHub, where the Savannah workflow then makes a draft release
#
# For the workflow: release.sh --next prints the next free tag, release.sh --check-tag TAG refuses a wrong one.
set -euo pipefail
cd "$(dirname "$0")/../.."
fail() { printf 'savannah: %s\n' "$*" >&2; exit 1; }

version=$(sed -n 's/^ARDIA_VERSION=//p' version.env)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version.env has no Ardia version"

next_tag() {
  local tags last
  tags=$(git ls-remote --tags --refs origin "refs/tags/savannardia-v$version-*") || fail "GitHub didn't say which tags there are"
  last=$(sed -n "s|^.*refs/tags/savannardia-v${version//./\\.}-\([1-9][0-9]*\)$|\1|p" <<<"$tags" | sort -n | tail -1)
  printf 'savannardia-v%s-%s\n' "$version" "$((${last:-0} + 1))"
}

case "${1:-}" in
  --next) next_tag; exit ;;
  --check-tag)
    tag=${2:?which tag?}
    [[ "$tag" =~ ^savannardia-v${version//./\\.}-[1-9][0-9]*$ ]] || fail "$tag should be savannardia-v$version-N: this commit has Ardia $version"
    git fetch -q origin "+refs/heads/main:refs/remotes/origin/main"
    git merge-base --is-ancestor HEAD refs/remotes/origin/main || fail "$tag is on a commit that isn't on main"
    echo "$tag may be released"
    exit ;;
  '' | --yes) ;;
  *) fail "./savannah.sh release [--yes]" ;;
esac

[[ -z "$(git status --porcelain)" ]] || fail "commit your changes first"
[[ "$(git rev-parse --abbrev-ref HEAD)" == main ]] || fail "releases are made from main: git switch main"
git fetch -q origin "+refs/heads/main:refs/remotes/origin/main"
commit=$(git rev-parse HEAD)
[[ "$commit" == "$(git rev-parse refs/remotes/origin/main)" ]] || fail "main here and on GitHub differ: git pull --ff-only, or push your commits"

repo=$(git remote get-url origin | sed -E 's#^.*github\.com[:/]##; s#\.git$##')
already=$(git ls-remote --tags --refs origin 'refs/tags/savannardia-v*' | awk -v c="$commit" '$1 == c { sub("refs/tags/", "", $2); print $2; exit }')
[[ -z "$already" ]] || fail "this commit is already $already: https://github.com/$repo/releases"
# A run that made the packages, not a daily preview or one that only opened a test machine.
run=$(gh api "repos/$repo/actions/workflows/savannah.yml/runs?head_sha=$commit&status=success&per_page=100" --jq '
  [.workflow_runs[] | select(.event == "push" or (.event == "workflow_dispatch" and (.display_title | startswith("Try ") | not)))][0].html_url // empty') ||
  fail "GitHub didn't say how this commit did: gh auth status"
[[ -n "$run" ]] || fail "this commit has no green run yet: https://github.com/$repo/actions/workflows/savannah.yml
A change to the docs alone starts none: gh workflow run savannah.yml -R $repo --ref main"
# A push only checks a quick build on GitHub's Macs. The optimized one is checked on this one.
grep -qxF "$(git rev-parse 'HEAD^{tree}')" "$(git rev-parse --git-common-dir)/savannah-mac-checked" 2>/dev/null ||
  fail "this commit hasn't been checked on a Mac yet: ./savannah.sh mac"
tag=$(next_tag)

cat <<SAY
$tag
  commit  ${commit:0:10} $(git log -1 --format=%s)
  tests   green: $run
          and on this Mac
  notes   savannah/release/notes.md, "What's new":
$(sed -n "/^## What's new/,/^{{pictures}}/p" savannah/release/notes.md | sed '1d;$d;/^$/d;s/^/            /')

The tag starts the Savannah workflow. It builds and tests this commit again for all three systems and makes a
draft release. Nobody sees that until you publish it yourself.
SAY
if [[ "${1:-}" != --yes ]]; then
  echo "Nothing has been done. To go on: ./savannah.sh release --yes"
  exit
fi
git push -q origin "$commit:refs/tags/$tag"
cat <<SAY

Tagged. Follow it:       https://github.com/$repo/actions/workflows/savannah.yml
Then read and publish:   https://github.com/$repo/releases
SAY
