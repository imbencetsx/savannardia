#!/usr/bin/env bash
# savannardia: Ardia, with everything of ours in savannah/ and laid over it at
# build time. Ardia's own files are never edited on main, so a new Ardia
# always merges cleanly.
#
#   ./savannah.sh update          newest Ardia release in, checked, built, installed
#   ./savannah.sh status          where things stand and what to do next
#
#   ./savannah.sh sync [REF]      merge the newest Ardia release (or REF, e.g. upstream/main)
#   ./savannah.sh check [REF]     do the patches still apply (on REF, before merging it)?
#   ./savannah.sh build [--fast]  build the app into build/ (--fast: quick, unoptimised)
#   ./savannah.sh install         put the built app in /Applications (Linux: /opt/savannardia)
#   ./savannah.sh run             open the built app hidden, on a scratch profile
#   ./savannah.sh stop            quit that one
#   ./savannah.sh try windows     use the Windows build from this Mac, on a free GitHub machine (or: linux, stop)
#   ./savannah.sh compile         only see whether it all still compiles (what CI does)
#   ./savannah.sh quick           the laws, the plugin and the settings, in seconds, whoever else is building
#   ./savannah.sh test [--rust]   the plugin's and the tool's own tests (--rust: our Rust's too)
#   ./savannah.sh mac             everything that is checked on a Mac, here and optimized: GitHub only does that for a release
#   ./savannah.sh release         is this commit ready to be a release, and what would happen (--yes: start it)
#
#   ./savannah.sh tree            write the patched sources to build/tree, to edit there
#   ./savannah.sh save NAME       put the edits made in build/tree into patch NAME
#   ./savannah.sh fix NAME        open a patch that no longer applies, conflicts marked
#   ./savannah.sh replay [DAYS]   how the patches would have fared on Ardia's last DAYS days
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$root"
patches="$root/savannah/patches"
tree="$root/build/tree"
app_name="[savannardia]"
# Kept out of Spotlight, which would otherwise offer it beside the installed one.
# SAVANNAH_APP is another copy for run and stop, such as the one out of the DMG.
app="${SAVANNAH_APP:-$root/build/app.noindex/$app_name.app}"
bundle_id="com.imbencetsx.savannardia"
upstream_url="https://github.com/ardia-browser/ardia.git"
fixing="$root/build/fixing"

say() { printf '%s\n' "$*"; }
fail() { printf 'savannah: %s\n' "$*" >&2; exit 1; }

scratch="$(mktemp -d "${TMPDIR:-/tmp}/savannah.XXXXXX")"
staged='' held=''
trap 'give_back; rm -rf "${scratch:?}" ${staged:+"$staged"}' EXIT

