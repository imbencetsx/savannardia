#!/usr/bin/env bash
# Which systems a push has to be built and tested on, as platforms=[...] and windows=yes for the workflow.
# macos is the app and the tests of our Rust on one Mac; with RELEASE set the app alone, and macos-tests the tests.
# Reads the changed files, one a line. No list, or any file it doesn't know to belong to one system alone, is all of them.
set -euo pipefail
all=windows,linux,macos,macos-tests
files=$(cat)
answer() {
  local each list='' all="$1"
  # A free Mac is there at once, or only after 5 or 10 minutes. So a push waits for one, and a release, which compiles for longer, for two.
  [[ -n "${RELEASE:-}" ]] || all=${all/macos,macos-tests/macos}
  for each in ${all//,/ }; do
    if [[ "$each" == windows ]]; then echo windows=yes; else list="$list${list:+,}\"$each\""; fi
  done
  echo "platforms=[$list]"
  exit
}
[[ -n "$files" ]] || answer "$all"
only_in() { ! grep -qvE "$1" <<<"$files"; }
if only_in '^savannah/(linux/|release/deb|test/desktop-linux\.sh$)'; then answer linux; fi
if only_in '^savannah/(windows/|release/(windows|setup)[^/]*$|test/desktop-windows\.ps1$)'; then answer windows; fi
if only_in '^savannah/(dock/|terminal/[^/]+\.swift$|terminal/(build\.sh|Info\.plist)$|release/(mac|downloaded)\.sh$|test/fixtures/terminal-[a-z]+\.swift$)'; then answer macos,macos-tests; fi
# Every push runs those tests on Linux. Some of them need a Mac.
if only_in '^savannah/test/[^/]+\.test\.mjs$'; then answer macos-tests; fi
if only_in '^savannah/(site|try)/'; then answer ''; fi
answer "$all"
