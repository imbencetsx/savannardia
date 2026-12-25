#!/usr/bin/env bash
# Puts a built savannardia in /opt/savannardia, or takes it out again. Needs root.
#   sudo ./app/install.sh                        from the unpacked download; over an older one, it is an upgrade
#   sudo savannah/linux/install.sh build/linux/app
#   sudo savannah/linux/install.sh --remove      what you did in it stays in ~/.local/share/savannardia
set -euo pipefail

app=/opt/savannardia share=/usr/local/share command=/usr/local/bin/savannardia
profile=/etc/apparmor.d/savannardia policy=share/polkit-1/actions/dev.ardia.linux.policy
[[ "$(id -u)" == 0 ]] || { echo "install.sh: needs root (sudo)" >&2; exit 1; }

apparmor() { [[ ! -e /etc/apparmor.d/abi/4.0 ]] || ! command -v apparmor_parser >/dev/null || apparmor_parser "$@"; }
# What opens links and what draws menus keep lists of the entries there are.
listed() {
  ! command -v update-desktop-database >/dev/null || update-desktop-database -q "$share/applications" || true
  ! command -v gtk-update-icon-cache >/dev/null || gtk-update-icon-cache -qtf "$share/icons/hicolor" || true
}
if pgrep -f "^$app/lib/ardia/ardia( |\$)" >/dev/null; then echo "install.sh: quit savannardia first" >&2; exit 1; fi

if [[ "${1:-}" == --remove ]]; then
  [[ ! -e "$profile" ]] || { apparmor -R "$profile" || true; rm -f "$profile"; }
  rm -rf "$app" "$command" "$share"/applications/savannardia{,-little,-settings,-import}.desktop "$share"/icons/hicolor/*/apps/savannardia.png
  # Only ours: an Ardia installed since has put its own there.
  ! grep -qs '<!-- savannardia -->' "/usr/$policy" || rm -f "/usr/$policy"
  listed
  echo "removed $app"
  exit
fi

from="${1:-$(cd "$(dirname "$0")" && pwd)}"
[[ -f "$from/COMMIT" && -x "$from/lib/ardia/ardia" ]] || { echo "install.sh: $from isn't a built savannardia" >&2; exit 1; }

# Set aside by one that was stopped between the two moves below.
[[ -e "$app" || ! -e "$app.old" ]] || mv "$app.old" "$app"
rm -rf "${app:?}.new" "${app:?}.old"
mkdir -p "$app.new"
cp -R --preserve=mode,timestamps,links "$from/lib" "$from/COMMIT" "$app.new/"
chown -R 0:0 "$app.new"
chmod -R go-w "$app.new"
[[ ! -e "$app" ]] || mv "$app" "$app.old"
mv "$app.new" "$app" || { [[ ! -e "$app.old" ]] || mv "$app.old" "$app"; echo "install.sh: $app couldn't be put in place; the one before is still there" >&2; exit 1; }
rm -rf "${app:?}.old"

mkdir -p "$(dirname "$command")"
ln -sfn "$app/lib/ardia/Resources/Savannah/savannardia" "$command"
for entry in "$from"/share/applications/savannardia*.desktop; do
  install -D -m 0644 "$entry" "$share/applications/$(basename "$entry")"
done
for icon in "$from"/share/icons/hicolor/*/apps/savannardia.png; do
  install -D -m 0644 "$icon" "$share/${icon#"$from/share/"}"
done
# Desktops look for new icons only in a folder that changed.
touch "$share/icons/hicolor"
listed

# Asks who you are before it shows a password. An installed Ardia has it already.
if [[ ! -e "/usr/$policy" ]]; then
  { sed '/<action id="dev.ardia.linux.update">/,/<\/action>/d' "$from/$policy"; echo '<!-- savannardia -->'; } >"$app/policy"
  install -D -m 0644 "$app/policy" "/usr/$policy"
fi

# Ubuntu lets only named programs make the namespaces Chromium's sandbox is made of.
if [[ -e /etc/apparmor.d/abi/4.0 ]]; then
  cat >"$profile" <<PROFILE
abi <abi/4.0>,
include <tunables/global>

# Not named ardia, or it would take the place of an installed Ardia's. Ardia's launcher looks for this line:
# profile ardia $app/lib/ardia/ardia flags=(unconfined)
profile savannardia $app/lib/ardia/ardia flags=(unconfined) {
  userns,

  include if exists <local/savannardia>
}
PROFILE
  chmod 0644 "$profile"
  [[ "$(cat /sys/module/apparmor/parameters/enabled 2>/dev/null)" != Y ]] || apparmor -r "$profile"
fi

# Without one of these the app starts and closes again without a word.
missing=$({ LD_LIBRARY_PATH="$app/lib/ardia" ldd "$app/lib/ardia/ardia" "$app/lib/ardia/libardia_app.so" 2>/dev/null || true; } | awk '/not found/ && !seen[$1]++ { print "  " $1 }')
if [[ -n "$missing" ]]; then
  echo "install.sh: installed, but it can't open until this computer has:
$missing
On Ubuntu 24.04: sudo apt install libgtk-3-0t64 libnss3 libgbm1 libxss1 libasound2t64 libxkbcommon-x11-0 libx11-xcb1 libfontconfig1 libvulkan1 mesa-vulkan-drivers" >&2
  exit 1
fi