names() { (cd "$patches" && ls ./*.patch 2>/dev/null | sed 's|^\./||; s|\.patch$||' | LC_ALL=C sort); }
header() { [[ ! -f "$1" ]] || sed '/^diff --git /,$d' "$1"; }
in_index() { local index="$1"; shift; GIT_INDEX_FILE="$index" git "$@"; }
# What a patch holds, whatever git settings the person has.
difference() { git diff --binary --full-index --no-color --no-ext-diff --no-textconv --src-prefix=a/ --dst-prefix=b/ "$@"; }
commit() {
  GIT_AUTHOR_NAME=savannah GIT_AUTHOR_EMAIL=savannah@localhost GIT_AUTHOR_DATE='2000-01-01T00:00:00Z' \
    GIT_COMMITTER_NAME=savannah GIT_COMMITTER_EMAIL=savannah@localhost GIT_COMMITTER_DATE='2000-01-01T00:00:00Z' \
    git commit-tree "$@"
}

# Bash forgets `set -e` inside $(...), and in all that runs in an `if` or before `||`. So what can fail there says so itself.
is_commit() { git rev-parse -q --verify "$1^{commit}" >/dev/null || fail "there is no commit $1"; }

# Ardia's files at a commit, with savannah/ a link back to the one being worked on.
base_tree() {
  local index="$scratch/base.index" link
  rm -f "$index"
  in_index "$index" read-tree "$1" &&
    in_index "$index" rm -rqf --cached --ignore-unmatch savannah savannah.sh >/dev/null &&
    link="$(printf '%s' ../../savannah | git hash-object -w --stdin)" &&
    in_index "$index" update-index --add --cacheinfo "120000,$link,savannah" &&
    in_index "$index" write-tree
}

# Tree $1 with patch file $2 on it. Prints the new tree, or fails and leaves why in $scratch/why.
# The index stays for the next patch, which mostly goes on the tree this one gave.
apply_to() {
  local index="$scratch/apply.index" has="$scratch/apply.tree" next
  if [[ "$(cat "$has" 2>/dev/null)" != "$1" ]]; then
    rm -f "$has" "$index"
    in_index "$index" read-tree "$1" || return 1
  fi
  rm -f "$has"
  in_index "$index" apply --cached --3way --whitespace=nowarn "$2" 2>"$scratch/why" || return 1
  next="$(in_index "$index" write-tree)" || return 1
  echo "$next" | tee "$has"
}

# The same, showing git first what it hasn't seen when it says so. Mostly it has: applying each patch in turn is enough.
apply_seen() {
  local next
  if next="$(apply_to "$1" "$2")" && ! unseen; then echo "$next"; return; fi
  if unseen && [[ ! -e "$scratch/primed" ]]; then : >"$scratch/primed"; prime; fi
  apply_to "$1" "$2"
}
unseen() { grep -q 'lacks the necessary blob' "$scratch/why"; }

# A later patch may stand on what an earlier one wrote; git can only merge it
# if it has seen that. Applying them where they were made shows it, once.
prime() {
  local base at next name
  [[ -f "$patches/BASE" ]] || return 0
  base="$(cat "$patches/BASE")"
  git cat-file -e "$base^{commit}" 2>/dev/null || return 0
  at="$(base_tree "$base")"
  for name in $(names); do
    next="$(apply_to "$at" "$patches/$name.patch")" && at="$next"
  done
  return 0
}

# Every patch in turn on commit $1. Sets tip (a commit) and broken (names).
compose() {
  local at next name parent
  broken=""
  at="$(base_tree "$1")" && parent="$(commit "$at" -m "ardia $(git rev-parse "$1")")" || fail "couldn't read $1"
  for name in $(names); do
    if next="$(apply_seen "$at" "$patches/$name.patch")"; then
      at="$next"
      parent="$(commit "$at" -p "$parent" -m "$name")" || fail "git couldn't keep $name"
      [[ -n "${quiet:-}" ]] || say "  ok      $name"
    else
      broken="$broken $name"
      [[ -n "${quiet:-}" ]] || { say "  BROKEN  $name"; sed -n 's/^error: /            /p' "$scratch/why" | sort -u; }
    fi
  done
  tip="$parent"
}

# All patches at once, without a commit for each: one git instead of a hundred, which Windows needs half a minute for.
# Sets tip like compose does, or fails. With SAVANNAH_AT_ONCE, on machines where nobody edits build/tree. `check` sees that both give the same.
at_once() {
  local at index="$scratch/base.index"
  at="$(base_tree "$1")" || return 1
  # shellcheck disable=SC2046
  in_index "$index" apply --cached --whitespace=nowarn $(names | sed 's|.*|savannah/patches/&.patch|') </dev/null 2>/dev/null || return 1
  at="$(in_index "$index" write-tree)" && tip="$(commit "$at" -m "ardia $(git rev-parse "$1") with our patches")" && broken=""
}

# The commit in the build tree for patch $1, or the one it would follow.
commit_of() { git log --format='%H %s' "$tip" | awk -v n="$1" '$2 == n { print $1; exit }'; }

# One cargo at a time on this Mac, whichever folder it is started in. The next one starts the moment the last ends.
# Ardia's own lock keeps the queue, and would let two run at half speed.
export AC_CARGO_BUILD_SLOTS=1
in_turn() {
  local queue="$tree/scripts/agent/locked"
  if [[ "$(uname)" != Darwin || -n "${CI:-}" || ! -x "$queue" ]]; then "$@"; return; fi
  "$queue" cargo --wait 1500 -- "$@"
}

# The Mac doesn't fall asleep before this script is done.
stay_awake() { [[ "$(uname)" != Darwin || -n "${CI:-}" ]] || caffeinate -i -w $$ >/dev/null 2>&1 & }

# A new folder's first build starts from what the main one has compiled.
seed_tree() {
  local from; from="$(git worktree list --porcelain | sed -n '1s/^worktree //p')"
  [[ "$(uname)" == Darwin && "$from" != "$root" && -d "$from/build/tree/target" && ! -e "$tree/target" ]] || return 0
  in_turn node "$root/savannah/seed.mjs" "$from" "$root" || say "build/tree starts empty: another build kept its turn"
}

show_tree() {
  if [[ ! -e "$tree/.git" ]]; then
    git worktree prune
    git worktree add -q --detach "$tree" "$tip"
    seed_tree
  elif [[ "$(git -C "$tree" rev-parse HEAD)" != "$tip" ]]; then
    # Only files that differ are written, so cargo rebuilds only those.
    git -C "$tree" checkout -q --detach "$tip"
  fi
}

edited() { [[ -e "$tree/.git" ]] && [[ -n "$(git -C "$tree" status --porcelain --untracked-files=normal 2>/dev/null)" ]]; }
no_edits() {
  ! edited || fail "build/tree has edits that aren't in a patch:
$(git -C "$tree" status --short | head -10)
Keep them with ./savannah.sh save $(being_fixed || echo NAME), or drop them with
git -C build/tree reset --hard && git -C build/tree clean -fd"
  rm -f "$fixing"
}
being_fixed() { [[ -s "$fixing" ]] && cat "$fixing"; }

# One at a time changes the patches or build/tree: two saves at once would put the same edit in two of them.
# The lock is the system's, so none is left by a run that was killed. It is given back by name: git may leave a clean-up running, which holds it too.
alone() {
  mkdir -p "$root/build"
  exec 9>"$root/build/busy"
  perl -e '$| = 1; open(my $lock, ">&=", 9) or die $!; flock($lock, 6) or do { print "waiting for another ./savannah.sh in this folder\n"; flock($lock, 2) or die $! }'
  held=yes
  "$@"
  give_back
}
give_back() {
  [[ -n "$held" ]] || return 0
  held=
  perl -e 'open(my $lock, ">&=", 9); flock($lock, 8)'
  exec 9>&-
}

# What build/tree is made from: Ardia's files and the patches, by name.
tree_key() { { git ls-tree HEAD | grep -v $'\tsavannah$'; names; cat "$patches"/*.patch 2>/dev/null || true; } | git hash-object --stdin; }

cmd_tree() { alone make_tree; }
make_tree() {
  local key; key="$(tree_key)"
  no_edits
  if [[ -e "$tree/.git" && "$(cat "$root/build/tree.key" 2>/dev/null)" == "$key $(git -C "$tree" rev-parse HEAD)" ]]; then
    say "build/tree is ready, no patch changed"
    return
  fi
  { [[ -n "${SAVANNAH_AT_ONCE:-}" ]] && at_once HEAD; } || compose HEAD
  show_tree
  [[ -n "$broken" ]] || printf '%s' "$key $tip" >"$root/build/tree.key"
  [[ -z "$broken" ]] || fail "no longer applies:$broken. Start with ./savannah.sh fix$(printf '%s' "$broken" | awk '{print " " $1}')"
  say "build/tree is ready"
}

cmd_check() {
  local ref="${1:-HEAD}"
  is_commit "$ref"
  say "patches on $ref ($(git log -1 --format='%h, %cd' --date=short "$ref")):"
  compose "$ref"
  local touched
  touched="$(git diff --name-only --no-renames --diff-filter=MDT "$(upstream_base)" HEAD | grep -vE '^savannah(/|\.sh$)' || true)"
  [[ -z "$touched" ]] || { say "  WARNING Ardia's own files changed on this branch (move these into a patch):"; say "$touched" | sed 's/^/            /'; }
  [[ -z "$broken" ]] || return 1
  local each="$tip"
  if at_once "$ref"; then
    [[ "$(git rev-parse "$tip^{tree}")" == "$(git rev-parse "$each^{tree}")" ]] || fail "applied at once the patches give something else than one by one, and GitHub builds the first: git diff $each $tip"
  fi
}

# Folds what was edited in build/tree into one patch, and writes the ones after it again.
cmd_save() {
  local name="${1:-}" index="$scratch/save.index" work at next each first base before="" delta="$scratch/delta.patch" gone=()
  [[ "$name" =~ ^[0-9][0-9]-[a-z0-9-]+$ ]] || fail "name the patch NN-what-it-does, e.g. 20-loading-glow"
  [[ -e "$tree/.git" ]] || fail "no build/tree yet: ./savannah.sh tree"
  local fixed; fixed="$(being_fixed || true)"
  [[ -z "$fixed" || "$fixed" == "$name" ]] || fail "build/tree is in the middle of fixing $fixed: ./savannah.sh save $fixed first"
  (cd "$tree" && in_index "$index" read-tree HEAD && in_index "$index" add -A && in_index "$index" write-tree) >"$scratch/work"
  work="$(cat "$scratch/work")"
  tip="$(git -C "$tree" rev-parse HEAD)"
  difference "$tip" "$work" >"$delta"
  [[ -s "$delta" ]] || fail "nothing was edited in build/tree"
  # Only in what was added: a file of Ardia's may show such marks of its own.
  sed -n 's|^+++ b/||p; s|^+\([<>]\{7\} .*\)|  \1|p' "$delta" | awk '/^  [<>]/ { print name ":" $0; next } { name = $0; sub(/\t$/, "", name) }' >"$scratch/marks"
  [[ ! -s "$scratch/marks" ]] || fail "conflict marks left:
$(cat "$scratch/marks")"

  quiet=1 prime
  first="$(git rev-list --max-parents=0 "$tip" | tail -1)"
  at="$(git rev-parse "$first^{tree}")"
  # The commit these patches fit: not HEAD, if a new Ardia was merged since the tree was written.
  if [[ "$(base_tree HEAD)" == "$at" ]]; then base="$(git rev-parse HEAD)"; else base="$(git rev-parse "$(git log -1 --format=%s "$first" | sed 's/^ardia //')")"; fi
  mkdir -p "$scratch/new"
  for each in $( (names; echo "$name") | LC_ALL=C sort -u); do
    before="$at"
    # A patch being fixed is written anew from what is in build/tree.
    if [[ -f "$patches/$each.patch" && "$each" != "$fixed" ]]; then
      if next="$(apply_to "$at" "$patches/$each.patch")"; then at="$next"
      elif [[ -z "$(commit_of "$each")" ]]; then say "  left as it was, still broken: $each"; continue
      else fail "$each no longer applies after this edit: $(cat "$scratch/why")"; fi
    fi
    if [[ "$each" == "$name" ]]; then
      at="$(apply_to "$at" "$delta")" || fail "the edit needs a later patch than $name: $(cat "$scratch/why")"
    fi
    difference "$before" "$at" -- . ':(exclude)savannah' >"$scratch/lines"
    # Git reads a patch without any lines as a broken one.
    [[ -s "$scratch/lines" ]] || { gone+=("$each"); continue; }
    header "$patches/$each.patch" >"$scratch/new/$each.patch"
    [[ -s "$scratch/new/$each.patch" ]] || printf '%s\n\n' "${2:-$each}" >"$scratch/new/$each.patch"
    cat "$scratch/lines" >>"$scratch/new/$each.patch"
  done
  [[ "$at" == "$work" ]] || fail "the patches would not give back build/tree as it is; nothing was saved"
  printf '%s\n' "$base" >"$scratch/new/BASE"
  # Written beside the old ones first, so that a full disk or Ctrl-C can't leave some old and some new.
  staged="$(mktemp -d "$patches/.new.XXXXXX")" && cp "$scratch/new/"* "$staged/" || fail "the patches couldn't be written; nothing was saved"
  mkdir "$scratch/old" && cp "$patches/"*.patch "$scratch/old/" 2>/dev/null || true
  [[ ! -f "$patches/BASE" ]] || cp "$patches/BASE" "$scratch/old/"
  trap "" INT TERM HUP
  put_patches ${gone[@]+"${gone[@]}"} || { old_patches; fail "the patches couldn't be put in place; nothing was saved"; }
  trap - INT TERM HUP
  rm -f "$fixing"
  before="$tip"
  quiet=1 compose HEAD
  # From what was saved to what the patches make now. Edits made meanwhile stay, and files that are right aren't touched.
  git -C "$tree" reset -q --mixed "$(commit "$work" -p "$before" -m "saved in $name")"
  git -C "$tree" checkout -q --detach "$tip" || fail "$name is saved, but files in build/tree were edited meanwhile: save those too"
  [[ -z "$broken" ]] || say "WARNING on this commit these don't apply, and build/tree is without them:$broken"
  for each in ${gone[@]+"${gone[@]}"}; do say "nothing is left of $each, so its patch is gone"; done
  [[ ! -f "$patches/$name.patch" ]] || say "saved savannah/patches/$name.patch ($(grep -cE '^[+-][^+-]' "$patches/$name.patch") lines changed)"
}

# What a save wrote goes where the patches are, and those named go away.
put_patches() {
  local each
  mv -f "$staged/"* "$patches/" || return 1
  for each in "$@"; do rm -f "${patches:?}/${each:?}.patch" || return 1; done
}
old_patches() {
  local each
  for each in "$scratch/new/"*; do
    [[ -e "$scratch/old/${each##*/}" ]] || rm -f "${patches:?}/${each##*/}"
  done
  cp "$scratch/old/"* "$patches/" || fail "some patches are new and some old. build/tree has the edit still; bring back the old ones with git checkout savannah/patches"
}

cmd_fix() {
  local name="${1:-}" each at next
  [[ -f "$patches/$name.patch" ]] || fail "no patch named '$name'. There are: $(names | tr '\n' ' ')"
  no_edits
  quiet=1 compose HEAD
  [[ " $broken " == *" $name "* ]] || { say "$name applies; nothing to fix"; return 0; }
  show_tree
  printf '%s' "$name" >"$fixing"
  git -C "$tree" apply --3way --whitespace=nowarn "$patches/$name.patch" >/dev/null 2>"$scratch/why" || true
  git -C "$tree" reset -q
  say "build/tree has $name half applied. Finish it there, then: ./savannah.sh save $name"
  git -C "$tree" grep -nE '^<<<<<<< ' | sed 's/:<<<.*//; s|^|  conflict: build/tree/|' || true
  sed -n 's/^error: \(.*\): \(does not exist in index\|patch does not apply\).*/  not placed: \1/p' "$scratch/why" | sort -u
  say "  what it should do: $(header "$patches/$name.patch" | sed '/^$/d' | head -3 | tr '\n' ' ')"
}

ensure_upstream() {
  git remote get-url upstream >/dev/null 2>&1 || git remote add upstream "$upstream_url"
  git remote set-url --push upstream DISABLED
  git config rerere.enabled true
}
newest_release() { git tag --list 'v[0-9]*' --sort=-version:refname | grep -vE -- '-' | head -1; }
upstream_base() { git merge-base HEAD "$(git rev-parse -q --verify upstream/main || git rev-parse HEAD)"; }

cmd_sync() {
  local ref="${1:-}"
  [[ -z "$(git status --porcelain --untracked-files=no)" ]] || fail "commit your changes first"
  no_edits
  ensure_upstream
  git fetch -q --tags upstream
  [[ -n "$ref" ]] || ref="$(newest_release)" || fail "no release of Ardia's was found"
  is_commit "$ref"
  if git merge-base --is-ancestor "$ref" HEAD; then
    say "already has $ref"
    return 0
  fi
  local count; count="$(git rev-list --count "HEAD..$ref")"
  git merge -q --no-edit -m "Ardia $ref" "$ref" || {
    git rev-parse -q --verify MERGE_HEAD >/dev/null || fail "git couldn't merge $ref (above); nothing was changed"
    git merge --abort
    fail "Ardia changed a file this branch also changed. ./savannah.sh check names it; it belongs in a patch"
  }
  say "merged $ref ($count commits)"
  cmd_check || fail "merged, but$broken no longer applies. Next: ./savannah.sh fix$(printf '%s' "$broken" | awk '{print " " $1}')"
}

plugin_into() {
  mkdir -p "$1"
  rsync -a --delete --exclude test --exclude node_modules --exclude .DS_Store "$root/savannah/plugin/savannah/" "$1/"
  (cd "$1" && find . -type f ! -name .savannah-build -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1) >"$scratch/stamp"
  cp "$scratch/stamp" "$1/.savannah-build"
}

# Our icon in the finished bundle, and in the engine's helpers that show notifications. The name matters:
# under the one a local build gives it, AppIcon-Dev, Ardia ignores the choice and the tint in Settings.
icon_into() {
  local to="$1/Contents" engine="$1/Contents/Frameworks/Chromium Framework.framework" helper
  mkdir -p "$scratch/icon"
  cp -R savannah/icons/savannah.icon "$scratch/icon/AppIcon.icon"
  rm -f "$to/Resources/Assets.car" "$to/Resources"/AppIcon*.icns
  if xcrun actool --compile "$scratch/icon" --app-icon AppIcon --platform macosx --minimum-deployment-target 12.0 \
    --output-partial-info-plist "$scratch/icon/partial.plist" "$scratch/icon/AppIcon.icon" >>"$root/build/build.log" 2>&1 && [[ -f "$scratch/icon/Assets.car" ]]; then
    cp "$scratch/icon/Assets.car" "$to/Resources/"
  else
    say "WARNING the icon has no dark, clear and tinted looks: Xcode's actool couldn't make them (build/build.log)"
  fi
  cp savannah/icons/AppIcon.icns "$to/Resources/"
  plutil -replace CFBundleIconFile -string AppIcon "$to/Info.plist"
  plutil -replace CFBundleIconName -string AppIcon "$to/Info.plist"
  for helper in "$engine"/Versions/Current/Helpers/*"Alerts).app"; do
    [[ -d "$helper" ]] || continue
    cp savannah/icons/AppIcon.icns "$helper/Contents/Resources/app.icns"
    [[ ! -f "$to/Resources/Assets.car" ]] || cp "$to/Resources/Assets.car" "$helper/Contents/Resources/"
    codesign --force --sign - --preserve-metadata=identifier,entitlements,flags "$helper" 2>/dev/null
  done
  codesign --force --sign - --preserve-metadata=identifier,entitlements,flags "$engine" 2>/dev/null
}

signing_identity() {
  [[ -z "${SAVANNAH_SIGN:-}" ]] || { printf '%s' "$SAVANNAH_SIGN"; return; }
  security find-identity -v -p codesigning 2>/dev/null | awk '/Savannardia|Apple Development|Developer ID Application/ { print $2; exit }'
}

cmd_build() {
  local flags=(--release) kind=release out="$root/build/out" plist identity
  if [[ "${1:-}" == --fast ]]; then flags=(--dev-fast); kind=fast; fi
  stay_awake
  if running "$app" >/dev/null; then fail "the last build is still open: ./savannah.sh stop"; fi
  if edited; then say "building build/tree as it stands, with edits that aren't in a patch yet"; else cmd_tree; fi
  # Ardia's local build uses the Cargo version. Follow its release archive for both the binary and the Mac bundle.
  local version build_number
  version="$(sed -n 's/^ARDIA_VERSION=//p' "$tree/version.env")"
  build_number="$(sed -n 's/^ARDIA_BUILD=//p' "$tree/version.env")"
  [[ -n "$version" && -n "$build_number" ]] || fail "missing Ardia version or build number in version.env"
  [[ -z "${SAVANNAH_APP:-}" ]] || fail "SAVANNAH_APP is only for run and stop"
  say "building $version ($kind); the whole log is build/build.log"
  # The command and the terminal need nothing of the browser, so they are made while it compiles.
  local beside="$root/build/beside" command terminal
  identity="$(signing_identity)"
  rm -rf "${beside:?}"
  mkdir -p "$beside"
  savannah/cli/build.sh "$tree" "$root/build/cli" "$beside/command" >"$beside/command.log" 2>&1 & command=$!
  SAVANNAH_IDENTITY="${identity:--}" savannah/terminal/build.sh "$beside/Terminal.app" >"$beside/terminal.log" 2>&1 & terminal=$!
  if ! (cd "$tree" && ARDIA_RELEASE_VERSION="$version" ARDIACORE_ENGINE_COMMIT="$(upstream_base)" scripts/build-gpui-macos.sh "${flags[@]}" --out "$out") >"$root/build/build.log" 2>&1; then
    grep -E -A6 '^(error|build-gpui-macos: )' "$root/build/build.log" | head -60 >&2 || tail -20 "$root/build/build.log" >&2
    fail "the build failed (above). savannah/src is ours; Ardia's side is build/tree"
  fi

  # Made in a place of its own: what install finds is always a finished one.
  local finished="$app" app="$root/build/making.noindex/$app_name.app"
  rm -rf "${app:?}"
  mkdir -p "$(dirname "$app")" "$(dirname "$finished")"
  cp -cR "$out/Ardia.app" "$app"
  plist="$app/Contents/Info.plist"
  plutil -replace CFBundleIdentifier -string "$bundle_id" "$plist"
  plutil -replace CFBundleName -string "$app_name" "$plist"
  plutil -replace CFBundleDisplayName -string "$app_name" "$plist"
  plutil -replace CFBundleShortVersionString -string "$version" "$plist"
  plutil -replace CFBundleVersion -string "$build_number" "$plist"
  # Ardia's updater would put Ardia back over this app. Without a feed it stays off.
  local key
  for key in SUFeedURL SUPublicEDKey SUEnableAutomaticChecks SUAutomaticallyUpdate; do
    plutil -remove "$key" "$plist" >/dev/null 2>&1 || true
  done
  plutil -replace SavannahCommit -string "$(git rev-parse --short HEAD)" "$plist"
  icon_into "$app"
  plugin_into "$app/Contents/Resources/Savannah/plugin"
  cp savannah/cli/savannardia "$app/Contents/Resources/Savannah/savannardia"
  wait $command || { cat "$beside/command.log" >&2; fail "the command didn't build (above)"; }
  cat "$beside/command.log"
  [[ ! -d "$beside/command" ]] || mv "$beside/command" "$app/Contents/Resources/Savannah/command"
  savannah/release/licences.sh "$app/Contents/Resources/Licenses"
  wait $terminal || { cat "$beside/terminal.log" >&2; fail "the terminal didn't build (above)"; }
  cat "$beside/terminal.log"
  mkdir -p "$app/Contents/Helpers"
  [[ ! -d "$beside/Terminal.app" ]] || mv "$beside/Terminal.app" "$app/Contents/Helpers/Terminal.app"
  SAVANNAH_IDENTITY="${identity:--}" savannah/dock/build.sh "$app" 2>>"$root/build/build.log" || fail "the Dock icon's plug-in didn't build: build/build.log"
  codesign --force --sign "${identity:--}" --entitlements "$tree/crates/ardia-app/resources/Ardia.entitlements" "$app" 2>/dev/null
  codesign --verify --strict "$app" || fail "the app's signature doesn't hold"
  rm -rf "${finished:?}"
  mv "$app" "$finished"
  say "built build/app.noindex/$app_name.app"
}

# The app $1's own process. Compared as plain text: its name has brackets, which a pattern would read as a set.
running() {
  ps -axo pid=,command= | at="$1/Contents/MacOS/" awk '
    { pid = $1; sub(/^ *[0-9]+ +/, "") }
    index(tolower($0), tolower(ENVIRON["at"])) == 1 { print pid; found = 1 }
    END { exit !found }'
}

cmd_install() {
  local to="/Applications/$app_name.app" dock_knows
  [[ -d "$app" ]] || fail "nothing built yet: ./savannah.sh build"
  if running "$to" >/dev/null; then fail "quit $app_name first, then ./savannah.sh install"; fi
  # Set aside by one that was stopped between the two moves below.
  [[ -e "$to" || ! -e "$to.old" ]] || mv "$to.old" "$to"
  dock_knows="$(plutil -extract NSDockTilePlugIn raw "$to/Contents/Info.plist" 2>/dev/null || true)"
  rm -rf "${to:?}.new" "${to:?}.old"
  cp -cR "$app" "$to.new" 2>/dev/null || { rm -rf "${to:?}.new"; cp -R "$app" "$to.new"; }
  # The icon that was picked is on the app itself, in this file and a mark on the folder.
  if [[ -f "$to/Icon"$'\r' ]]; then
    cp -p "$to/Icon"$'\r' "$to.new/" && xattr -wx com.apple.FinderInfo "$(xattr -px com.apple.FinderInfo "$to")" "$to.new" || true
  fi
  [[ ! -e "$to" ]] || mv "$to" "$to.old"
  mv "$to.new" "$to" || { [[ ! -e "$to.old" ]] || mv "$to.old" "$to"; fail "$to couldn't be put in place; the one before is still there"; }
  rm -rf "${to:?}.old"
  say "installed $to"
  # The Dock looks for an app's icon plug-in only as it starts.
  if [[ -z "$dock_knows" ]] && defaults read com.apple.dock persistent-apps 2>/dev/null | grep -F "$bundle_id" >/dev/null; then killall Dock || true; fi
  mkdir -p "$HOME/.local/bin"
  ln -sfn "$to/Contents/Resources/Savannah/savannardia" "$HOME/.local/bin/savannardia"
  say "and its command: savannardia --help, savannardia mcp install"
}

cmd_run() {
  [[ -d "$app" ]] || fail "nothing built yet: ./savannah.sh build --fast"
  local data="${SAVANNAH_DATA:-$HOME/.savannardia-scratch}"
  mkdir -p "$data"
  [[ -e "$data/onboarding.json" ]] || printf '{"version":1,"startedAt":1,"completedAt":1}' >"$data/onboarding.json"
  [[ -e "$data/telemetry.json" ]] || printf '{"sharing":false,"installId":null,"decidedAt":1,"askDoneAt":1}' >"$data/telemetry.json"
  open -g -n --env ARDIA_BACKGROUND=1 --env ARDIA_DATA_DIR="$data" "$app"
  say "running hidden on $data"
}

cmd_stop() {
  local pid
  if pid="$(running "$app")"; then kill $pid; say "stopped"; else say "it isn't running"; fi
}

installed_commit() { plutil -extract SavannahCommit raw "/Applications/$app_name.app/Contents/Info.plist" 2>/dev/null || true; }

cmd_update() {
  alone cmd_sync "${1:-}"
  if [[ "$(installed_commit)" == "$(git rev-parse --short HEAD)" ]]; then say "the installed app is up to date"; return; fi
  cmd_build
  cmd_install
}

cmd_release() { "$root/savannah/release/release.sh" "$@"; }

cmd_try() { node "$root/savannah/try/open.mjs" "$@"; }

# Without Apple's Metal compiler, the app would compile its shaders as it starts. For a check that's the same.
cmd_compile() {
  local shaders=()
  stay_awake
  edited || cmd_tree
  xcrun -f metal >/dev/null 2>&1 || shaders=(--features gpui_macos/runtime_shaders)
  (cd "$tree" && in_turn cargo check -p ardia-app --profile dev-fast ${shaders[@]+"${shaders[@]}"}) || fail "it doesn't compile (above). In savannah/src, follow what Ardia renamed"
  say "it compiles"
}

# What can be known without the browser's window. It never waits for a build: compiling the settings takes
# under 300 MB, so they go in the light lane of Ardia's lock. The rest of our Rust takes 4 GB, and its turn.
cmd_quick() {
  local status=0 plugin lane=() flags=() flag
  while IFS= read -r flag; do flags+=("$flag"); done < <(as_the_app)
  node --test savannah/test/*.test.mjs >"$scratch/plugin.log" 2>&1 & plugin=$!
  if [[ -d "$tree/target" ]]; then
    [[ "$(uname)" != Darwin ]] || lane=("$tree/scripts/agent/locked" cargo --check --wait 300 --)
    (cd "$tree" && ${lane[@]+"${lane[@]}"} env ${flags[@]+"${flags[@]}"} cargo test --quiet --profile dev-fast -p ardia-theme --lib savannah) || status=1
  else
    say "SKIPPED the settings' Rust tests: nothing is compiled here yet. ./savannah.sh test --rust does it once"
  fi
  wait "$plugin" || status=1
  if [[ "$status" == 0 ]]; then grep -E '^. (pass|fail) ' "$scratch/plugin.log"; else cat "$scratch/plugin.log"; fi
  return $status
}

# What the compiler gets from build-gpui-macos.sh --dev-fast, so the tests and the app share what is compiled for both.
as_the_app() {
  [[ "$(uname)" != Darwin ]] || printf '%s\n' CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS='-C link-arg=-Wl,-no_deduplicate' \
    MACOSX_DEPLOYMENT_TARGET="$(sed -n 's/^ARDIA_MIN_MACOS=//p' "$tree/version.env" 2>/dev/null)"
}

cmd_test() {
  local status=0 plugin tool
  # On a new machine the first call installs Rust. One of the plugin's tests calls it too, and two at once break it.
  [[ "${1:-}" != --rust ]] || rustc --version >/dev/null || true
  # Side by side, each shown when it is done.
  (! ls savannah/test/*.test.mjs >/dev/null 2>&1 || node --test savannah/test/*.test.mjs) >"$scratch/plugin.log" 2>&1 & plugin=$!
  savannah/test/tool.sh >"$scratch/tool.log" 2>&1 & tool=$!
  if [[ "${1:-}" == --rust ]]; then
    stay_awake
    edited || cmd_tree
    local flags=() flag
    while IFS= read -r flag; do flags+=("$flag"); done < <(as_the_app)
    (cd "$tree" && in_turn env ${flags[@]+"${flags[@]}"} cargo test --profile dev-fast -p ardia-theme -p ardia-ui --lib savannah) || status=1
  fi
  wait "$plugin" || status=1
  cat "$scratch/plugin.log"
  wait "$tool" || status=1
  cat "$scratch/tool.log"
  return $status
}

# Tests, optimised build, the DMG and the app out of it. A release asks for this, so what passed is written down
# by its contents: a merge that changes nothing needs no second look.
cmd_mac() {
  local contents failed=
  [[ "$(uname)" == Darwin ]] || fail "this is for a Mac"
  [[ -z "$(git status --porcelain)" ]] || fail "commit your changes first"
  no_edits
  contents="$(git rev-parse 'HEAD^{tree}')"
  cmd_test --rust || fail "a test failed (above)"
  savannah/release/unix.sh || failed=yes
  [[ -z "$(git status --porcelain)" && "$(git rev-parse 'HEAD^{tree}')" == "$contents" ]] || fail "something was changed meanwhile, so this says nothing about it. Once more: ./savannah.sh mac"
  [[ -z "$failed" ]] || fail "the app failed its check (above)"
  echo "$contents" >>"$(git rev-parse --git-common-dir)/savannah-mac-checked"
  say "$(git log -1 --format='%h %s') is fine on a Mac"
}

cmd_status() {
  ensure_upstream
  local base; base="$(upstream_base)"
  say "Ardia     $(git show "$base:version.env" | sed -n 's/ARDIA_VERSION=//p') ($(git log -1 --format='%h, %cd' --date=short "$base"))"
  say "newest    $(newest_release || true)"
  if [[ -n "$(installed_commit)" ]]; then
    say "installed $(installed_commit) (here: $(git rev-parse --short HEAD))"
  else
    say "installed no"
  fi
  if edited; then say "edits     build/tree has some that aren't in a patch: ./savannah.sh save NAME"; fi
  if cmd_check; then say "next      ./savannah.sh update"; else say "next      ./savannah.sh fix$(printf '%s' "$broken" | awk '{print " " $1}')"; fi
}

# Each patch, alone, on Ardia as it was each day: how often it would have held.
cmd_replay() {
  local days="${1:-30}" step commits total name held at ref index=0
  prime
  commits="$(git rev-list --first-parent --since="$days days ago" "$(upstream_base)")"
  # Git counts one that was made this very second.
  [[ "$days" != 0 ]] || commits=''
  total="$(printf '%s' "$commits" | grep -c . || true)"
  [[ "$total" != 0 ]] || { say "0 Ardia commits in $days days"; return; }
  step=$(((total + 59) / 60))
  printf '%s\n' "$commits" | awk -v step="$step" 'NR % step == 1 || step == 1' >"$scratch/replay"
  say "$total Ardia commits in $days days, tried at $(wc -l <"$scratch/replay" | tr -d ' ') of them:"
  for name in $(names); do
    held=0; index=0; : >"$scratch/lost"
    while read -r ref; do
      index=$((index + 1))
      at="$(base_tree "$ref")"
      if apply_to "$at" "$patches/$name.patch" >/dev/null; then held=$((held + 1)); else git log -1 --format='%cd' --date=short "$ref" >>"$scratch/lost"; fi
    done <"$scratch/replay"
    say "  $name: held on $held of $index$([[ -s "$scratch/lost" ]] && printf ' (lost before %s)' "$(sort "$scratch/lost" | tail -1)")"
  done
}

if [[ "$(uname)" == Linux && -f savannah/linux/commands.sh ]]; then . savannah/linux/commands.sh; fi

main() {
  local command="${1:-status}"
  [[ $# -eq 0 ]] || shift
  case "$command" in
    save | fix | sync) alone "cmd_$command" "$@" ;;
    tree | check | compile | build | install | run | stop | try | mac | release | update | quick | test | status | replay) "cmd_$command" "$@" ;;
    -h | --help | help) sed -n '2,/^set -euo/p' "$root/savannah.sh" | sed '$d; s/^# \{0,1\}//' ;;
    *) fail "no command '$command'. ./savannah.sh help lists them" ;;
  esac
}

# On one line, so that all of this file is read before any of it runs and it can be edited meanwhile.
main "$@"; exit
