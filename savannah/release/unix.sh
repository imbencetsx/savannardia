#!/usr/bin/env bash
# Package the release, then exercise the copies people get: out of the DMG, the tarball and the .deb.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^ARDIA_VERSION=//p' version.env)
work=$(cd "$(mktemp -d /tmp/savannah.XXXXXXXX)" && pwd -P)
export SAVANNAH_DATA="$work/profile" ARDIA_DATA_DIR="$work/profile"
mkdir -p dist
running=
mounted=

gone() {
  for _ in {1..100}; do
    kill -0 "$1" 2>/dev/null || return 0
    sleep 0.2
  done
  echo "The browser this check opened is still running" >&2
  return 1
}
# Shutdown flushes session files asynchronously. Wait before removing the profile.
quit() {
  local pid=$running
  running=
  [[ -n "$pid" ]] || return 0
  kill "$pid" 2>/dev/null || true
  gone "$pid"
}
cleanup() {
  quit || exit 1
  [[ -z "$mounted" ]] || hdiutil detach -quiet -force "$mounted" || true
  rm -rf "$work"
}
trap cleanup EXIT

has_licences() {
  local file
  for file in LICENSE LICENSE.Apache-2.0 NOTICE NOTICE.savannardia SOURCE; do test -s "$1/$file"; done
  grep -Fq "/tree/$(git rev-parse HEAD)" "$1/SOURCE"
}

# Opens the installed Linux app as a person would, with its own folders in $1.
opens_in_home() {
  local home=$1 data="$1/.local/share/savannardia"
  mkdir -p "$home/.config" "$home/.local/share"
  rm -f "$data/ArdiaControl.sock"
  env -u ARDIA_DATA_DIR HOME="$home" XDG_CONFIG_HOME="$home/.config" XDG_DATA_HOME="$home/.local/share" \
    ARDIA_BACKGROUND=1 setsid /opt/savannardia/lib/ardia/ardia-launch >"$home/log" 2>&1 </dev/null &
  running=$!
  for _ in {1..60}; do
    if [[ -S "$data/ArdiaControl.sock" && -d "$data/Chromium" ]]; then break; fi
    sleep 1
  done
  if [[ ! -S "$data/ArdiaControl.sock" || ! -d "$data/Chromium" ]]; then
    tail -40 "$home/log" >&2
    return 1
  fi
  for _ in {1..30}; do [[ -n "${2:-}" && ! -e "$2" ]] || break; sleep 1; done
  quit
}

nothing_left() {
  local left
  left=$(find /opt/savannardia /etc/apparmor.d/savannardia /usr/bin/savannardia /usr/local/bin/savannardia \
    /usr/share/applications /usr/share/icons /usr/share/doc/savannardia /usr/local/share \
    \( -path '/opt/*' -o -name 'savannardia*' \) 2>/dev/null || true)
  [[ -z "$left" ]] || { printf 'Left behind:\n%s\n' "$left" >&2; return 1; }
}

# On a Mac, a push checks a build that is quick to make. On Linux SAVANNAH_PROFILE itself says which.
[[ -n "${SAVANNAH_BUILT:-}" ]] || ./savannah.sh build ${SAVANNAH_PROFILE:+--fast}
case "$(uname)" in
  Linux)
    if grep -Fq "warning: no prebuilt Linux engine" build/build.log; then exit 1; fi
    stage=build/linux/app
    test "$(cat "$stage/lib/ardia/VERSION")" = "$version"
    test ! -e "$stage/lib/ardia/ardia-update-verify"
    test -x "$stage/lib/ardia/Resources/Savannah/terminal/terminal"
    ghostty=$(sed -n 's/^ghostty=//p' savannah/terminal/program/build.sh)
    export GHOSTTY_VT="$PWD/build/ghostty/library-vt-$ghostty"
    for check in "clippy --all-targets --quiet" test; do
      # shellcheck disable=SC2086
      CARGO_TARGET_DIR="$PWD/build/terminal" cargo $check --locked --release --manifest-path savannah/terminal/program/Cargo.toml
    done
    cp LICENSE LICENSE.Apache-2.0 NOTICE savannah/linux/install.sh "$stage/"
    # The same format, made by all cores where pigz is there, as on GitHub.
    tar -C build/linux -I "$(command -v pigz || echo gzip)" -cf dist/savannardia-linux-x64.tar.gz app
    tar -C "$work" -xzf dist/savannardia-linux-x64.tar.gz
    sudo "$work/app/install.sh" "$work/app"
    cmp "$work/app/COMMIT" /opt/savannardia/COMMIT
    diff -qr "$work/app/lib" /opt/savannardia/lib
    has_licences /opt/savannardia/lib/ardia/Licenses
    resources=/opt/savannardia/lib/ardia/Resources/Savannah
    ;;
  Darwin)
    app="$PWD/build/app.noindex/[savannardia].app"
    dmg=dist/savannardia-macos-arm64.dmg
    how=$(savannah/release/mac.sh "$app" "$dmg")
    echo "$how" >dist/savannardia-macos.signing
    # As a browser saves it: marked as downloaded, which is what makes macOS look at it.
    cp "$dmg" "$work/download.dmg"
    xattr -w com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$work/download.dmg"
    mkdir "$work/mnt" "$work/Applications"
    hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/mnt" "$work/download.dmg"
    mounted="$work/mnt"
    test "$(readlink "$mounted/Applications")" = /Applications
    export SAVANNAH_APP="$work/Applications/[savannardia].app"
    ditto "$mounted/[savannardia].app" "$SAVANNAH_APP"
    hdiutil detach -quiet "$mounted"
    mounted=
    app=$SAVANNAH_APP
    plist="$app/Contents/Info.plist"
    test "$(plutil -extract CFBundleShortVersionString raw "$plist")" = "$version"
    test "$(plutil -extract ArdiaEngineMatch raw "$plist")" = exact
    test -x "$app/Contents/Helpers/Terminal.app/Contents/MacOS/Terminal"
    test -x "$app/Contents/PlugIns/DockTile.plugin/Contents/MacOS/DockTile"
    has_licences "$app/Contents/Resources/Licenses"
    codesign --verify --deep --strict "$app"
    savannah/release/downloaded.sh "$app" "$how"
    resources="$app/Contents/Resources/Savannah"
    ;;
  *) exit 2 ;;
