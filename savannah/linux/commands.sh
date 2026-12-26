# What ./savannah.sh does differently on Linux. It goes to /opt/savannardia, beside an Ardia and never over it.
# savannah.sh reads it in, so its names and its `set -e` are here too.
# shellcheck shell=bash disable=SC2154,SC2164

app=/opt/savannardia
stage="$root/build/linux/app"
pid_file="$root/build/linux/pid"

running() { pgrep -f "^$1/lib/ardia/ardia( |\$)"; }
installed_commit() { cat "$app/COMMIT" 2>/dev/null || true; }

cmd_build() {
  local version library engine blocker command terminal lists log="$root/build/build.log" ours entry name
  if edited; then say "building build/tree as it stands, with edits that aren't in a patch yet"; else cmd_tree; fi
  say "building; the whole log is build/build.log"
  cd "$tree"
  : >"$log"
  version="$(sed -n 's/^ARDIA_VERSION=//p' version.env)"
  [[ -n "$version" ]] || fail "missing Ardia version in version.env"
  # These mostly wait for the network, so they do it beside the compiler.
  rm -rf "$root/build/linux/command" "$root/build/linux/terminal"
  scripts/linux/fetch-engine.sh --nearest >"$root/build/engine.at" 2>"$root/build/engine.log" & engine=$!
  scripts/linux/fetch-ubo.sh >"$root/build/blocker.at" 2>"$root/build/blocker.log" & blocker=$!
  "$root/savannah/cli/build.sh" "$tree" "$root/build/cli" "$root/build/linux/command" & command=$!
  "$root/savannah/terminal/program/build.sh" "$root/build/linux/terminal" & terminal=$!
  library="$root/build/kept/libardia_app_host.so"
  if [[ -n "${GITHUB_ACTIONS:-}" && -f "$library" ]]; then
    say "with the app an earlier run compiled from the same files"
  else
    library="$(ARDIA_RELEASE_VERSION="$version" CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}" scripts/linux/build-gpui.sh app-lib --native --profile "${SAVANNAH_PROFILE:-release}" 2>>"$log")" || {
      grep -E -A8 '^error' "$log" | head -60 >&2
      fail "the build failed (above, or in build/build.log). savannah/linux/README.md has what it needs"
    }
    # Beside it, or above the folder its symbols are split off in.
    [[ -z "${GITHUB_ACTIONS:-}" ]] || "$root/savannah/release/kept.sh" keep "$library" "${library%/*/*}/libardia_app_host.d"
  fi
  wait $engine || { tail -5 "$root/build/engine.log" >&2; fail "there is no engine (above)"; }
  wait $blocker || { tail -5 "$root/build/blocker.log" >&2; fail "the content blocker couldn't be fetched (above)"; }
  cat "$root/build/engine.log" "$root/build/blocker.log" >>"$log"
  engine="$(<"$root/build/engine.at")" blocker="$(<"$root/build/blocker.at")"
  lists="$root/build/kept-blocker"
  [[ -z "${GITHUB_ACTIONS:-}" || ! -d "$lists" ]] || { mkdir -p "$blocker/ardia-seed" && cp "$lists/storage.json" "$blocker/ardia-seed/"; }
  rm -rf "$stage"
  mkdir -p "$(dirname "$stage")"
  python3 -I scripts/linux/package.py --out "$engine" --app-lib "$library" --content-blocker "$blocker" \
    --version "$version" --allow-host-glibc --stage-only "$stage" >>"$log" 2>&1 || { tail -5 "$log" >&2; fail "it couldn't be put together: build/build.log"; }
  [[ -z "${GITHUB_ACTIONS:-}" || -d "$lists" ]] || { mkdir -p "$lists" && cp "$stage/lib/ardia/Resources/Extensions/ublock/ardia-seed/storage.json" "$lists/"; }
  cd "$root"

  mv "$stage/lib/ardia/ardia-launch" "$stage/lib/ardia/ardia-launch-base"
  install -m 0755 savannah/linux/launch "$stage/lib/ardia/ardia-launch"
  ours="$stage/lib/ardia/Resources/Savannah"
  plugin_into "$ours/plugin"
  install -m 0755 savannah/cli/savannardia "$ours/savannardia"
  wait $command || fail "the command couldn't be built (above)"
  wait $terminal || fail "the terminal couldn't be built (above)"
  if [[ -d build/linux/command ]]; then mv build/linux/command "$ours/command"; fi
  if [[ -d build/linux/terminal ]]; then mv build/linux/terminal "$ours/terminal"; fi
  savannah/release/licences.sh "$stage/lib/ardia/Licenses"
  for entry in "$stage"/share/applications/ardia*.desktop; do
    name="$(basename "$entry")"
    sed -e "s|^Exec=ardia |Exec=$app/lib/ardia/ardia-launch |" -e 's/^Icon=ardia$/Icon=savannardia/' \
      -e 's/^StartupWMClass=ardia/StartupWMClass=savannardia/' -e "s/^\(Name=.*\)Ardia/\1$app_name/" "$entry" >"$stage/share/applications/savannardia${name#ardia}"
    rm "$entry"
  done
  rm -rf "$stage/share/icons"
  mkdir -p "$stage/share/icons"
  cp -R savannah/icons/hicolor "$stage/share/icons/"
  git rev-parse --short HEAD >"$stage/COMMIT"
  say "built build/linux/app"
}

cmd_install() {
  [[ -f "$stage/COMMIT" ]] || fail "nothing built yet: ./savannah.sh build"
  if running "$app" >/dev/null; then fail "quit $app_name first, then ./savannah.sh install"; fi
  sudo savannah/linux/install.sh "$stage"
  say "installed $app, and its command: savannardia --help"
}

# From where it is installed: Ubuntu lets Chromium's sandbox start only from there.
cmd_run() {
  [[ -x "$app/lib/ardia/ardia-launch" ]] || fail "not installed yet: ./savannah.sh install"
  local data="${SAVANNAH_DATA:-$HOME/.savannardia-scratch}"
  mkdir -p "$data" "$(dirname "$pid_file")"
  [[ -e "$data/onboarding.json" ]] || printf '{"version":1,"startedAt":1,"completedAt":1}' >"$data/onboarding.json"
  [[ -e "$data/telemetry.json" ]] || printf '{"sharing":false,"installId":null,"decidedAt":1,"askDoneAt":1}' >"$data/telemetry.json"
  ARDIA_BACKGROUND=1 ARDIA_DATA_DIR="$data" setsid "$app/lib/ardia/ardia-launch" >"$data/run.log" 2>&1 </dev/null &
  echo $! >"$pid_file"
  say "running hidden on $data"
}

cmd_stop() {
  local pid runs=
  pid="$(cat "$pid_file" 2>/dev/null || true)"
  # Its number may have gone to another program since, also to one that only reads a file of the app's.
  [[ -z "$pid" ]] || runs="$(ps -p "$pid" -o args= 2>/dev/null || true)"
  # Until the browser itself starts, a shell runs the script that starts it.
  if [[ "$runs" =~ ^(setsid |([^ ]*/)?(ba|da)?sh )?(.*) && "${BASH_REMATCH[4]}" == "$app/lib/ardia/"* ]] && kill "$pid" 2>/dev/null; then say "stopped"; else say "it isn't running"; fi
  rm -f "$pid_file"
}

cmd_compile() {
  edited || cmd_tree
  (cd "$tree" && cargo check -p ardia-app-host --profile dev-fast) || fail "it doesn't compile (above). In savannah/src, follow what Ardia renamed"
  say "it compiles"
}
