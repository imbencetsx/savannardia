#!/usr/bin/env bash
# savannah.sh against a small stand-in for Ardia, moved on in every way that matters.
#   savannah/test/tool.sh            every part, some at a time
#   savannah/test/tool.sh PART...    only these: the functions named part_... below
set -euo pipefail

here="$(cd -P "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
work="$(mktemp -d "${TMPDIR:-/tmp}/savannah-test.XXXXXX")"
trap 'chmod -R u+w "$work"; rm -rf "$work"' EXIT
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@localhost GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@localhost
export GIT_CONFIG_GLOBAL=/dev/null
ardia="$work/ardia" ours="$work/ours"

ok() { printf '  ok  %s\n' "$1"; }
no() { printf '  NO  %s\n' "$1" >&2; [[ ! -f "$work/said" ]] || sed 's/^/      /' "$work/said" >&2; exit 1; }
tool() { (cd "$ours" && ./savannah.sh "$@") >"$work/said" 2>&1; }
works() { local what="$1"; shift; if tool "$@"; then ok "$what"; else no "$what"; fi; }
refuses() { local what="$1" why="$2"; shift 2; if tool "$@"; then no "$what"; fi; said "$why" || no "$what"; ok "$what"; }
said() { grep -q -- "$1" "$work/said"; }
is() { if [[ "$2" == "$3" ]]; then ok "$1"; else printf 'got: %s\nnot: %s\n' "$2" "$3" >"$work/said"; no "$1"; fi; }
swap() { sed "s/$2/$3/" "$1" >"$work/swap" && cat "$work/swap" >"$1"; }
release() { git -C "$ardia" add -A && git -C "$ardia" commit -qm "$1" && git -C "$ardia" tag "$1"; }

# A small Ardia at v1.0.0, and our clone of it.
start() {
  git init -q -b main "$ardia"
  mkdir -p "$ardia/src"
  seq -f 'line %g' 1 40 >"$ardia/src/bar.rs"
  seq -f 'item %g' 1 40 >"$ardia/src/side.rs"
  echo 'ARDIA_VERSION=1.0.0' >"$ardia/version.env"
  release v1.0.0

  git clone -q "$ardia" "$ours"
  git -C "$ours" remote rename origin upstream
  mkdir -p "$ours/savannah/patches" "$ours/savannah/src"
  cp "$here/savannah.sh" "$ours/"
  echo build/ >"$ours/.gitignore"
  echo 'ours' >"$ours/savannah/src/ours.rs"
  git -C "$ours" add -A && git -C "$ours" commit -qm 'ours'
}

part_patches() {
  start
  works "the first tree needs no patches" tree
  is "savannah/ in the tree is the real one" "$(cat "$ours/build/tree/savannah/src/ours.rs")" ours
  swap "$ours/build/tree/src/bar.rs" '^line 10$' 'line 10 glow'
  refuses "a new tree won't drop edits" "aren't in a patch" tree
  refuses "a patch needs a proper name" "name the patch" save glow
  works "an edit is saved" save 10-glow 'Why glow is there.'
  is "with its reason on top" "$(head -1 "$ours/savannah/patches/10-glow.patch")" 'Why glow is there.'
  refuses "saving nothing says so" "nothing was edited" save 10-glow
  swap "$ours/build/tree/src/bar.rs" 'line 10 glow' 'line 10 glow more'
  works "a later patch can stand on an earlier one" save 20-more
  swap "$ours/build/tree/src/side.rs" '^item 20$' 'item 20 panel'
  echo new >"$ours/build/tree/src/panel.rs"
  works "a patch can add a file" save 30-panel
  swap "$ours/build/tree/src/bar.rs" '^line 30$' 'line 30 glow'
  works "an old patch can be added to" save 10-glow
  is "and keeps its reason" "$(head -1 "$ours/savannah/patches/10-glow.patch")" 'Why glow is there.'
  is "in the patch that was named" "$(grep -c '^+line 30 glow' "$ours/savannah/patches/10-glow.patch")" 1
  works "all of them apply" check
  works "and give a tree" tree
  works "which is left alone while no patch changes" tree
  said "no patch changed" || no "it says so"
  echo '# a word' | cat - "$ours/savannah/patches/30-panel.patch" >"$work/swap" && cat "$work/swap" >"$ours/savannah/patches/30-panel.patch"
  works "and made again when one does" tree
  said "ok      30-panel" || no "every patch is applied again"
  sed 1d "$ours/savannah/patches/30-panel.patch" >"$work/swap" && cat "$work/swap" >"$ours/savannah/patches/30-panel.patch"
  is "no file of Ardia's changed on the branch" "$(git -C "$ours" status --porcelain -- src)" ""
  git -C "$ours" add -A && git -C "$ours" commit -qm 'patches'

  echo 'ours, changed' >"$ours/savannah/src/ours.rs" && echo job >"$ours/ours.yml"
  git -C "$ours" add -A && git -C "$ours" commit -qm 'a new file of ours'
  echo 'ours, changed again' >"$ours/savannah/src/ours.rs"
  swap "$ours/build/tree/src/side.rs" '^item 30$' 'item 30 glow'
  works "an edit is saved in the middle of other work" save 10-glow
  is "without a word from git" "$(grep -cE '^(error|fatal)' "$work/said" || true)" 0
  is "and the tree is left as the patches make it" "$(git -C "$ours/build/tree" status --porcelain)" ""
  git -C "$ours" commit -qam 'more of ours'
}

