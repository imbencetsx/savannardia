#!/usr/bin/env bash
# What macOS makes of the app when it was downloaded: downloaded.sh APP ad-hoc|developer-id|notarized
# On GitHub's machine only: it opens a window of macOS's own. Leaves the app allowed, as notes.md says to do it.
set -euo pipefail
app=$1 how=$2
xattr -p com.apple.quarantine "$app"
said=$(spctl --assess --type execute --verbose=4 "$app" 2>&1) && accepted=yes || accepted=no
printf '%s\n' "$said"
if [[ $how == notarized ]]; then
  [[ $accepted == yes ]]
  xcrun stapler validate "$app"
  exit
fi
# A signature that doesn't hold is what macOS calls "damaged", and nobody can allow that. One it doesn't know is only refused.
if grep -Ei 'damaged|invalid|sealed|modified|missing|no resources' <<<"$said"; then exit 1; fi
[[ $accepted == no ]]

if [[ -n "${GITHUB_ACTIONS:-}" ]]; then
  since=$(date '+%Y-%m-%d %H:%M:%S')
  # It waits for an answer to macOS's question, which nobody gives here.
  open -n "$app" &
  asking=$!
  sleep 15
  screencapture -x dist/gatekeeper.png || echo "no picture of what macOS said"
  log show --start "$since" --style compact --predicate 'process == "syspolicyd" OR process == "CoreServicesUIAgent"' 2>/dev/null |
    grep -iE 'savannardia|prompt|damaged|malware|verdict' | tail -40 || true
  if pgrep -f "$app/Contents/MacOS/" >/dev/null; then echo "macOS opened it without asking"; pkill -f "$app/Contents/MacOS/" || true; fi
  killall CoreServicesUIAgent 2>/dev/null || true
  kill "$asking" 2>/dev/null || true
  wait "$asking" 2>/dev/null || true
fi
xattr -dr com.apple.quarantine "$app"
if xattr -p com.apple.quarantine "$app" 2>/dev/null; then exit 1; fi
