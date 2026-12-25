#!/usr/bin/env bash
# Package the release, then exercise the copy that would be distributed.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^ARDIA_VERSION=//p' version.env)
work=$(mktemp -d /tmp/savannah.XXXXXXXX)
export SAVANNAH_DATA="$work/profile" ARDIA_DATA_DIR="$work/profile"
mkdir -p dist
started=false
cleanup() {
  if $started; then
    # Shutdown flushes session files asynchronously. Wait before removing the profile.
    local pid
    if [[ "$(uname)" == Linux ]]; then
      pid=$(cat build/linux/pid)
    else
      pid=$(ps -axo pid=,command= | awk -v app="$(pwd -P)/$app/Contents/MacOS/" '
        { pid = $1; sub(/^ *[0-9]+ +/, "") }
        index(tolower($0), tolower(app)) == 1 { print pid }')
    fi
    ./savannah.sh stop
    if [[ -n "$pid" ]]; then
      for _ in {1..100}; do
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.2
      done
      if kill -0 "$pid" 2>/dev/null; then echo "Scratch browser still running" >&2; exit 1; fi
    fi
  fi
  rm -rf "$work"
}
trap cleanup EXIT
./savannah.sh build
case "$(uname)" in
  Linux)
    if grep -Fq "warning: no prebuilt Linux engine" build/build.log; then exit 1; fi
    stage=build/linux/app
    test "$(cat "$stage/lib/ardia/VERSION")" = "$version"
    test ! -e "$stage/lib/ardia/ardia-update-verify"
    test -x "$stage/lib/ardia/Resources/Savannah/terminal/terminal"
    ghostty=$(sed -n 's/^ghostty=//p' savannah/linux/terminal.sh)
    GHOSTTY_VT="$PWD/build/ghostty/library-vt-$ghostty" CARGO_TARGET_DIR="$PWD/build/terminal" \
      cargo test --locked --release --manifest-path savannah/terminal/linux/Cargo.toml
    cp LICENSE LICENSE.Apache-2.0 NOTICE savannah/linux/install.sh "$stage/"
    tar -C build/linux -czf dist/savannardia-linux-x64.tar.gz app
    tar -C "$work" -xzf dist/savannardia-linux-x64.tar.gz
    sudo "$work/app/install.sh" "$work/app"
    cmp "$work/app/COMMIT" /opt/savannardia/COMMIT
    diff -qr "$work/app/lib" /opt/savannardia/lib
    resources=/opt/savannardia/lib/ardia/Resources/Savannah
    ;;
  Darwin)
    app='build/app.noindex/[savannardia].app'
    plist="$app/Contents/Info.plist"
    test "$(plutil -extract CFBundleShortVersionString raw "$plist")" = "$version"
    test "$(plutil -extract ArdiaEngineMatch raw "$plist")" = exact
    test -x "$app/Contents/Helpers/Terminal.app/Contents/MacOS/Terminal"
    codesign --verify --deep --strict "$app"
    resources="$app/Contents/Resources/Savannah"
    ;;
  *) exit 2 ;;
esac
cli="$resources/command/bin/ardia"
test -x "$cli"
./savannah.sh run
started=true
for _ in {1..60}; do
  if [[ -S "$ARDIA_DATA_DIR/ArdiaControl.sock" ]] &&
    "$cli" call status >"$work/status" && grep -qx 'started: true' "$work/status" &&
    "$cli" commands >"$work/commands" && grep -q '^savannah.typeClipboard ' "$work/commands"; then break; fi
  sleep 1
done
grep -Fx "version: $version" "$work/status"
grep -Fx 'started: true' "$work/status"
grep -E '^windows: [1-9]' "$work/status"
for command in toggleSpoof typeClipboard reload.1; do
  grep -F "savannah.$command " "$work/commands"
done
cmp "$resources/plugin/.savannah-build" "$ARDIA_DATA_DIR/Plugins/savannah/.savannah-build"
if [[ "$(uname)" == Linux ]]; then
  pid=$(cat build/linux/pid)
  ./savannah.sh stop
  for _ in {1..100}; do
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.2
  done
  if kill -0 "$pid" 2>/dev/null; then echo "Scratch browser still running" >&2; exit 1; fi
  started=false
  legacy_home="$work/home"
  legacy_data="$legacy_home/.local/share/savannardia"
  mkdir -p "$legacy_home/.config/ardia" "$legacy_home/.local/share"
  touch "$legacy_home/.config/ardia/Local State"
  # An icon picked before: the dock reads it from the person's own desktop entry.
  mkdir -m 700 "$legacy_data"
  echo '{"icon":"plum"}' >"$legacy_data/app-icon.json"
  env -u ARDIA_DATA_DIR HOME="$legacy_home" XDG_CONFIG_HOME="$legacy_home/.config" \
    XDG_DATA_HOME="$legacy_home/.local/share" ARDIA_BACKGROUND=1 \
    setsid /opt/savannardia/lib/ardia/ardia-launch >"$work/legacy.log" 2>&1 </dev/null &
  legacy_pid=$!
  stop_legacy() {
    kill "$legacy_pid" 2>/dev/null || true
    for _ in {1..100}; do
      kill -0 "$legacy_pid" 2>/dev/null || break
      sleep 0.2
    done
    rm -rf "$work"
  }
  trap stop_legacy EXIT
  for _ in {1..60}; do
    if [[ -S "$legacy_data/ArdiaControl.sock" ]] && [[ -d "$legacy_data/Chromium" ]]; then break; fi
    sleep 1
  done
  test -S "$legacy_data/ArdiaControl.sock"
  test -d "$legacy_data/Chromium"
  entry="$legacy_home/.local/share/applications/savannardia.desktop"
  for _ in {1..30}; do [[ ! -f "$entry" ]] || break; sleep 1; done
  grep -Fx "Icon=$legacy_data/app-icon-plum.png" "$entry"
  cmp savannah/icons/choices/plum.png "$legacy_data/app-icon-plum.png"
  kill "$legacy_pid" 2>/dev/null || true
  for _ in {1..100}; do
    kill -0 "$legacy_pid" 2>/dev/null || break
    sleep 0.2
  done
  if kill -0 "$legacy_pid" 2>/dev/null; then echo "Legacy-profile check browser still running" >&2; exit 1; fi
fi