part_new_ardia() {
  start_patched
  swap "$ours/build/tree/src/side.rs" '^item 20$' 'item 20 panel'
  echo new >"$ours/build/tree/src/panel.rs"
  tool save 30-panel
  swap "$ours/build/tree/src/bar.rs" '^line 30$' 'line 30 glow'
  tool save 10-glow
  git -C "$ours" add -A && git -C "$ours" commit -qm 'more patches'

  swap "$ardia/src/bar.rs" '^line 1$' 'line 1 new'
  sed -i.bak '3,5d' "$ardia/src/bar.rs" && rm "$ardia/src/bar.rs.bak"
  release v1.1.0
  works "a new Ardia that leaves our lines alone merges" sync
  said "ok      20-more" || no "every patch is checked after a merge"
  works "and gives a tree" tree
  is "with its change and ours" "$(grep -cE '^line (1 new|10 glow more|30 glow)$' "$ours/build/tree/src/bar.rs")" 3
  works "a second sync has nothing to do" sync
  said "already has v1.1.0" || no "a second sync says so"

  swap "$ardia/src/side.rs" '^item 20$' 'item 20 theirs'
  release v1.2.0-nightly.1
  works "a nightly is not a release" sync
  said "already has v1.1.0" || no "a nightly is passed over"
  release_check() { tool check v1.2.0-nightly.1; }
  if release_check; then no "check on a later Ardia finds what will break"; fi
  said "BROKEN  30-panel" && ok "check on a later Ardia finds what will break" || no "check names the patch"
  git -C "$ardia" tag v1.2.0
  refuses "a changed line of ours stops the update" "fix 30-panel" sync
  refuses "and the tree" "no longer applies: 30-panel" tree
  works "fix opens the patch" fix 30-panel
  said "conflict: build/tree/src/side.rs" || no "fix says where"
  refuses "it can't be saved half done" "conflict marks left" save 30-panel
  awk '/^<<<<<<< /{print "item 20 theirs panel"; skip=1} !skip{print} /^>>>>>>> /{skip=0}' "$ours/build/tree/src/side.rs" >"$work/side" && cat "$work/side" >"$ours/build/tree/src/side.rs"
  refuses "nor into another patch" "in the middle of fixing 30-panel" save 10-glow
  works "done, it is saved" save 30-panel
  is "with the file it adds" "$(grep -c '^+new' "$ours/savannah/patches/30-panel.patch")" 1
  is "without the old line" "$(grep -c '^-item 20 theirs$' "$ours/savannah/patches/30-panel.patch")" 1
  works "and everything applies again" check
  works "fixing what isn't broken does nothing" fix 30-panel
  said "nothing to fix" || no "it says so"
  git -C "$ours" commit -qam 'fixed'

  echo mine >>"$ours/src/bar.rs"
  git -C "$ours" commit -qam 'edited in place'
  works "an edit to Ardia's own file is called out" check
  said "WARNING" && said "src/bar.rs" || no "it names the file"
  works "status answers" status
  said "newest    v1.2.0" || no "status knows the newest release"
  works "replay answers" replay 30
}

