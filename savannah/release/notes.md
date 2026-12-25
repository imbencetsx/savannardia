<!--
The part of the release notes a person writes. Change "What's new" for every release; notes.py adds the rest.
{{files}} becomes the address of this release's files. A part between "if macos ad-hoc" and "end" is only shown
when that is how the package was signed. Try it with a dry run, see README.md.
-->
savannardia is [Ardia {{version}}](https://github.com/ardia-browser/ardia/releases/tag/v{{version}}), a browser on Chromium, with Savannah's changes. It is a personal fork, not made or supported by the Ardia team. It goes beside an installed Ardia and keeps a profile of its own.

> [!WARNING]
> **AI agents act without asking you first.** The terminal beside the page starts them with **Never ask** on. On Mac and Linux they can use this browser, with the sites you're logged in to; everywhere they can use files in their own folder. A web page could trick one. To make them ask, turn off **Settings → Automations → Terminal and AI agents → Never ask**, then restart the agents that are running. On Windows the terminal is off until you turn it on.

> [!NOTE]
> **Windows and Linux are experimental:** usable, but not ready to be your everyday browser yet. The Mac app is the main one. What is missing is under [Known limits](#known-limits).

## What's new

This is the first release with packages for macOS, Linux and Windows.

- **Your colors.** A color wheel for profile themes, a glow in those colors while a page loads, and tinted glass pop-ups.
- **A calmer window.** Sidebar buttons in the size you like, a compact site panel, a longer address bar and a new tab bar in the middle of the window.
- **AI agents beside the page,** in a terminal of their own, which know which page you're on. On Windows this is an experiment and starts off: **Settings → Advanced → Experimental**.
- **Small tools.** Spoof Mode for sites that want another browser, Type Clipboard for fields that refuse a paste, and timed reloads.

Each of these can be changed in Settings.

{{pictures}}

## Download

| System | File |
| --- | --- |
| macOS 14 or newer, Apple silicon | [savannardia-macos-arm64.dmg]({{files}}/savannardia-macos-arm64.dmg) |
| Windows 10 or 11, x64 (experimental) | [savannardia-windows-x64.exe]({{files}}/savannardia-windows-x64.exe) |
| Ubuntu 24.04 or newer, x64 (experimental) | [savannardia-linux-x64.deb]({{files}}/savannardia-linux-x64.deb) |
| Other x64 Linux with glibc 2.39 or newer (experimental) | [savannardia-linux-x64.tar.gz]({{files}}/savannardia-linux-x64.tar.gz) |

### macOS

Open the DMG and drag savannardia to Applications.

<!-- if macos ad-hoc -->
The app isn't signed with an Apple certificate, so macOS stops it the first time:

1. Open it once. macOS says it couldn't check the app. Click **Done**, not Move to Trash.
2. Open **System Settings → Privacy & Security**, scroll down to the message about savannardia, and click **Open Anyway**.
3. Confirm with **Open Anyway** and your password.

Or do it in Terminal, only for a download you trust:

```sh
xattr -dr com.apple.quarantine "/Applications/[savannardia].app"
```

macOS may ask for camera, microphone and other permissions again after each update.
<!-- end -->

### Windows (experimental)

Run the installer. It installs for you alone and needs no administrator.

<!-- if windows unsigned -->
The installer isn't signed, so Windows may show "Windows protected your PC". Click **More info**, then **Run anyway**. If Smart App Control is on, Windows blocks it with no way past; don't turn that off just for this.
<!-- end -->

### Linux (experimental)

```sh
sudo apt install ./savannardia-linux-x64.deb
```

`sudo apt remove savannardia` takes it out again. For the tarball, extract it into an empty folder and run `sudo ./app/install.sh ./app`, or `sudo ./app/install.sh --remove`. Either way your profile stays in `~/.local/share/savannardia`.

## Known limits

- It doesn't update itself. Come back here for a new version, and quit savannardia before you install it.
- **Windows and Linux:** no Liquid Glass, pop-in animations only on the new tab bar, and Chromium's own page menu and share window.
- **Windows:** no `savannardia` command, so agents in the terminal (Ctrl+Win+A, once turned on) can't see or use the browser yet, and its program file is still called Ardia.exe.
- There is no package for Intel Macs, or for Windows and Linux on ARM.
- The packages are tested on GitHub's machines. Real graphics cards, screen sharing and long use have had much less testing.
- A profile that a newer version has opened may not work in an older one.
