#!/usr/bin/env bash
# On a Linux test machine that is thrown away afterwards, with /opt/savannardia installed from APP: drives it in a
# visible window (desktop.mjs), then upgrades it and takes it out.
#   dbus-run-session -- xvfb-run -a -s '-screen 0 1440x900x24' bash savannah/test/desktop-linux.sh APP OUT
set -euo pipefail
from=$(cd "${1:?the unpacked download}" && pwd)
mkdir -p "${2:?a folder for the pictures}"
out=$(cd "$2" && pwd)
cd "$(dirname "$0")/../.."
work=$(mktemp -d /tmp/savannah.XXXXXXXX)
app=/opt/savannardia share=/usr/local/share profile="$work/home/.local/share/savannardia"
status=0
ok() { echo "ok    $1" | tee -a "$out/installer.txt"; }
no() { echo "FAIL  $1" | tee -a "$out/installer.txt"; status=1; }
is() { local what=$1; shift; if "$@" >"$work/said" 2>&1; then ok "$what"; else cat "$work/said"; no "$what"; fi; }
gone() { [[ ! -e "$1" && ! -L "$1" ]]; }

openbox >"$work/openbox.log" 2>&1 &
trap 'kill %1 2>/dev/null || true' EXIT
: >"$out/installer.txt"
# A stock Ardia's entry, which ours must leave as it is.
printf '[Desktop Entry]\nType=Application\nName=Ardia\nExec=ardia %%U\n' | sudo tee "$share/applications/ardia.desktop" >/dev/null
stock=$(cksum <"$share/applications/ardia.desktop")
is "its entries are valid" desktop-file-validate "$share"/applications/savannardia*.desktop
is "no library is missing" bash -c "! sudo '$from/install.sh' 2>&1 | grep lacks"
node savannah/test/desktop.mjs "$app/lib/ardia/ardia-launch" "$work/home" "$out" || status=1

HOME="$work/home" XDG_DATA_HOME="$work/home/.local/share" XDG_CONFIG_HOME="$work/home/.config" \
  setsid "$app/lib/ardia/ardia-launch" >"$work/run.log" 2>&1 </dev/null &
for _ in {1..60}; do [[ ! -S "$profile/ArdiaControl.sock" ]] || break; sleep 1; done
is "an upgrade waits for the browser to quit" bash -c "! sudo '$from/install.sh' '$from'"
pkill -f "^$app/lib/ardia/ardia( |\$)" || true
for _ in {1..100}; do pgrep -f "^$app/lib/ardia/ardia( |\$)" >/dev/null || break; sleep 0.2; done
sudo touch "$app/lib/of-an-older-one"
is "it installs over an older one" sudo "$from/install.sh"
is "and leaves nothing of that" gone "$app/lib/of-an-older-one"
is "it is taken out" sudo "$from/install.sh" --remove
for left in "$app" /usr/local/bin/savannardia "$share/applications/savannardia.desktop" /etc/apparmor.d/savannardia \
  /usr/share/polkit-1/actions/dev.ardia.linux.policy "$share/icons/hicolor/256x256/apps/savannardia.png"; do
  is "gone: $left" gone "$left"
done
is "the profile stays" test -s "$profile/savannah.json"
is "a stock Ardia's entry is as it was" test "$stock" = "$(cksum <"$share/applications/ardia.desktop")"
exit $status