part_stop() {
  local pid app
  start
  app="$(cd "$ours" && pwd)/build/app.noindex/[savannardia].app/Contents/MacOS/ardia"
  (exec -a "$app" sleep 60) &
  pid=$!
  for _ in {1..100}; do [[ "$(ps -p "$pid" -o command= || true)" != *"$app"* ]] || break; sleep 0.1; done
  works "the app is found by its name with brackets" stop
  said "^stopped" || no "it says it stopped it"
  if wait "$pid" 2>/dev/null; then no "and it is stopped"; else ok "and it is stopped"; fi
  works "stopping nothing is fine" stop
  said "isn't running" || no "it says there was nothing"
}

# Patches 10-glow, and 20-more on top of it.
start_patched() {
  start
  tool tree
  swap "$ours/build/tree/src/bar.rs" '^line 10$' 'line 10 glow'
  tool save 10-glow
  swap "$ours/build/tree/src/bar.rs" '^line 10 glow$' 'line 10 glow more'
  tool save 20-more
  git -C "$ours" add -A && git -C "$ours" commit -qm 'patches'
}

sums() { (cd "$ours/savannah/patches" && find . -type f -exec cksum {} + | LC_ALL=C sort -k3); }

part_wrong_ref() {
  start
  refuses "check on what isn't there says so" "no commit nowhere" check nowhere
  tool tree && echo new >"$ours/build/tree/src/panel.rs" && tool save 10-new
  refuses "also when every patch only adds files" "no commit nowhere" check nowhere
  local head
  git -C "$ours" add -A && git -C "$ours" commit -qm patch
  head="$(git -C "$ours" rev-parse HEAD)"
  refuses "and so does sync" "no commit nowhere" sync nowhere
  is "which stays where it was" "$(git -C "$ours" rev-parse HEAD)" "$head"
  # One made in this very second is no exception.
  GIT_COMMITTER_DATE="$(($(date +%s) + 60)) +0000" git -C "$ours" commit -q --allow-empty -m now && git -C "$ours" update-ref refs/remotes/upstream/main HEAD
  works "no days are no commits" replay 0
  said "0 Ardia commits" || no "it says none"
}

part_git_settings() {
  start
  printf '[diff]\n\tnoprefix = true\n\texternal = false\n[color]\n\tui = always\n[status]\n\tshowUntrackedFiles = no\n' >"$work/gitconfig"
  export GIT_CONFIG_GLOBAL="$work/gitconfig"
  tool tree
  echo new >"$ours/build/tree/src/panel.rs"
  refuses "a new file counts as an edit, whatever git's settings" "aren't in a patch" tree
  swap "$ours/build/tree/src/bar.rs" '^line 10$' 'line 10 glow'
  works "and a patch is saved" save 10-glow
  works "that applies" check
  is "and reads as any other" "$(grep -c '^diff --git a/src/bar.rs b/src/bar.rs$' "$ours/savannah/patches/10-glow.patch")" 1
}

part_save_marks() {
  printf 'x\n<<<<<<< not a conflict\n' >"$work/sample"
  start
  cp "$work/sample" "$ardia/src/sample.txt" && echo one >"$ardia/src/my bar.rs" && release v1.0.1
  tool sync && tool tree || no "sync"
  echo new >"$ours/build/tree/src/panel.rs"
  works "marks in a file of Ardia's own are no conflict" save 10-new
  printf '<<<<<<< ours\none\n=======\ntwo\n>>>>>>> theirs\n' >"$ours/build/tree/src/my bar.rs"
  refuses "marks are found in a file with a space in its name" "conflict marks left" save 20-bar
  said "src/my bar.rs" || no "and it is named"
  git -C "$ours/build/tree" checkout -q -- .
  printf '<<<<<<< ours\n' >"$ours/build/tree/src/new.rs"
  refuses "and in a new file" "conflict marks left" save 20-bar
}

part_save_emptied() {
  start_patched
  swap "$ours/build/tree/src/bar.rs" 'line 10 glow more' 'line 10 glow'
  works "taking back all of a patch is saved" save 20-more
  said "nothing is left of 20-more" || no "it says the patch is gone"
  works "and what is left applies" check
  is "without an empty patch" "$(ls "$ours/savannah/patches")" "$(printf '10-glow.patch\nBASE')"
}

