#!/usr/bin/env bash
# Puts the built Mac app in a DMG: mac.sh APP OUT.dmg
# Prints how it is signed: ad-hoc as ./savannah.sh build left it, or, once these are set, developer-id or notarized.
#   MAC_CERTIFICATE (a .p12 in base64), MAC_CERTIFICATE_PASSWORD
#   NOTARY_KEY (a .p8 in base64), NOTARY_KEY_ID, NOTARY_ISSUER
# Everything else it has to say goes to stderr.
set -euo pipefail
app=${1:?usage: mac.sh APP OUT.dmg}
dmg=${2:?usage: mac.sh APP OUT.dmg}
root=$(cd "$(dirname "$0")/../.." && pwd -P)
work=$(mktemp -d /tmp/savannah-dmg.XXXXXXXX)
certificate=${MAC_CERTIFICATE:-} password=${MAC_CERTIFICATE_PASSWORD:-} notary=${NOTARY_KEY:-}
unset MAC_CERTIFICATE MAC_CERTIFICATE_PASSWORD NOTARY_KEY
keychains=()
cleanup() {
  if [[ ${#keychains[@]} -gt 0 ]]; then
    security list-keychains -d user -s "${keychains[@]}" || true
    security delete-keychain "$work/sign.keychain-db" || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT
how=ad-hoc

sign() {
  local attempt
  for attempt in 1 2 3; do
    codesign --force --timestamp --sign "$identity" "$@" >&2 && return
    echo "signing failed (attempt $attempt), often no timestamp from Apple" >&2
    sleep 5
  done
  exit 1
}

# From the inside out. The engine's entitlements are the ones Ardia signs its own releases with.
sign_app() {
  local rights="$root/packages/ardiacore/scripts/signing" engine file
  engine=$(cd "$app/Contents/Frameworks/Chromium Framework.framework/Versions/Current" && pwd -P)
  for file in "$engine"/Libraries/*.dylib; do sign "$file"; done
  for file in "$engine"/Helpers/*; do
    case "$file" in
      *'Renderer).app') sign --options restrict,kill,runtime --entitlements "$rights/renderer.entitlements" "$file" ;;
      *'GPU).app') sign --options restrict,kill,runtime --entitlements "$rights/gpu.entitlements" "$file" ;;
      *) sign --options restrict,library,kill,runtime --preserve-metadata=identifier "$file" ;;
    esac
  done
  sign "$app/Contents/Frameworks/Chromium Framework.framework"
  for file in "$app"/Contents/Frameworks/*.dylib "$app"/Contents/Resources/Savannah/command/bin/*; do
    [[ ! -f "$file" ]] || sign --options runtime --entitlements "$rights/renderer.entitlements" "$file"
  done
  sign --options runtime "$app/Contents/Helpers/Terminal.app"
  sign "$app/Contents/PlugIns/DockTile.plugin"
  sign --options runtime --entitlements "$root/crates/ardia-app/resources/Ardia.entitlements" "$app"
  codesign --verify --deep --strict "$app" >&2
}

if [[ -n "$certificate" ]]; then
  while IFS= read -r line; do keychains+=("$line"); done < <(security list-keychains -d user | sed -E 's/^ *"(.*)"$/\1/')
  secret=$(uuidgen)
  security create-keychain -p "$secret" "$work/sign.keychain-db"
  security set-keychain-settings -lut 21600 "$work/sign.keychain-db"
  security unlock-keychain -p "$secret" "$work/sign.keychain-db"
  (umask 077 && base64 -D <<<"$certificate" >"$work/sign.p12")
  security import "$work/sign.p12" -k "$work/sign.keychain-db" -P "$password" -T /usr/bin/codesign >&2
  rm "$work/sign.p12"
  security set-key-partition-list -S apple-tool:,apple: -s -k "$secret" "$work/sign.keychain-db" >/dev/null
  security list-keychains -d user -s "$work/sign.keychain-db" "${keychains[@]}"
  identity=$(security find-identity -v -p codesigning "$work/sign.keychain-db" | awk '/Developer ID Application/ { print $2; exit }')
  [[ -n "$identity" ]] || { echo "MAC_CERTIFICATE holds no valid Developer ID Application certificate" >&2; exit 1; }
  sign_app
  how=developer-id
fi
notarize() { "$root/scripts/release/notarize.sh" "$1" "$work" >&2; }
if [[ $how == developer-id && -n "$notary" ]]; then
  (umask 077 && base64 -D <<<"$notary" >"$work/notary.p8")
  export NOTARY_KEY="$work/notary.p8"
  notarize "$app"
fi

python3 -m venv "$work/venv"
"$work/venv/bin/pip" install --quiet --disable-pip-version-check dmgbuild==1.6.7 >&2
# SIGN is there for a release, or trying one. For a look at the app, a quarter larger and six times as fast will do.
squeeze=ULFO
[[ -z "${SIGN:-}$certificate" ]] || squeeze=ULMO
cat >"$work/settings.py" <<'SETTINGS'
app = defines["app"]
files = [app]
symlinks = {"Applications": "/Applications"}
format = defines["format"]
window_rect = ((200, 160), (640, 360))
default_view = "icon-view"
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
icon_size = 112
text_size = 13
icon_locations = {app.rsplit("/", 1)[1]: (170, 170), "Applications": (470, 170)}
SETTINGS
# hdiutil now and then finds its own disk busy.
for attempt in 1 2 3; do
  rm -f "$dmg"
  if "$work/venv/bin/dmgbuild" -s "$work/settings.py" -D app="$app" -D format="$squeeze" savannardia "$dmg" >&2; then break; fi
  [[ $attempt -lt 3 ]] || exit 1
  sleep 10
done
hdiutil verify -quiet "$dmg"
if [[ $how == developer-id ]]; then
  sign "$dmg"
  if [[ -n "$notary" ]]; then
    notarize "$dmg"
    how=notarized
  fi
fi
echo "$how"
