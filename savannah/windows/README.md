# savannardia on Windows

**Experimental:** usable, but not ready to be your everyday browser yet. The gaps are under [What is different from the Mac](#what-is-different-from-the-mac).

It goes to `%LOCALAPPDATA%\Programs\Savannardia`, for you alone and without administrator rights, beside
an installed Ardia. Its data is in `%LOCALAPPDATA%\savannardia`. Uninstalling leaves that folder.

| File | What it is |
| --- | --- |
| `launch.rs` | `Savannardia.exe`, which starts Ardia's program on our data folder |
| `../release/setup.iss` | the installer: files, shortcut, and what Windows needs to offer it as a browser |
| `../src/launcher.rs` | makes the taskbar, the jump list and open at login start `Savannardia.exe` too |
| `../release/windows.ps1` | builds all of it on GitHub, and tests the result |
| `../test/desktop-windows.ps1` | installs it, uses it, upgrades it and takes it out again, on GitHub |

**Always start `Savannardia.exe`.** `Ardia.exe` beside it is the engine's own program. By itself it looks for
a stock Ardia's data folder.

## Beside a stock Ardia

Each has its own data folder, taskbar button, notifications, open at login entry and place in Windows'
default apps. Our names are in `windows` in `../src/app.rs`, and the installer registers the same ones.
Settings, General, default browser opens Windows' own page for Savannardia. Only you can choose there.

An upgrade closes the browser first. Uninstalling asks you to quit it.

## What is different from the Mac

- There is no `savannardia` command and no MCP server yet: Ardia hasn't released its command for Windows.
- Type Clipboard is Ctrl+Shift+9. Windows keeps Ctrl+Win+V for its sound settings.
- The window's buttons are as large as Windows' own, in its top right corner. They are out of sight until the
  pointer is at the top edge beside the sidebar. With the tabs along the top they are always there, and so
  they are in the first row of a sidebar on the right. The menu is in the sidebar's first row.
- There is no Liquid Glass. Pop-ups have the sidebar's color on a solid ground, so there is no slider for how
  solid the glass is, and the site panel is drawn by the window.
- The panel's camera saves the whole page: picking a part of it is only on the Mac.
- The page's right-click menu and the window that asks what to share are Chromium's own, as in Ardia here. Our
  helper extension puts Reload Every in that menu, and what a share is reported as is chosen in Spoof Mode's settings.
- The installer isn't signed, so Windows asks before it runs. There are no updates by themselves.