# A program that runs first for `tool` when it asks for $1. The body is on stdin; the real one is $real.
instead() {
  mkdir -p "$work/bin"
  { printf '#!/usr/bin/env bash\nreal=%q\n' "$(PATH="${PATH#"$work/bin:"}" command -v "$1" || echo false)"; cat; } >"$work/bin/$1"
  chmod +x "$work/bin/$1"
  PATH="$work/bin:${PATH#"$work/bin:"}"
}

part_save_unwritable() {
  start_patched
  local before; before="$(sums)"
  swap "$ours/build/tree/src/side.rs" '^item 5$' 'item 5 a'
  # Like a full disk: the second file it writes there doesn't arrive.
  instead cp <<'CP'
[[ "$*" != *patches* ]] || { for to; do :; done; [[ ! -d "$to" ]] || to="$to/$(basename "$1")"; printf half >"$to"; echo "no space left" >&2; exit 1; }
exec "$real" "$@"
CP
  if tool save 15-new; then no "a save that can't write says so"; fi
  is "and leaves every patch as it was" "$(sums)" "$before"
  is "and the edit where it was" "$(grep -c '^item 5 a$' "$ours/build/tree/src/side.rs")" 1
  # And one that stops when the first of them is in its place.
  rm "$work/bin/cp"
  instead mv <<'MV'
[[ "${*: -1}" != */patches/ ]] || { "$real" -f "$2" "${@: -1}"; echo "not permitted" >&2; exit 1; }
exec "$real" "$@"
MV
  refuses "one that stops halfway says so" "nothing was saved" save 05-new
  is "and every patch is as it was too" "$(sums)" "$before"
  is "with the edit where it was" "$(grep -c '^item 5 a$' "$ours/build/tree/src/side.rs")" 1
}

part_save_after_merge() {
  start_patched
  swap "$ardia/src/bar.rs" '^line 10$' 'line 10 theirs'
  release v1.1.0
  swap "$ours/build/tree/src/side.rs" '^item 5$' 'item 5 a'
  git -C "$ours" fetch -q --tags upstream && git -C "$ours" merge -q --no-edit v1.1.0
  tool save 30-side || no "saved"
  is "BASE is the commit the patches were made on, not one merged since" "$(git -C "$ours" show "$(cat "$ours/savannah/patches/BASE"):src/bar.rs" | sed -n 10p)" "line 10"
}

part_save_meanwhile() {
  start_patched
  # Someone goes on editing as the patches are written.
  instead git <<GIT
if [[ "\$*" == *commit-tree* && -e "$work/now" ]]; then rm "$work/now"; echo 'item 41 later' >>"$ours/build/tree/src/side.rs"; fi
exec "\$real" "\$@"
GIT
  swap "$ours/build/tree/src/bar.rs" '^line 30$' 'line 30 glow'
  : >"$work/now"
  tool save 10-glow || true
  is "an edit made during a save isn't lost" "$(tail -1 "$ours/build/tree/src/side.rs")" 'item 41 later'
  works "and can be saved next" save 20-more
  is "in the patch that was named" "$(grep -c '^+item 41 later' "$ours/savannah/patches/20-more.patch")" 1
}

part_save_laws() {
  start_patched
  local tree="$ours/build/tree" want tip before
  swap "$tree/src/side.rs" '^item 5$' 'item 5 a'
  swap "$tree/src/bar.rs" '^line 30$' 'line 30 b'
  mkdir "$tree/src/a dir" && printf 'with\0zero' >"$tree/src/a dir/[new] file" && chmod +x "$tree/src/a dir/[new] file"
  rm "$tree/version.env"
  want="$(cd "$tree" && GIT_INDEX_FILE="$work/index" git add -A && GIT_INDEX_FILE="$work/index" git write-tree)"
  works "any edit is saved" save 10-glow
  is "the patches make exactly what was edited" "$(git -C "$tree" rev-parse 'HEAD^{tree}')" "$want"
  tip="$(git -C "$tree" rev-parse HEAD)"
  git -C "$ours" worktree remove --force "$tree"
  works "a tree is made again" tree
  is "and is the same commit" "$(git -C "$tree" rev-parse HEAD)" "$tip"
  git -C "$ours" config core.abbrev 20
  works "and again, whatever git's settings" tree
  is "and is still the same" "$(git -C "$tree" rev-parse HEAD)" "$tip"
  before="$(sums)"
  refuses "saving nothing is refused" "nothing was edited" save 10-glow
  is "and changes nothing" "$(sums)" "$before"
  swap "$tree/src/bar.rs" 'line 10 glow more' 'line 10 glow most'
  refuses "an edit of a later patch's line can't go in an earlier one" "needs a later patch\|no longer applies" save 05-early
  is "and that changes nothing" "$(sums)" "$before"
}

part_save_twice_at_once() {
  local first second
  start_patched
  instead git <<GIT
if [[ "\$*" == *write-tree* && -n "\${SLOW:-}" && ! -e "$work/waited" ]]; then : >"$work/waited"; while [[ ! -e "$work/go" ]]; do sleep 0.1; done; fi
exec "\$real" "\$@"
GIT
  swap "$ours/build/tree/src/side.rs" '^item 5$' 'item 5 a'
  (cd "$ours" && SLOW=1 ./savannah.sh save 30-first) >"$work/first" 2>&1 &
  while [[ ! -e "$work/waited" ]]; do sleep 0.1; done
  first=$!
  tool save 40-second & second=$!
  # The first goes on once the second says that it waits, or is done without.
  for _ in {1..300}; do
    if ! kill -0 "$second" 2>/dev/null || grep -q "^waiting for another" "$work/said"; then break; fi
    sleep 0.1
  done
  grep -q "^waiting for another" "$work/said" || { : >"$work/go"; no "a second save says that it waits"; }
  : >"$work/go"
  if wait "$second"; then no "a second save waits for the first, which has the edit then"; fi
  said "^waiting for another" && said "nothing was edited" || no "a second save waits for the first, which has the edit then"
  ok "a second save waits for the first, which has the edit then"
  wait "$first" || no "the first one is saved"
  is "so it is in one patch" "$(grep -l '^+item 5 a' "$ours"/savannah/patches/*.patch | wc -l | tr -d ' ')" 1
  # What git leaves running, as after a fetch, is no reason to wait.
  rm "$work/waited"
  instead git <<GIT
[[ "\$*" != *write-tree* || -e "$work/waited" ]] || { : >"$work/waited"; sleep 30 >/dev/null 2>&1 & echo \$! >"$work/left"; }
exec "\$real" "\$@"
GIT
  swap "$ours/build/tree/src/side.rs" '^item 6$' 'item 6 a'
  works "a program that outlives it" save 30-first
  is "doesn't keep the next one waiting" "$(perl -e 'open(my $lock, ">", $ARGV[0]); print flock($lock, 6) ? "free" : "taken"' "$ours/build/busy")" free
  kill "$(cat "$work/left")"
}

part_sync_laws() {
  start_patched
  git -C "$ours" mv src/side.rs src/moved.rs && git -C "$ours" commit -qm 'moved in place'
  works "a file of Ardia's that was moved" check
  said "src/side.rs" || no "is called out"
  ok "is called out"
  git -C "$ours" reset -q --hard HEAD^
  echo theirs >"$ardia/src/panel.rs" && release v1.1.0
  echo mine >"$ours/src/panel.rs"
  local head; head="$(git -C "$ours" rev-parse HEAD)"
  refuses "a file in the way stops a merge" "couldn't merge v1.1.0" sync
  is "which leaves the branch where it was" "$(git -C "$ours" rev-parse HEAD)" "$head"
  is "and the file" "$(cat "$ours/src/panel.rs")" mine
  rm "$ours/src/panel.rs"
  swap "$ours/src/bar.rs" '^line 1$' 'line 1 mine' && git -C "$ours" commit -qam 'edited in place'
  swap "$ardia/src/bar.rs" '^line 1$' 'line 1 theirs' && release v1.2.0
  head="$(git -C "$ours" rev-parse HEAD)"
  refuses "a real conflict stops it too" "it belongs in a patch" sync
  is "and is undone" "$(git -C "$ours" rev-parse HEAD) $(git -C "$ours" status --porcelain)" "$head "
  git -C "$ardia" tag -d v1.0.0 v1.1.0 v1.2.0 >/dev/null && git -C "$ours" tag -d v1.0.0 v1.1.0 v1.2.0 >/dev/null
  refuses "no release at all is said" "no release" sync
}

# As GitHub makes the tree.
part_at_once() {
  start
  works "a tree without patches can be made at once" tree
  swap "$ours/build/tree/src/bar.rs" '^line 10$' 'line 10 glow'
  tool save 10-glow
  swap "$ours/build/tree/src/bar.rs" 'line 10 glow' 'line 10 glow more'
  tool save 20-more
  local one; one="$(git -C "$ours/build/tree" rev-parse 'HEAD^{tree}')"
  rm "$ours/build/tree.key"
  export SAVANNAH_AT_ONCE=yes
  works "all patches at once" tree
  is "in one commit" "$(git -C "$ours/build/tree" log --format=%s | wc -l | tr -d ' ')" 1
  is "give the same files" "$(git -C "$ours/build/tree" rev-parse 'HEAD^{tree}')" "$one"
  works "and check agrees" check
  swap "$ours/savannah/patches/20-more.patch" '^-line 10 glow$' '-line 10 other'
  refuses "one that doesn't apply is named here too" "BROKEN  20-more" tree
}

part_tree_names() {
  start_patched
  tool tree
  git -C "$ours" mv savannah/patches/20-more.patch savannah/patches/25-more.patch
  works "a patch with another name makes the tree again" tree
  is "which knows it by that name" "$(git -C "$ours/build/tree" log -1 --format=%s)" 25-more
}

# An installed app and a newer built one, with the folders of this test in place of the Mac's.
start_built() {
  start
  apps="$work/Applications"
  export HOME="$work/home"
  mkdir -p "$apps" "$HOME" "$ours/build/app.noindex/[savannardia].app/Contents" "$apps/[savannardia].app/Contents"
  sed "s|/Applications/|$apps/|g" "$here/savannah.sh" >"$ours/savannah.sh"
  echo new >"$ours/build/app.noindex/[savannardia].app/Contents/version"
  echo old >"$apps/[savannardia].app/Contents/version"
  # Never the Dock of the Mac this runs on. In this one the app is pinned.
  instead defaults <<<'echo com.imbencetsx.savannardia'
  instead killall <<<"echo \"\$1\" >>'$work/restarted'"
}

installed() { cat "$apps/[savannardia].app/Contents/version" 2>&1; }

part_install() {
  local apps
  start_built
  instead cp <<'CP'
if [[ "$1" == -cR ]]; then mkdir -p "$3/Contents"; echo half >"$3/Contents/version"; exit 1; fi
exec "$real" "$@"
CP
  works "a copy that stops halfway is made again" install
  is "and is whole" "$(installed) $(ls "$apps/[savannardia].app")" "new Contents"
  is "with nothing beside it" "$(ls "$apps")" "[savannardia].app"
  is "a Dock that never saw its icon plug-in starts again" "$(cat "$work/restarted")" Dock

  # These are only on a Mac, and this runs on GitHub's Linux too.
  if [[ "$(uname)" == Darwin ]]; then
    rm "$work/restarted"
    plutil -create xml1 "$apps/[savannardia].app/Contents/Info.plist"
    plutil -insert NSDockTilePlugIn -string DockTile.plugin "$apps/[savannardia].app/Contents/Info.plist"
    echo picked >"$apps/[savannardia].app/Icon"$'\r'
    xattr -wx com.apple.FinderInfo "$(printf '0%.0s' {1..16})0400$(printf '0%.0s' {1..44})" "$apps/[savannardia].app"
    works "an app with a picked icon is replaced" install
    is "and has that icon still" "$(cat "$apps/[savannardia].app/Icon"$'\r') $(xattr -px com.apple.FinderInfo "$apps/[savannardia].app" | tr -d ' \n' | cut -c17-20)" "picked 0400"
    is "with the Dock left alone" "$(ls "$work/restarted" 2>/dev/null)" ""
  fi

  echo newer >"$ours/build/app.noindex/[savannardia].app/Contents/version"
  instead mv <<'MV'
[[ "$1" != *.new ]] || { echo "not permitted" >&2; exit 1; }
exec "$real" "$@"
MV
  if tool install; then no "an app that can't be put in place is no success"; fi
  is "and the old one is still there" "$(installed)" new

  # As a Mac that lost power between the two moves leaves it.
  mv "$apps/[savannardia].app" "$apps/[savannardia].app.old"
  instead cp <<<'exit 1'
  if tool install; then no "a copy that fails is no success"; fi
  is "and the one set aside is back" "$(installed)" new
}

part_build() {
  local apps step
  start
  mkdir -p "$ardia/scripts" "$ardia/crates/ardia-app/resources" "$ours/savannah/"{icons/savannah.icon,cli,release,terminal,dock,plugin/savannah}
  cat >"$ardia/scripts/build-gpui-macos.sh" <<'BUILD'
#!/usr/bin/env bash
for out; do :; done
mkdir -p "$out/Ardia.app/Contents/Resources" "$out/Ardia.app/Contents/Helpers"
echo "$ARDIA_RELEASE_VERSION" >"$out/Ardia.app/Contents/version"
BUILD
  chmod +x "$ardia/scripts/build-gpui-macos.sh"
  echo '<plist/>' >"$ardia/crates/ardia-app/resources/Ardia.entitlements"
  printf 'ARDIA_VERSION=1.1.0\nARDIA_BUILD=2\n' >"$ardia/version.env"
  release v1.1.0
  touch "$ours/savannah/icons/AppIcon.icns" "$ours/savannah/cli/savannardia" "$ours/savannah/plugin/savannah/plugin.json"
  for step in cli/build.sh release/licences.sh terminal/build.sh dock/build.sh; do printf '#!/bin/sh\n[ ! -e "%s/broken" ]\n' "$work" >"$ours/savannah/$step"; chmod +x "$ours/savannah/$step"; done
  git -C "$ours" add -A && git -C "$ours" commit -qm 'parts'
  for step in plutil xcrun codesign caffeinate; do instead "$step" <<<'exit 0'; done
  instead cp <<'CP'
[[ "$1" != -cR ]] || { shift; set -- -R "$@"; }
exec "$real" "$@"
CP
  export SAVANNAH_SIGN=-
  tool sync || no "sync"
  works "an app is built" build
  apps="$ours/build/app.noindex"
  is "as Ardia's version" "$(installed)" 1.1.0
  echo finished >"$apps/[savannardia].app/Contents/version"
  : >"$work/broken"
  if tool build; then no "a build that fails says so"; fi
  is "and leaves the last finished one, never half of one, to install" "$(installed)" finished
}

# What savannah/linux does, on any system: our own uname, and the folders of this test in place of the computer's.
start_linux() {
  start
  mkdir -p "$ours/savannah/linux" "$work/opt" "$work/etc"
  sed "s|^app=/opt/|app=$work/opt/|" "$here/savannah/linux/commands.sh" >"$ours/savannah/linux/commands.sh"
  sed "s|^app=/opt/savannardia share=/usr/local/share command=/usr/local/bin/|app=$work/opt/savannardia share=$work/share command=$work/bin/|; s|/etc/apparmor.d/|$work/etc/|g" \
    "$here/savannah/linux/install.sh" >"$work/install.sh"
  instead uname <<<'echo Linux'
  instead id <<<'echo 0'
  instead chown <<<'exit 0'
}

part_linux() {
  local pid
  start_linux
  mkdir -p "$ours/build/linux"
  # The number of an app that is long gone, given to another program since.
  sleep 60 &
  pid=$!
  echo "$pid" >"$ours/build/linux/pid"
  works "a program that only has the app's old number" stop
  if kill -0 "$pid" 2>/dev/null; then ok "is left alone"; else no "is left alone"; fi
  kill "$pid"
  # One that reads a file of the app's.
  perl -e 'sleep 60' "$work/opt/savannardia/lib/ardia/COMMIT" &
  pid=$!
  echo "$pid" >"$ours/build/linux/pid"
  works "and one that only names a file of the app's" stop
  if kill -0 "$pid" 2>/dev/null; then ok "is too"; else no "is too"; fi
  kill "$pid"
  mkdir -p "$work/opt/savannardia/lib/ardia"
  (exec -a "$work/opt/savannardia/lib/ardia/ardia" sleep 60) &
  pid=$!
  echo "$pid" >"$ours/build/linux/pid"
  for _ in {1..100}; do [[ "$(ps -p "$pid" -o command= || true)" != *"$work/opt"* ]] || break; sleep 0.1; done
  works "and the app itself" stop
  if wait "$pid" 2>/dev/null; then no "is stopped"; else ok "is stopped"; fi

  mkdir -p "$work/app/lib/ardia"
  echo new >"$work/app/COMMIT"
  printf '#!/bin/sh\n' >"$work/app/lib/ardia/ardia" && chmod +x "$work/app/lib/ardia/ardia"
  mv "$work/opt/savannardia" "$work/opt/savannardia.old"
  echo old >"$work/opt/savannardia.old/COMMIT"
  instead cp <<<'echo "no space left" >&2; exit 1'
  if bash "$work/install.sh" "$work/app" >"$work/said" 2>&1; then no "an install that can't copy says so"; fi
  is "and one stopped earlier is put back first" "$(cat "$work/opt/savannardia/COMMIT")" old
  instead cp <<'CP'
[[ "$2" != --preserve* ]] || set -- -R "${@:3}"
exec "$real" "$@"
CP
  instead mv <<'MV'
[[ "$1" != *.new ]] || { echo "not permitted" >&2; exit 1; }
exec "$real" "$@"
MV
  if bash "$work/install.sh" "$work/app" >"$work/said" 2>&1; then no "nor one that can't be put in place"; fi
  is "and the old one is still there" "$(cat "$work/opt/savannardia/COMMIT")" old
}

part_command() {
  export HOME="$work/home" ARDIA_DATA_DIR="$work/data"
  mkdir -p "$ARDIA_DATA_DIR/ProgramsV3/cli/current/bin"
  instead ardia <<<'exit 0'
  cp "$work/bin/ardia" "$ARDIA_DATA_DIR/ProgramsV3/cli/current/bin/ardia"
  for client in claude codex; do instead "$client" <<<"echo \"$client \$*\" >>\"$work/told\""; done
  if "$here/savannah/cli/savannardia" mcp install --client >"$work/said" 2>&1; then no "--client without a name is refused"; fi
  said usage && [[ ! -e "$work/told" ]] || no "--client without a name is refused"
  ok "--client without a name is refused"
  "$here/savannah/cli/savannardia" mcp install --client codex >"$work/said" 2>&1 || no "one client is told"
  is "one client is told, and no other" "$(grep -c claude "$work/told")" 0

  # One build of it that is kept already, so nothing is fetched.
  local key
  mkdir -p "$work/ardia/apps/browser"
  printf '"name": "cli",\n"version": "1.2.3",\n' >"$work/ardia/apps/browser/official-plugins.json"
  key="1.2.3-$(shasum -a 256 <"$here/savannah/cli/still-shots.patch" | cut -c1-12)"
  mkdir -p "$work/kept/$key/bin" && cp "$work/bin/ardia" "$work/kept/$key/bin/ardia-core"
  instead cp <<'CP'
if [[ "$1" == -cR ]]; then mkdir -p "$3"; exit 1; fi
exec "$real" "$@"
CP
  "$here/savannah/cli/build.sh" "$work/ardia" "$work/kept" "$work/command" >"$work/said" 2>&1 || no "the kept build is used"
  is "a copy that stops halfway is made again" "$(ls "$work/command")" bin
}

part_shells() {
  local file files
  cd "$here"
  files="$(git ls-files savannah.sh 'savannah/*.sh' savannah/cli/savannardia savannah/linux/launch savannah/release/deb)"
  for file in $files; do bash -n "$file" || no "$file can be read"; done
  ok "every shell script can be read"
  if command -v shellcheck >/dev/null; then
    # `a= b=c` is how these set an empty one.
    if shellcheck -S warning -e SC1007 $files >"$work/said"; then ok "and shellcheck has nothing to say"; else no "and shellcheck has nothing to say"; fi
  elif [[ -n "${CI:-}" && "$(uname)" == Linux ]]; then no "shellcheck has to be there in CI"
  else printf '  --  shellcheck is not installed, so it was skipped: brew install shellcheck\n'; fi
}

part_help() {
  local named known command
  start
  tool help
  known="$(sed -n '/^  case "\$command" in/,/^  esac/p' "$here/savannah.sh" | sed -n 's/^    \([a-z][a-z |]*\)).*/\1/p' | tr -d ' ' | tr '|' '\n' | sort)"
  named="$(sed -n 's/^  *\.\/savannah\.sh \([a-z]*\).*/\1/p' "$work/said" | sort -u)"
  is "the help names every command, and no other" "$named" "$known"
  for command in $known; do
    grep -qE "^cmd_$command\(\)" "$here/savannah.sh" || no "$command is there"
  done
  ok "and all of them are there"
  refuses "another word is no command" "no command 'nothing'" nothing
}

parts() { declare -F | sed -n 's/^declare -f part_//p'; }

if [[ $# -gt 0 ]]; then
  for part in "$@"; do "part_$part"; done
  exit
fi
parts | xargs -P 4 -I{} bash -c '"$1" "$2" >"$3/$2.log" 2>&1 || echo "$2" >>"$3/failed"' _ "$here/savannah/test/tool.sh" {} "$work"
for part in $(parts); do printf '%s\n' "$part"; cat "$work/$part.log"; done
[[ ! -s "$work/failed" ]] || { printf 'failed: %s\n' "$(tr '\n' ' ' <"$work/failed")" >&2; exit 1; }
printf '%s passed\n' "$(cat "$work"/*.log | grep -c '^  ok ')"
