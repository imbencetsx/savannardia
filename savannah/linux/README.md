# savannardia on Linux

**Experimental:** usable, but not ready to be your everyday browser yet. The gaps are under [What is different from the Mac](#what-is-different-from-the-mac).

It goes to `/opt/savannardia`, beside an installed Ardia. Its data is in `~/.local/share/savannardia`.

| File | What it is |
| --- | --- |
| `commands.sh` | what `./savannah.sh` does differently here: build, install, run, stop, compile |
| `install.sh` | puts a build in `/opt/savannardia`; with `--remove` it takes it out again |
| `launch` | starts the app on its own data folder |

## Install a download

Unpack it and run `sudo ./app/install.sh`. Over an older one that is an upgrade: quit the browser first.
`sudo ./app/install.sh --remove` takes it out and leaves your data. To make it the browser that links open
in, use Settings, General in it, or `xdg-settings set default-web-browser savannardia.desktop`. A stock
Ardia's entries stay as they are.

`../test/desktop-linux.sh` does all of this on GitHub, and uses the browser in between.

## What a build needs

Made on Ubuntu 24.04 (x64), with about 15 GB of free disk space.

- From Ubuntu: `build-essential libxcb1-dev libx11-dev libx11-xcb-dev libxkbcommon-dev
  libxkbcommon-x11-dev libwayland-dev libfontconfig-dev libfreetype-dev libasound2-dev libssl-dev
  lld mold binutils zstd xvfb`
- Rust through `rustup` (the version is in `rust-toolchain.toml`), Node 24, and bun 1.3.14. Newer
  buns fail on Ardia's command.

apt may update libraries that running services use, and then restarts those services, a remote
desktop among them. On a machine in use, install these at a quiet moment.

Then: `./savannah.sh build`, `./savannah.sh install`. Later: `./savannah.sh update`.

## What is different from the Mac

- The AI terminal (Ctrl+Super+T) has the same agents, locks, sessions and "Never ask" switch, but the browser draws its
  words. `terminal/program/` is its program, shared with Windows and built by the `build.sh`
  in it (once with Ghostty's library, about five minutes): it runs the agents, and Ghostty's library in it reads what
  they write. Only cells and colours come to the browser, and only keys and clicks go back.
- Find in a page, the page's right-click menu and the window that asks what to share are Chromium's
  own, as in Ardia here. Our helper extension puts Reload Every in that menu (`ext/menu.js`), and
  what a share is reported as is chosen in Spoof Mode's settings.
- Pop-ups have the sidebar's color on a solid ground, so there is no slider for how solid the glass is.
- The site panel's camera saves the whole page, as picking a part of it is only on the Mac, and its last
  button copies the link: Linux has no share window that every desktop has.
- The options menu and the agents' right-click menu are drawn by the window, since Liquid Glass is a part of macOS.
- No updates by itself. Ardia's updater is left out, as on the Mac.
- The window's buttons stand in the sidebar's first row (`src/ui/lights.rs`), and the app menu at its
  foot. Settings, Appearance, window buttons "Native" brings back Ardia's own two rows.
- Shortcuts with ⌃⌘ are Ctrl+Super.
- Icons are drawn a fifth larger (`src/ui/marks.rs`), since Ardia's drawings have room round them.
- Over remote desktop from a Mac, everything is soft unless the connection is a dense one:
  `forcehidpioptimizations:i:1` in the `.rdp` file, "Optimize for Retina displays" in Windows App.
