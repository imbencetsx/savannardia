#!/usr/bin/env bash
# On the GitHub machine: an Xfce desktop on 127.0.0.1:5900 with the tested package installed and open.
set -euo pipefail
work=${TRY_WORK:?}
sudo apt-get update -qq
# The log is ours, not root's.
# shellcheck disable=SC2024
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
  tigervnc-standalone-server xfce4 xfce4-terminal x11-utils dbus-x11 adwaita-icon-theme-full fonts-liberation fonts-noto-color-emoji \
  libvulkan1 mesa-vulkan-drivers libgtk-3-0t64 libnss3 libgbm1 libxss1 libasound2t64 libxkbcommon-x11-0 libx11-xcb1 libfontconfig1 >"$work/apt.log" 2>&1 || { tail -20 "$work/apt.log"; exit 1; }
curl -sSfL -o "$work/cloudflared" https://github.com/cloudflare/cloudflared/releases/download/2026.12.2/cloudflared-linux-amd64
echo "758796d8fdea3c095a6899865e50a7a80b99d12d63a6e0e881ac14dcb1da51c2  $work/cloudflared" | sha256sum --check --quiet
chmod +x "$work/cloudflared"
tar -C "$work" -xzf "$work/package/savannardia-linux-x64.tar.gz"
sudo "$work/app/install.sh" "$work/app"

data=~/.local/share/savannardia
mkdir -p "$data" ~/.config/autostart
printf '{"version":1,"startedAt":1,"completedAt":1}' >"$data/onboarding.json"
printf '{"sharing":false,"installId":null,"decidedAt":1,"askDoneAt":1}' >"$data/telemetry.json"
cp /usr/local/share/applications/savannardia.desktop ~/.config/autostart/

export DISPLAY=:9
setsid Xtigervnc :9 -localhost -rfbport 5900 -SecurityTypes None -geometry 1600x900 -depth 24 >"$work/vnc.log" 2>&1 </dev/null &
for _ in {1..50}; do [[ -S /tmp/.X11-unix/X9 ]] && break; sleep 0.2; done
XDG_SESSION_TYPE=x11 setsid dbus-run-session startxfce4 >"$work/desktop.log" 2>&1 </dev/null &
for _ in {1..60}; do
  windows=$(xwininfo -root -tree)
  if grep -iE '"(savannardia|ardia|dev\.ardia)[^"]*"\)? .*[0-9]{3,}x[0-9]{3,}' <<<"$windows" >/dev/null; then echo "savannardia is open"; exit; fi
  sleep 1
done
echo "No window after a minute. Processes, windows and the log:"
pgrep -af /opt/savannardia | cut -c1-200 || true
echo "$windows"
tail -60 "$work/desktop.log"
exit 1