esac
cli="$resources/command/bin/ardia"
test -x "$cli"
./savannah.sh run
for _ in {1..60}; do
  if [[ -S "$ARDIA_DATA_DIR/ArdiaControl.sock" ]] &&
    "$cli" call status >"$work/status" && grep -qx 'started: true' "$work/status" &&
    "$cli" commands >"$work/commands" && grep -q '^savannah.typeClipboard ' "$work/commands"; then break; fi
  sleep 1
done
if [[ "$(uname)" == Linux ]]; then
  running=$(cat build/linux/pid)
else
  # Read to its end: ps fails when nobody reads the rest of what it says.
  running=$(ps -axo pid=,command= | app="$app/Contents/MacOS/" awk '
    { pid = $1; sub(/^ *[0-9]+ +/, "") }
    !found && index(tolower($0), tolower(ENVIRON["app"])) == 1 { print pid; found = 1 }')
fi
test -n "$running"
grep -Fx "version: $version" "$work/status"
grep -Fx 'started: true' "$work/status"
grep -E '^windows: [1-9]' "$work/status"
for command in toggleSpoof typeClipboard reload.1; do
  grep -F "savannah.$command " "$work/commands"
done
cmp "$resources/plugin/.savannah-build" "$ARDIA_DATA_DIR/Plugins/savannah/.savannah-build"
quit
[[ "$(uname)" == Linux ]] || exit 0

# A stock Ardia's old folder is there, and must not be taken for ours.
mkdir -p "$work/home/.config/ardia"
touch "$work/home/.config/ardia/Local State"
# An icon picked before: the dock reads it from the person's own desktop entry.
own="$work/home/.local/share"
mkdir -p "$own/savannardia"
chmod 700 "$own/savannardia"
echo '{"icon":"plum"}' >"$own/savannardia/app-icon.json"
opens_in_home "$work/home" "$own/applications/savannardia.desktop"
grep -Fx "Icon=$own/savannardia/app-icon-plum.png" "$own/applications/savannardia.desktop"
cmp savannah/icons/choices/plum.png "$own/savannardia/app-icon-plum.png"

# The .deb is made of what the tarball installed, then has to do the same by itself.
case "${GITHUB_REF:-}" in
  refs/tags/savannardia-v*) package_version=${GITHUB_REF#refs/tags/savannardia-v} ;;
  *) package_version="$version-0.g$(git rev-parse --short HEAD)" ;;
esac
deb=dist/savannardia-linux-x64.deb
python3 savannah/release/deb.py build/tree "$package_version" "$deb"
sudo apt-get install -y "./$deb"
cp -R "$work/home" "$work/home-deb"
test ! -e /usr/local/bin/savannardia
test "$(dpkg-query -W -f '${Version}' savannardia)" = "$package_version"
dpkg --verify savannardia
cmp "$work/app/COMMIT" /opt/savannardia/COMMIT
diff -qr "$work/app/lib" /opt/savannardia/lib
test -x /usr/bin/savannardia
test -s /usr/share/applications/savannardia.desktop
test -s /etc/apparmor.d/savannardia
opens_in_home "$work/home-deb"
sudo apt-get remove -y savannardia
nothing_left
test -d "$work/home-deb/.local/share/savannardia/Chromium"

# And the tarball's own way out.
sudo "$work/app/install.sh" "$work/app"
opens_in_home "$work/home"
sudo "$work/app/install.sh" --remove
nothing_left
test -d "$work/home/.local/share/savannardia/Chromium"
