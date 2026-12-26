#!/usr/bin/env bash
# On GitHub's machines: what an earlier run, of any branch, compiled from exactly the same files.
#   kept.sh get app|terminal|program|blocker   puts it in its place if there is one (found=yes), and names it (name=, folder=)
#   kept.sh keep LIBRARY DEPS          puts the compiled app where the workflow keeps it from, if its name covers all in it
# The name is a hash of everything that goes in: another input is another name. A release compiles its own.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
# Of savannah/, only this is compiled into the app. keep holds the compiler's own list of files against it.
ours=(src icons)

if [[ "$1" == keep ]]; then
  # The list spells them .../crates/x/src/../../../savannah/src/y.rs, on Windows with backslashes.
  held=$(tr -s ' ' '\n' <"$3" | tr '\\' '/' | tr -s / | sed -E -e ':a' -e 's|[^/.][^/]*/\.\./||' -e ta |
    awk '{ at = index($0, "/savannah/") } at { print substr($0, at + 10) }')
  grep -q '^src/' <<<"$held" || { echo "The compiler's list names none of our files, so it says nothing: $3" >&2; exit 1; }
  strange=$(grep -vE "^($(IFS='|'; echo "${ours[*]}"))/" <<<"$held" || true)
  [[ -z "$strange" ]] || { printf 'The app holds files that kept.sh does not name it after:\n%s\n' "$strange" >&2; exit 1; }
  mkdir -p build/kept
  cp "$2" build/kept/part
  mv build/kept/part "build/kept/$(basename "$2")"
  exit
fi

[[ "$1" == get ]]
case "$2" in
  app)
    folder=build/kept
    key() {
      # Ardia with our patches, what is ours, the machine and its compilers, and how it is built.
      # Not our workflow, which Ardia's folder for them holds: the flags it sets are below.
      git -C build/tree ls-tree -r HEAD | grep -v $'\t\\.github/workflows/savannah\\.yml$'
      git -C build/tree status --porcelain
      for part in "${ours[@]}"; do git rev-parse "HEAD:savannah/$part"; done
      echo "${ImageOS:?} ${ImageVersion:?}"
      # What compiles and links, and what it is compiled against. The rest differs from machine to machine: Ubuntu
      # hands an update to a few of them at a time.
      if [[ $RUNNER_OS == Linux ]]; then
        # It fails when one of these isn't there at all, and still names the others.
        packages=$(dpkg-query -W -f '${Package} ${Version}\n' '*-dev' 'gcc*' 'g++*' 'cpp*' 'libgcc*' 'libstdc++*' 'binutils*' 'mold*' 'lld*' 'clang*' \
          'libclang*' 'llvm*' 'libllvm*' 'cmake*' 'nasm*' 'make' 'pkg*conf*' perl python3 2>/dev/null || true)
        [[ -n "$packages" ]]
        grep -v ' $' <<<"$packages" | LC_ALL=C sort
      fi
      env | grep -E '^(CARGO|RUSTFLAGS|RUSTDOCFLAGS|CC|CXX|CFLAGS|CXXFLAGS|LDFLAGS|ARDIA|SAVANNAH_PROFILE)' | LC_ALL=C sort || true
      grep -hiE 'ARDIA_RELEASE_VERSION|CARGO' savannah/linux/commands.sh savannah/release/windows.ps1
      cat savannah/release/kept.sh
    } ;;
  terminal)
    # Ghostty's library. Its script pins the sources and the compiler.
    folder=build/ghostty/library-vt-$(sed -n 's/^ghostty=//p' savannah/terminal/program/build.sh)
    key() { echo "$ImageOS"; cat savannah/terminal/program/build.sh; } ;;
  program)
    # Windows' terminal, as it goes into the app: of its own files and the compiler.
    folder=build/windows-terminal
    key() {
      echo "${ImageOS:?}"
      git ls-tree -r HEAD -- savannah/terminal/program savannah/terminal/browser.md savannah/terminal/blind.md rust-toolchain.toml
    } ;;
  blocker)
    # The content blocker's lists, which the engine compiles in half a minute: of its version, and by this engine.
    # Ardia's script that would make them looks at these first, and makes its own if they don't fit.
    folder=build/kept-blocker
    key() {
      echo "$ImageOS"
      local from=(engine apps/browser/assets packages/ardiacore scripts/ubo scripts/linux scripts/windows crates/ardia-app/resources/ubo.sh)
      git -C build/tree ls-tree -r HEAD -- "${from[@]}"
      git -C build/tree status --porcelain -- "${from[@]}"
    } ;;
  *) exit 2 ;;
esac
key >"${RUNNER_TEMP:?}/kept-$2.txt"
hash=$(sha256sum <"$RUNNER_TEMP/kept-$2.txt")
name=kept-$2-$RUNNER_OS-$RUNNER_ARCH-${hash:0:24}
{ echo "name=$name"; echo "folder=$folder"; } | tee -a "$GITHUB_OUTPUT"
[[ -z "${KEPT_ANEW:-}" ]] || { echo "made anew here, whether or not a run has it"; exit 0; }

# Only what a run of this repository made: a fork's pull request can leave things here under any name.
id=$(gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?name=$name&per_page=100" --jq '
  [.artifacts[] | select(.expired | not) | select(.workflow_run.head_repository_id == .workflow_run.repository_id)][0].id // empty') || id=
[[ -n "$id" ]] || { echo "no run has made it yet"; exit 0; }
work=$(mktemp -d)
mkdir "$work/kept"
unpack() {
  # Git's bash on Windows has no unzip, but Windows' own tar reads a zip.
  if [[ $RUNNER_OS == Windows ]]; then "$(cygpath -S)/tar.exe" -xf "$(cygpath -m "$1")" -C "$(cygpath -m "$2")"; else unzip -q "$1" -d "$2"; fi
}
if gh api "repos/$GITHUB_REPOSITORY/actions/artifacts/$id/zip" >"$work/kept.zip" && unpack "$work/kept.zip" "$work/kept"; then
  mkdir -p "$(dirname "$folder")"
  mv "$work/kept" "$folder"
  echo "found=yes" | tee -a "$GITHUB_OUTPUT"
else
  echo "it couldn't be fetched, so it is made again"
fi
rm -r "$work"
